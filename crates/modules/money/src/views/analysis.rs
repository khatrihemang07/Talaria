//! What changes over a period: money in, out and left over by month, the balance at each
//! month's end, categories against the period before, and who was paid the most.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use talaria_core::AppError;

use crate::book::balances::OnDay;
use crate::book::{Book, Item};
use crate::derive::Way;
use crate::ids::Id;
use crate::run::Run;
use crate::text::{date_of, day_of, days, month_days, month_number, month_of, total};
use crate::types::{
    MoneyAccountKind, MoneyAnalysis, MoneyAnalysisInput, MoneyChoice, MoneyCompared, MoneyCourse,
    MoneyFlow, MoneyMonthState, MoneyPaid, MoneyPeriodKind, MoneyPoint, MoneySpan,
};
use crate::views::balances::day_input;

/// Ten years and a few days.
const LONGEST: i64 = 3660;
const PAYEES: usize = 10;
/// A span of no more days than this has a balance for each; a longer one, one a week.
const DAILY: i64 = 92;
const INVESTMENTS: &str = "investments";
/// April, counting from January as none.
const APRIL: i32 = 3;

/// First and last day, both included.
#[derive(Clone, Copy)]
struct Days {
    from: i64,
    to: i64,
}

fn month(day: i64) -> i32 {
    month_number(&date_of(day)).unwrap_or_default()
}

impl Days {
    fn months(first: i32, last: i32) -> Self {
        Self {
            from: month_days(first).0,
            to: month_days(last).1,
        }
    }

    /// How many whole months it is, where it is that.
    fn whole(self) -> Option<i32> {
        let (first, last) = (month(self.from), month(self.to));
        (self.from == month_days(first).0 && self.to == month_days(last).1)
            .then(|| last - first + 1)
    }

    /// The same length of time just before.
    fn before(self) -> Self {
        if let Some(n) = self.whole() {
            let first = month(self.from);
            return Self::months(first - n, first - 1);
        }
        Self {
            from: self.from - (self.to - self.from + 1),
            to: self.from - 1,
        }
    }

    fn after(self) -> Self {
        if let Some(n) = self.whole() {
            let last = month(self.to);
            return Self::months(last + 1, last + n);
        }
        Self {
            from: self.to + 1,
            to: self.to + (self.to - self.from + 1),
        }
    }

    fn span(self) -> MoneySpan {
        MoneySpan {
            from: date_of(self.from),
            to: date_of(self.to),
        }
    }

    /// The part of each of its months, oldest first.
    fn slices(self) -> impl Iterator<Item = (i32, Self)> {
        (month(self.from)..=month(self.to)).map(move |m| {
            let (first, last) = month_days(m);
            let slice = Self {
                from: first.max(self.from),
                to: last.min(self.to),
            };
            (m, slice)
        })
    }
}

/// The April the financial year of a month began with.
fn year_start(month: i32) -> i32 {
    month - (month - APRIL).rem_euclid(12)
}

/// The same day a year before, or the last of its month.
fn year_before(day: i64) -> i64 {
    let then = month(day) - 12;
    let (first, last) = month_days(then);
    if day == month_days(month(day)).1 {
        last
    } else {
        (first + i64::from(day_of(&date_of(day))) - 1).min(last)
    }
}

/// The month the periods end with when none is asked for.
fn latest(book: &Book, now: i32) -> i32 {
    book.open_months()
        .last()
        .copied()
        .or_else(|| book.months.keys().next_back().copied())
        .unwrap_or(now)
}

fn usual_span(kind: MoneyPeriodKind, end: i32) -> Days {
    let first = match kind {
        MoneyPeriodKind::Three => end - 2,
        MoneyPeriodKind::Twelve => end - 11,
        MoneyPeriodKind::Year => year_start(end),
        MoneyPeriodKind::Six | MoneyPeriodKind::Custom => end - 5,
    };
    Days::months(first, end)
}

