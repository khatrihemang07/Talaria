//! What changes over a period: money in, out and left over by month, the balance at each
//! month's end, categories against the period before, and who was paid the most.

use std::collections::HashMap;

use talaria_core::AppError;

use crate::book::{Book, Item};
use crate::derive::Way;
use crate::ids::Id;
use crate::run::Run;
use crate::text::{date_of, day_of, days, month_days, month_number, month_of, total};
use crate::types::{
    MoneyAccountKind, MoneyAnalysis, MoneyAnalysisInput, MoneyChoice, MoneyCompared, MoneyFlow,
    MoneyMonthState, MoneyPaid, MoneyPeriodKind, MoneyPoint, MoneySpan,
};
use crate::views::balances::day_input;

/// Ten years and a few days.
const LONGEST: i64 = 3660;
const PAYEES: usize = 10;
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

/// The periods the arrows go to.
fn arrows(kind: MoneyPeriodKind, span: Days, end: i32) -> (Days, Days) {
    if kind != MoneyPeriodKind::Year {
        return (span.before(), span.after());
    }
    let start = year_start(month(span.from));
    let mut later = Days::months(start + 12, start + 23);
    // The year under way ends where the statements do.
    if (start + 12..start + 24).contains(&end) {
        later.to = month_days(end).1;
    }
    (Days::months(start - 12, start - 1), later)
}

fn state(book: &Book, span: Days, items: &[&Item]) -> MoneyMonthState {
    book.state_between(span.from, span.to, !items.is_empty())
}

/// Whether statements cover every part of it.
fn covered(book: &Book, items: &[&Item], span: Days) -> bool {
    span.slices().all(|(_, slice)| {
        state(book, slice, &within(items, slice)) == MoneyMonthState::Open
    })
}

/// Of items newest first, those of the days.
fn within<'a>(items: &[&'a Item], span: Days) -> Vec<&'a Item> {
    let (from, to) = (date_of(span.from), date_of(span.to));
    let start = items.partition_point(|i| i.date > to);
    let end = items.partition_point(|i| i.date >= from);
    items[start..end.max(start)].to_vec()
}

/// Net amount and number of payments by category.
fn sums<'a>(items: &[&'a Item]) -> HashMap<&'a str, (i64, u32)> {
    let mut all: HashMap<&str, (i64, u32)> = HashMap::new();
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

fn categories(book: &Book, now: &[&Item], then: Option<&[&Item]>) -> Vec<MoneyCompared> {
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

/// What the balance can be of: each account, and cards that share a bill as one.
fn choices(book: &Book) -> Vec<(MoneyChoice, Vec<u64>)> {
    let mut all: Vec<(MoneyChoice, Vec<u64>)> = Vec::new();
    for account in &book.accounts {
        if all.iter().any(|c| c.1.contains(&account.id)) {
            continue;
        }
        let ids = book.balances.billed_with(account.id);
        let names: Vec<String> = ids.iter().map(|id| book.account_name(*id)).collect();
        let choice = MoneyChoice {
            id: Id::Account(account.id).to_string(),
            name: names.join(" and "),
            kind: account.kind,
        };
        all.push((choice, ids));
    }
    let order = |kind| match kind {
        MoneyAccountKind::Bank => 0,
        MoneyAccountKind::Card => 1,
        MoneyAccountKind::Loan => 2,
    };
    all.sort_by(|a, b| (order(a.0.kind), &a.0.name).cmp(&(order(b.0.kind), &b.0.name)));
    all
}

/// The balance at the end of `day`, of the accounts `of` or net.
fn point(book: &Book, day: i64, of: Option<&[u64]>) -> MoneyPoint {
    let on = book.balances.on(day, &book.accounts);
    let (amount, incomplete) = match of {
        None => (on.net(), on.incomplete()),
        Some(ids) => on.of(ids).map_or_else(
            || {
                if book.balances.nothing_yet(ids, day) {
                    (Some(0), false)
                } else {
                    (None, ids.iter().any(|id| book.account(*id).is_some()))
                }
            },
            |a| (Some(a.balance.amount), a.as_of.is_some()),
        ),
    };
    MoneyPoint {
        day: date_of(day),
        amount,
        incomplete,
    }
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
                    .and_then(|n| choices.iter().find(|c| c.1.contains(&n)))
                    .map(|c| c.1.as_slice())
                    .ok_or_else(|| AppError::validation("That account is not here."))
            })
            .transpose()?;
        // A transfer's receiving side counts nowhere. Newest first, as held.
        let items: Vec<&Item> = book.items.iter().filter(|i| !i.hidden()).collect();
        let (earlier, later) = arrows(kind, span, end);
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
        let months: Vec<MoneyFlow> = span
            .slices()
            .map(|(m, slice)| {
                let items = within(&mine, slice);
                flow(&book, Some(m), state(&book, slice, &items), &items)
            })
            .collect();
        let all = |wanted| months.iter().all(|m| m.state == wanted);
        let whole = if all(MoneyMonthState::Open) {
            MoneyMonthState::Open
        } else if all(MoneyMonthState::None) {
            MoneyMonthState::None
        } else {
            MoneyMonthState::Partly
        };
        let held = &book.balances;
        Ok(MoneyAnalysis {
            kind,
            span: span.span(),
            earlier: held
                .first
                .is_some_and(|first| earlier.to >= first)
                .then(|| earlier.span()),
            later: held
                .newest
                .is_some_and(|newest| later.from <= newest)
                .then(|| later.span()),
            compared: then.map(Days::span),
            total: flow(&book, None, whole, &mine),
            balance: span
                .slices()
                .map(|(_, slice)| point(&book, slice.to, of))
                .collect(),
            categories: categories(&book, &mine, then.map(|t| within(&items, t)).as_deref()),
            payees: payees(&book, &mine),
            choices: choices.into_iter().map(|c| c.0).collect(),
            months,
        })
    })
}