/// The period the arrow forward goes to. It never reaches past the last month with anything in
/// it: a period of the same length that would, ends with that month instead. A financial year
/// is cut at that month's end.
fn later(kind: MoneyPeriodKind, span: Days, last: i32) -> Option<Days> {
    let end = month_days(last).1;
    if span.to >= end {
        return None;
    }
    if kind == MoneyPeriodKind::Year {
        let start = year_start(month(span.from));
        let year = |start: i32| Days {
            from: month_days(start).0,
            to: month_days(start + 11).1.min(end),
        };
        // The rest of the year shown, else the next.
        let same = year(start);
        return Some(if span.to < same.to {
            same
        } else {
            year(start + 12)
        });
    }
    let next = span.after();
    if next.to <= end {
        return Some(next);
    }
    Some(match span.whole() {
        Some(n) => Days::months(last - n + 1, last),
        None => Days {
            from: end - (span.to - span.from),
            to: end,
        },
    })
}

/// The period the arrow back goes to.
fn earlier(kind: MoneyPeriodKind, span: Days) -> Days {
    if kind != MoneyPeriodKind::Year {
        return span.before();
    }
    let start = year_start(month(span.from));
    Days::months(start - 12, start - 1)
}

fn state(book: &Book, span: Days, items: &[&Item]) -> MoneyMonthState {
    book.state_between(span.from, span.to, !items.is_empty())
}

/// Whether statements cover every part of it.
fn covered(book: &Book, items: &[&Item], span: Days) -> bool {
    span.slices()
        .all(|(_, slice)| state(book, slice, &within(items, slice)) == MoneyMonthState::Open)
}

/// Of items newest first, those of the days.
fn within<'a>(items: &[&'a Item], span: Days) -> Vec<&'a Item> {
    let (from, to) = (date_of(span.from), date_of(span.to));
    let start = items.partition_point(|i| i.date > to);
    let end = items.partition_point(|i| i.date >= from);
    items[start..end.max(start)].to_vec()
}

/// Net amount and number of payments by category.
type Sums<'a> = HashMap<&'a str, (i64, u32)>;

fn sums<'a>(items: &[&'a Item]) -> Sums<'a> {
    let mut all = Sums::new();
    for item in items {
        if let Some(category) = &item.line.category {
            let entry = all.entry(category).or_default();
            entry.0 = entry.0.saturating_add(item.net());
            entry.1 += u32::from(item.line.way == Way::Out);
        }
    }
    all
}

fn flow(book: &Book, month: Option<i32>, state: MoneyMonthState, items: &[&Item]) -> MoneyFlow {
    let money_in = total(
        items
            .iter()
            .filter(|i| i.line.way == Way::In)
            .map(|i| i.amount),
    );
    let (mut spent, mut beside, mut aside) = (0_i64, 0_i64, 0_i64);
    for (category, (amount, _)) in sums(items) {
        let into = if book.counts(category) {
            &mut spent
        } else if category == INVESTMENTS {
            &mut aside
        } else {
            &mut beside
        };
        *into = into.saturating_add(amount);
    }
    let left = money_in.saturating_sub(spent).saturating_sub(beside);
    MoneyFlow {
        month: month.map(month_of),
        state,
        money_in,
        spent,
        beside,
        left,
        aside,
        stayed: left.saturating_sub(aside),
    }
}

fn categories(
    book: &Book,
    now: &[&Item],
    then: Option<&[&Item]>,
    months: &[Sums],
) -> Vec<MoneyCompared> {
    let current = sums(now);
    let before = then.map(sums);
    let mut all: Vec<MoneyCompared> = book
        .categories
        .iter()
        .filter(|c| c.counts)
        .filter_map(|c| {
            let (amount, payments) = current.get(c.id.as_str()).copied().unwrap_or_default();
            let was = before
                .as_ref()
                .map(|b| b.get(c.id.as_str()).map_or(0, |s| s.0));
            (amount != 0 || payments > 0 || was.is_some_and(|w| w != 0)).then(|| MoneyCompared {
                category: c.id.clone(),
                amount,
                payments,
                change: was.map(|w| amount.saturating_sub(w)),
                months: months
                    .iter()
                    .map(|m| m.get(c.id.as_str()).map_or(0, |s| s.0))
                    .collect(),
            })
        })
        .collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.amount));
    all
}

fn payees(book: &Book, items: &[&Item]) -> Vec<MoneyPaid> {
    let mut all: HashMap<&str, (i64, u32, &str)> = HashMap::new();
    for item in items {
        let (Some(key), Some(category)) = (&item.line.payee, &item.line.category) else {
            continue;
        };
        if book.counts(category) {
            let entry = all.entry(key).or_insert((0, 0, category));
            entry.0 = entry.0.saturating_add(item.net());
            entry.1 += u32::from(item.line.way == Way::Out);
        }
    }
    let mut paid: Vec<MoneyPaid> = all
        .into_iter()
        .filter(|(_, (amount, _, _))| *amount > 0)
        .map(|(key, (amount, payments, category))| MoneyPaid {
            face: book.payee_face(key),
            category: Some(category.to_string()),
            amount,
            payments,
        })
        .collect();
    paid.sort_by(|a, b| (b.amount, &a.face.name).cmp(&(a.amount, &b.face.name)));
    paid.truncate(PAYEES);
    paid
}

/// A choice of what the balance is of.
struct Choice {
    said: MoneyChoice,
    /// Every account in it: cards that ever shared a bill are one.
    ids: Vec<u64>,
    /// Those it is named after.
    named: Vec<u64>,
}

/// What the balance can be of: each account, and cards that share a bill as one, which goes by
/// the cards on the newest, as many may have come and gone.
fn choices(book: &Book) -> Vec<Choice> {
    let newest = book.balances.newest.unwrap_or_default();
    let on = book.balances.on(newest, &book.accounts);
    let mut all: Vec<Choice> = Vec::new();
    for account in &book.accounts {
        if all.iter().any(|c| c.ids.contains(&account.id)) {
            continue;
        }
        let ids = book.balances.billed_with(account.id);
        let mut named = ids.clone();
        if on.of(&ids).next().is_some() {
            named.retain(|id| on.of(&ids).any(|line| line.accounts.contains(id)));
        }
        let name = |id: &u64| book.account_name(*id);
        let said = MoneyChoice {
            id: Id::Account(account.id).to_string(),
            name: named.iter().map(name).collect::<Vec<_>>().join(" and "),
            kind: account.kind,
        };
        all.push(Choice { said, ids, named });
    }
    let order = |kind| match kind {
        MoneyAccountKind::Bank => 0,
        MoneyAccountKind::Card => 1,
        MoneyAccountKind::Loan => 2,
    };
    let place = |c: &Choice| (order(c.said.kind), c.said.name.clone());
    all.sort_by_key(place);
    all
}

/// The balance at the end of `day`, of the accounts `of` or net.
fn point(book: &Book, day: i64, of: Option<&[u64]>) -> MoneyPoint {
    point_on(book, &book.balances.on(day, &book.accounts), day, of)
}

/// The same, where what was held and owed on the day is already worked out.
fn point_on(book: &Book, on: &OnDay, day: i64, of: Option<&[u64]>) -> MoneyPoint {
    let (amount, incomplete) = match of {
        None => (on.net(), on.incomplete()),
        Some(ids) => {
            // Cards chosen together may stand on a bill each by now.
            let lines: Vec<_> = on.of(ids).collect();
            let unknown = ids
                .iter()
                .any(|id| on.unknown.contains(id) || on.unknown_cards.contains(id));
            if !lines.is_empty() {
                let amount = total(lines.iter().map(|l| l.balance.amount));
                let behind = lines.iter().any(|l| l.as_of.is_some());
                (Some(amount), unknown || behind)
            } else if book.balances.nothing_yet(ids, day) {
                (Some(0), false)
            } else {
                (None, true)
            }
        }
    };
    MoneyPoint {
        day: date_of(day),
        amount,
        incomplete,
    }
}

/// Net balance at the end of `day`, where it is known.
pub(crate) fn net(book: &Book, day: i64) -> Option<MoneyPoint> {
    Some(point(book, day, None)).filter(|p| p.amount.is_some())
}

/// The days the balance's course has a point for: of the accounts `of`, or those net is of.
fn course_days(book: &Book, span: Days, of: Option<&[u64]>) -> Vec<i64> {
    let covered = || {
        book.accounts
            .iter()
            .filter(|a| match of {
                Some(ids) => ids.contains(&a.id),
                None => a.kind == MoneyAccountKind::Bank,
            })
            .map(|a| &a.covered)
    };
    let first = covered().filter_map(|c| c.first()).map(|s| s.0).min();
    let newest = covered().filter_map(|c| c.last()).map(|s| s.1).max();
    let (Some(first), Some(newest)) = (first, newest) else {
        return Vec::new();
    };
    // From the close of the day before, so that the last less the first is what the span did.
    let (from, to) = ((span.from - 1).max(first), span.to.min(newest));
    if from > to {
        return Vec::new();
    }
    if span.to - span.from < DAILY {
        return (from..=to).collect();
    }
    let mut days = BTreeSet::from([from, to]);
    days.extend((from..=to).contains(&span.from).then_some(span.from));
    let weekly = (from..=span.to).rev().step_by(7);
    days.extend(weekly.filter(|d| *d <= to));
    let ends = span.slices().map(|(m, _)| month_days(m).1);
    days.extend(ends.filter(|d| (from..=to).contains(d)));
    days.into_iter().collect()
}

/// What was held and owed on each day that Net balance or any account has a point for. Each
/// day is worked out once, for all of them.
fn shared_days(book: &Book, span: Days, choices: &[Choice]) -> BTreeMap<i64, OnDay> {
    let each = choices.iter().map(|c| Some(c.ids.as_slice()));
    let days: BTreeSet<i64> = std::iter::once(None)
        .chain(each)
        .flat_map(|of| course_days(book, span, of))
        .collect();
    days.into_iter()
        .map(|day| (day, book.balances.on(day, &book.accounts)))
        .collect()
}

/// The course of `of` or of net, over its own days, which are all among the shared ones.
fn course(
    book: &Book,
    shared: &BTreeMap<i64, OnDay>,
    span: Days,
    of: Option<&[u64]>,
) -> Vec<MoneyPoint> {
    course_days(book, span, of)
        .into_iter()
        .filter_map(|day| Some(point_on(book, shared.get(&day)?, day, of)))
        .skip_while(|p| p.amount.is_none())
        .collect()
}

/// One choice over the shared days. None where no
/// amount is known on any of them, or only of long before.
fn account_course(
    book: &Book,
    shared: &BTreeMap<i64, OnDay>,
    Choice { said, ids, named }: &Choice,
) -> Option<MoneyCourse> {
    let mut known = None;
    let amounts: Vec<Option<i64>> = shared
        .iter()
        .map(|(&day, on)| {
            if on.apart(ids) {
                return None;
            }
            if on.of(ids).next().is_some() {
                // The oldest of what it is made of.
                known = on.of(ids).filter_map(|l| l.as_of).min().or(Some(day));
            }
            point_on(book, on, day, Some(ids)).amount
        })
        .collect();
    let (known, (&last, on)) = (known?, shared.last_key_value()?);
    Some(MoneyCourse {
        id: said.id.clone(),
        name: said.name.clone(),
        kind: said.kind,
        endings: named
            .iter()
            .map(|id| book.account(*id).and_then(|a| a.ending.clone()))
            .collect(),
        as_of: (known < last).then(|| date_of(known)),
        old: on.apart(ids),
        amounts,
    })
}

fn asked(input: Option<&MoneySpan>) -> Result<Option<Days>, AppError> {
    let Some(span) = input else {
        return Ok(None);
    };
    let span = Days {
        from: day_input(&span.from)?,
        to: day_input(&span.to)?,
    };
    if span.from > span.to {
        return Err(AppError::validation("The first day is after the last."));
    }
    if span.to - span.from > LONGEST {
        return Err(AppError::validation("Choose ten years or less."));
    }
    Ok(Some(span))
}

pub(crate) fn analysis(run: &Run, input: MoneyAnalysisInput) -> Result<MoneyAnalysis, AppError> {
    let kind = input.kind.unwrap_or(MoneyPeriodKind::Six);
    let asked = asked(input.span.as_ref())?;
    if asked.is_none() && kind == MoneyPeriodKind::Custom {
        return Err(AppError::validation("Choose the first and last day."));
    }
    let now = days(run.now().get(..10).unwrap_or_default()).map_or(0, month);
    run.with(|inner| {
        let book = inner.book();
        let end = latest(&book, now);
        let span = asked.unwrap_or_else(|| usual_span(kind, end));
        let choices = choices(&book);
        let of = input
            .account
            .as_deref()
            .map(|id| {
                Id::account(id)
                    .and_then(|n| choices.iter().find(|c| c.ids.contains(&n)))
                    .map(|c| c.ids.as_slice())
                    .ok_or_else(|| AppError::validation("That account is not here."))
            })
            .transpose()?;
        // A transfer's receiving side counts nowhere. Newest first, as held.
        let items: Vec<&Item> = book.items.iter().filter(|i| !i.hidden()).collect();
        let earlier = earlier(kind, span);
        let later = book.range().and_then(|r| later(kind, span, r.1));
        let then = if kind == MoneyPeriodKind::Year {
            Days {
                from: year_before(span.from),
                to: year_before(span.to),
            }
        } else {
            span.before()
        };
        let then = (covered(&book, &items, span) && covered(&book, &items, then)).then_some(then);
        let mine = within(&items, span);
        let mut by_month = Vec::new();
        let months: Vec<MoneyFlow> = span
            .slices()
            .map(|(m, slice)| {
                let items = within(&mine, slice);
                by_month.push(sums(&items));
                flow(&book, Some(m), state(&book, slice, &items), &items)
            })
            .collect();
        let earlier_items = then.map(|t| within(&items, t));
        let all = |wanted| months.iter().all(|m| m.state == wanted);
        let whole = if all(MoneyMonthState::Open) {
            MoneyMonthState::Open
        } else if all(MoneyMonthState::None) {
            MoneyMonthState::None
        } else {
            MoneyMonthState::Partly
        };
        let held = &book.balances;
        let shared = shared_days(&book, span, &choices);
        let net = shared
            .iter()
            .map(|(&day, on)| point_on(&book, on, day, None))
            .collect();
        let accounts = choices
            .iter()
            .filter_map(|c| account_course(&book, &shared, c))
            .collect();
        Ok(MoneyAnalysis {
            kind,
            span: span.span(),
            earlier: held
                .first
                .is_some_and(|first| earlier.to >= first)
                .then(|| earlier.span()),
            later: later.map(Days::span),
            compared: then.map(Days::span),
            total: flow(&book, None, whole, &mine),
            // Compared only where statements cover every part of it.
            before: earlier_items
                .as_ref()
                .map(|items| flow(&book, None, MoneyMonthState::Open, items)),
            balance: course(&book, &shared, span, of),
            net,
            accounts,
            categories: categories(&book, &mine, earlier_items.as_deref(), &by_month),
            payees: payees(&book, &mine),
            choices: choices.into_iter().map(|c| c.said).collect(),
            months,
        })
    })
}
