//! What changes over a period: money in, spent and left over by month, how one month goes
//! against a usual one, the balance over time, categories, and who was paid the most.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use talaria_core::AppError;

use crate::book::balances::OnDay;
use crate::book::{Book, Item, noted};
use crate::derive::Way;
use crate::ids::Id;
use crate::monthly::ordinal;
use crate::run::Run;
use crate::text::{
    date_of, day_of, days, month_days, month_name, month_number, month_of, rupees, total,
};
use crate::types::{
    MoneyAccountKind, MoneyAnalysis, MoneyAnalysisInput, MoneyChange, MoneyChoice, MoneyCompared,
    MoneyCourse, MoneyFlow, MoneyMonthState, MoneyPace, MoneyPaid, MoneyPart, MoneyPeriodKind,
    MoneyPoint, MoneyRow, MoneySpan,
};
use crate::views::balances::{counted, day_input};

/// Ten years and a few days.
const LONGEST: i64 = 3660;
const PAYEES: usize = 10;
/// So many of a category's payees show where it is opened.
const OPENED: usize = 3;
/// A span of no more days than this has a balance for each; a longer one, one a week.
const DAILY: i64 = 92;
const LARGEST: usize = 5;

/// First and last day, both included.
#[derive(Clone, Copy)]
pub(crate) struct Days {
    pub from: i64,
    pub to: i64,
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

    pub fn span(self) -> MoneySpan {
        MoneySpan {
            from: date_of(self.from),
            to: date_of(self.to),
        }
    }

    /// The part of each of its months, oldest first.
    pub fn slices(self) -> impl Iterator<Item = (i32, Self)> {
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

/// The same day so many months earlier, or the last of that month where it has no such day.
fn months_before(day: i64, months: i32) -> i64 {
    let (first, last) = month_days(month(day) - months);
    (first + i64::from(day_of(&date_of(day))) - 1).min(last)
}

/// The same shape moved back by whole months, so far that the two never overlap. A month's
/// last day stays one.
fn shifted(span: Days) -> Days {
    let mut months = (month(span.to) - month(span.from)).max(1);
    while back(span.to, months) >= span.from {
        months += 1;
    }
    Days {
        from: months_before(span.from, months),
        to: back(span.to, months),
    }
}

/// [`months_before`], where a month's last day stays one.
fn back(day: i64, months: i32) -> i64 {
    if day == month_days(month(day)).1 {
        month_days(month(day) - months).1
    } else {
        months_before(day, months)
    }
}

/// The two stretches a period of more than one month is compared by.
#[derive(Clone, Copy)]
struct Compared {
    now: Days,
    then: Days,
}

/// One that ends today is compared as far as the account furthest behind, and the period before
/// is cut at the same day of its shape. None where that is before the span.
fn compared(book: &Book, span: Days, today: i64) -> Option<Compared> {
    let to = if span.to == today {
        furthest(book, today)?
    } else {
        span.to
    };
    let whole = shifted(span);
    let months = month(span.from) - month(whole.from);
    (to >= span.from).then(|| Compared {
        now: Days {
            from: span.from,
            to,
        },
        then: Days {
            from: whole.from,
            to: back(to, months),
        },
    })
}

/// The last day up to today that every account holding the months up has come to.
fn furthest(book: &Book, today: i64) -> Option<i64> {
    let holding = book.holding(today);
    let ends = holding.iter().filter_map(|a| a.covered.last());
    ends.map(|s| s.1.min(today)).min()
}

/// The month of a span that is one: a whole month, or this one from its 1st to today.
fn single(span: Days, today: i64) -> Option<i32> {
    let number = month(span.from);
    let (first, last) = month_days(number);
    let so_far = span.to == today && month(today) == number;
    (span.from == first && (span.to == last || so_far)).then_some(number)
}

/// How many whole months before this one a period of several starts.
fn length(kind: MoneyPeriodKind) -> Option<i32> {
    match kind {
        MoneyPeriodKind::Three => Some(3),
        MoneyPeriodKind::Six => Some(6),
        MoneyPeriodKind::Twelve => Some(12),
        _ => None,
    }
}

/// The first day of anything, or today where there is nothing.
fn first_day(book: &Book, today: i64) -> i64 {
    let item = book.items.last().and_then(|i| days(&i.date));
    let first = [book.balances.first, item].into_iter().flatten().min();
    first.unwrap_or(today).min(today)
}

/// The period of a kind that ends today. Last month alone ends before it.
pub(crate) fn usual_span(book: &Book, kind: MoneyPeriodKind, today: i64) -> Days {
    let now = month(today);
    let since = |from: i64| Days { from, to: today };
    match (kind, length(kind)) {
        (_, Some(n)) => since(month_days(now - n).0),
        (MoneyPeriodKind::LastMonth, _) => Days::months(now - 1, now - 1),
        (MoneyPeriodKind::All, _) => since(first_day(book, today)),
        _ => since(month_days(now).0),
    }
}

/// The period the arrow back goes to, and the one forward. Forward never passes today: what
/// would is the usual period again.
pub(crate) fn arrows(
    kind: MoneyPeriodKind,
    span: Days,
    today: i64,
) -> (Option<Days>, Option<Days>) {
    let now = month(today);
    let (first, last) = (month(span.from), month(span.to));
    let ahead = span.to < today;
    let so_far = |from: i32| Days {
        from: month_days(from).0,
        to: today,
    };
    match (kind, length(kind)) {
        (MoneyPeriodKind::All, _) => (None, None),
        (MoneyPeriodKind::ThisMonth | MoneyPeriodKind::LastMonth, _) => {
            let next = (first < now).then(|| {
                if first + 1 == now {
                    so_far(now)
                } else {
                    Days::months(first + 1, first + 1)
                }
            });
            (Some(Days::months(first - 1, first - 1)), next)
        }
        (_, Some(n)) => {
            let next = Days::months(last + 1, last + n);
            let next = if next.to > today {
                so_far(now - n)
            } else {
                next
            };
            (
                Some(Days::months(first - n, first - 1)),
                ahead.then_some(next),
            )
        }
        // Days of the user's own: as many whole months, or else as many days.
        _ => {
            let length = span.to - span.from;
            let whole = span.whole();
            let before = match whole {
                Some(n) => Days::months(first - n, first - 1),
                None => Days {
                    from: span.from - length - 1,
                    to: span.from - 1,
                },
            };
            let next = match whole {
                Some(n) if month_days(last + n).1 <= today => Days::months(last + 1, last + n),
                Some(n) => so_far(now - n + 1),
                None if span.to + length < today => Days {
                    from: span.to + 1,
                    to: span.to + length + 1,
                },
                None => Days {
                    from: today - length,
                    to: today,
                },
            };
            (Some(before), ahead.then_some(next))
        }
    }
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

pub(crate) fn sums<'a>(items: &[&'a Item]) -> Sums<'a> {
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

/// What `sums` has of a category, its subcategories included.
fn of(book: &Book, sums: &Sums, category: &str) -> (i64, u32) {
    book.sum_of(sums.iter().map(|(c, s)| (*c, *s)), category)
}

fn flow(book: &Book, month: Option<i32>, state: MoneyMonthState, items: &[&Item]) -> MoneyFlow {
    let money_in = total(
        items
            .iter()
            .filter(|i| i.line.way == Way::In)
            .map(|i| i.amount),
    );
    let sums = sums(items);
    let spent = total(sums.iter().filter(|s| book.counts(s.0)).map(|s| s.1.0));
    let parts = book
        .categories
        .iter()
        .filter(|c| c.counts && c.parent.is_none())
        .filter_map(|c| {
            let amount = of(book, &sums, &c.id).0;
            (amount > 0).then(|| MoneyPart {
                category: c.id.clone(),
                amount,
            })
        })
        .collect();
    MoneyFlow {
        month: month.map(month_of),
        state,
        money_in,
        spent,
        left: money_in.saturating_sub(spent),
        parts,
    }
}

/// What a period's categories are set against.
enum Against<'a> {
    Nothing,
    /// This period and the one before, up to the same day of each.
    Before(Sums<'a>, Sums<'a>),
    /// A single month, against a usual one by the same day.
    Usual(&'a Month<'a>),
}

impl Against<'_> {
    /// What a category has more than it.
    fn change(&self, book: &Book, category: &str) -> Option<i64> {
        match self {
            Self::Nothing => None,
            Self::Before(now, then) => {
                let of = |sums: &Sums| of(book, sums, category).0;
                Some(of(now).saturating_sub(of(then)))
            }
            Self::Usual(month) => month.change(book, category),
        }
    }
}

/// What there was more of now than then.
fn change(book: &Book, now: &[&Item], then: &[&Item]) -> MoneyChange {
    let of = |items| flow(book, None, MoneyMonthState::Open, items);
    let (now, then) = (of(now), of(then));
    MoneyChange {
        money_in: now.money_in.saturating_sub(then.money_in),
        spent: now.spent.saturating_sub(then.spent),
        left: now.left.saturating_sub(then.left),
    }
}

/// The months the categories' small lines are of: the period's, or for a single month that one
/// and up to six before it, from the first with anything.
fn trend(book: &Book, span: Days, one: Option<i32>) -> Vec<i32> {
    match one {
        Some(last) => {
            let first = book.range().map_or(last, |r| r.0);
            ((last - 6).max(first).min(last)..=last).collect()
        }
        None => span.slices().map(|s| s.0).collect(),
    }
}

/// The sums by category of each month of the trend: as much of it as the period has, and all of
/// one before a single month.
fn by_month<'a>(items: &[&'a Item], trend: &[i32], span: Days, single: bool) -> Vec<Sums<'a>> {
    trend
        .iter()
        .map(|&m| {
            let mut days = Days::months(m, m);
            if !(single && m < month(span.from)) {
                days.from = days.from.max(span.from);
                days.to = days.to.min(span.to);
            }
            sums(&within(items, days))
        })
        .collect()
}

/// The categories that count, or those that do not, largest first, each with its
/// subcategories.
fn categories(
    book: &Book,
    counts: bool,
    mine: &[&Item],
    now: &Sums,
    against: &Against,
    months: &[Sums],
) -> Vec<MoneyCompared> {
    let mut filed: HashMap<&str, Vec<&Item>> = HashMap::new();
    for item in mine {
        if let Some(category) = &item.line.category {
            filed.entry(category).or_default().push(item);
        }
    }
    let under = |parent: Option<&str>| {
        let mut all: Vec<MoneyCompared> = book
            .categories
            .iter()
            .filter(|c| c.counts == counts && c.parent.as_deref() == parent)
            .filter_map(|c| {
                let (amount, payments) = of(book, now, &c.id);
                let change = against.change(book, &c.id);
                // One with nothing now is there for what it had before, or usually has.
                let gone = change.is_some_and(|c| c != 0);
                (amount != 0 || payments > 0 || gone).then(|| MoneyCompared {
                    category: c.id.clone(),
                    subcategories: Vec::new(),
                    amount,
                    payments,
                    change,
                    months: months.iter().map(|m| of(book, m, &c.id).0).collect(),
                    payees: filed
                        .get(c.id.as_str())
                        .map_or_else(Vec::new, |items| paid(book, items, OPENED)),
                })
            })
            .collect();
        all.sort_by_key(|c| std::cmp::Reverse(c.amount));
        all
    };
    let mut all = under(None);
    for top in &mut all {
        top.subcategories = under(Some(&top.category));
    }
    all
}

/// The largest single payments that count as spent.
fn largest(book: &Book, items: &[&Item], noted: &HashSet<u64>) -> Vec<MoneyRow> {
    let mut all: Vec<&&Item> = items
        .iter()
        .filter(|i| i.line.way == Way::Out)
        .filter(|i| i.line.category.as_deref().is_some_and(|c| book.counts(c)))
        .collect();
    all.sort_by_key(|i| std::cmp::Reverse(i.amount));
    all.iter()
        .take(LARGEST)
        .map(|i| book.row(i, noted))
        .collect()
}

pub(crate) fn payees(book: &Book, items: &[&Item]) -> Vec<MoneyPaid> {
    let counted: Vec<&Item> = items
        .iter()
        .copied()
        .filter(|i| i.line.category.as_deref().is_some_and(|c| book.counts(c)))
        .collect();
    paid(book, &counted, PAYEES)
}

/// Who got the most of what is filed somewhere among `items`.
fn paid(book: &Book, items: &[&Item], most: usize) -> Vec<MoneyPaid> {
    let mut all: HashMap<&str, (i64, u32, &str)> = HashMap::new();
    for item in items {
        let (Some(key), Some(category)) = (&item.line.payee, &item.line.category) else {
            continue;
        };
        let entry = all.entry(key).or_insert((0, 0, category));
        entry.0 = entry.0.saturating_add(item.net());
        entry.1 += u32::from(item.line.way == Way::Out);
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
    paid.truncate(most);
    paid
}

/// A choice of what the balance is of.
struct Choice {
    said: MoneyChoice,
    /// Every account in it: cards that ever shared a bill are one.
    ids: Vec<u64>,
}

/// What the balance can be of: each account, and cards that share a bill as one, which goes by
/// the cards on the newest, as many may have come and gone.
fn choices(book: &Book) -> Vec<Choice> {
    let newest = book.balances.reach.unwrap_or_default();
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
        all.push(Choice { said, ids });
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
pub(crate) fn point(book: &Book, day: i64, of: Option<&[u64]>) -> MoneyPoint {
    point_on(book, &book.balances.on(day, &book.accounts), day, of)
}

/// The same, where what was held and owed on the day is already worked out.
fn point_on(book: &Book, on: &OnDay, day: i64, of: Option<&[u64]>) -> MoneyPoint {
    let mut point = MoneyPoint {
        day: date_of(day),
        amount: None,
        incomplete: false,
        estimated: false,
        after_cards: None,
    };
    let Some(ids) = of else {
        point.amount = on.net();
        point.incomplete = on.incomplete();
        point.estimated = on.estimated();
        point.after_cards = on.after_cards();
        return point;
    };
    // Cards chosen together may stand on a bill each by now.
    let lines = counted(on, ids);
    let unknown = ids
        .iter()
        .any(|id| on.unknown.contains(id) || on.unknown_cards.contains(id));
    if !lines.is_empty() {
        point.amount = Some(total(lines.iter().map(|l| l.balance.amount)));
        point.incomplete = unknown;
        point.estimated = lines.iter().any(|l| l.balance.worked_out);
    } else if book.balances.nothing_yet(ids, day) {
        point.amount = Some(0);
    } else {
        point.incomplete = true;
    }
    point
}

/// Net balance at the end of `day`, where it is known.
pub(crate) fn net(book: &Book, day: i64) -> Option<MoneyPoint> {
    Some(point(book, day, None)).filter(|p| p.amount.is_some())
}

/// The days the balance's course has a point for: of the accounts `of`, or those net is of.
pub(crate) fn course_days(book: &Book, span: Days, of: Option<&[u64]>) -> Vec<i64> {
    let known = || {
        book.accounts
            .iter()
            .filter(|a| match of {
                Some(ids) => ids.contains(&a.id),
                None => a.kind == MoneyAccountKind::Bank,
            })
            .filter_map(|a| book.balances.known(a.id))
    };
    let first = known().map(|k| k.0).min();
    let newest = known().map(|k| k.1).max();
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
    Choice { said, ids }: &Choice,
) -> Option<MoneyCourse> {
    let mut known = None;
    let (amounts, estimated): (Vec<Option<i64>>, Vec<bool>) = shared
        .iter()
        .map(|(&day, on)| {
            if on.apart(ids) {
                return (None, false);
            }
            if on.of(ids).next().is_some() {
                // The oldest of what it is made of.
                known = on.of(ids).filter_map(|l| l.as_of).min().or(Some(day));
            }
            let point = point_on(book, on, day, Some(ids));
            (point.amount, point.estimated)
        })
        .unzip();
    let (known, (&last, _)) = (known?, shared.last_key_value()?);
    Some(MoneyCourse {
        id: said.id.clone(),
        name: said.name.clone(),
        kind: said.kind,
        as_of: (known < last).then(|| date_of(known)),
        amounts,
        estimated,
    })
}

/// Less than this from usual is as usual.
const AS_USUAL: i64 = 10_000;

/// Counted spending by category, up to and with each day of a month.
struct Running<'a> {
    first: i64,
    days: Vec<Sums<'a>>,
}

impl<'a> Running<'a> {
    fn new(book: &'a Book, month: i32) -> Self {
        let (first, last) = month_days(month);
        let items: Vec<&Item> = book
            .items
            .iter()
            .filter(|i| i.month == month && !i.hidden())
            .collect();
        let mut sum = Sums::new();
        let mut all = Vec::new();
        for day in first..=last {
            for (category, (amount, payments)) in sums(&within(&items, Days { from: day, to: day }))
            {
                if book.counts(category) {
                    let entry = sum.entry(category).or_default();
                    entry.0 = entry.0.saturating_add(amount);
                    entry.1 += payments;
                }
            }
            all.push(sum.clone());
        }
        Self { first, days: all }
    }

    /// The sums by the end of the `n`th day, counting from none. A day past the month's end is
    /// its last.
    fn by(&self, n: usize) -> Option<&Sums<'a>> {
        self.days.get(n.min(self.days.len().saturating_sub(1)))
    }

    fn spent(&self, n: usize) -> i64 {
        self.by(n).map_or(0, |s| total(s.values().map(|v| v.0)))
    }

    fn of(&self, book: &Book, n: usize, category: &str) -> i64 {
        self.by(n).map_or(0, |s| of(book, s, category).0)
    }
}

/// A month day by day, and the months a usual one is made of.
struct Month<'a> {
    now: Running<'a>,
    usual: Vec<Running<'a>>,
    /// The last day everything is known for.
    to: Option<i64>,
    /// The last day anything can be.
    reach: Option<i64>,
}

impl<'a> Month<'a> {
    fn new(book: &'a Book, month: i32, today: i64) -> Self {
        // Also where this month is not open, so not `Book::usual_months`.
        let mut before = book.open_months();
        before.retain(|m| *m < month);
        before.drain(..before.len().saturating_sub(6));
        if before.len() < 3 {
            before.clear();
        }
        Self {
            now: Running::new(book, month),
            usual: before.into_iter().map(|m| Running::new(book, m)).collect(),
            to: known_to(book, month, today),
            reach: book
                .balances
                .reach
                .map(|n| n.min(today).min(month_days(month).1)),
        }
    }

    /// The place of a day among the days of the month. None where it is before them.
    fn place(&self, day: Option<i64>) -> Option<usize> {
        usize::try_from(day? - self.now.first).ok()
    }

    /// The place of `to`.
    fn at(&self) -> Option<usize> {
        self.place(self.to)
    }

    /// What is usual by the `n`th day. The month's last day takes each usual month whole.
    fn usual_by(&self, n: usize, of: impl Fn(&Running<'a>, usize) -> i64) -> Option<i64> {
        let n = if n + 1 == self.now.days.len() {
            usize::MAX
        } else {
            n
        };
        let places: Vec<i32> = (0..).take(self.usual.len()).collect();
        let value = |place: i32| {
            let month = usize::try_from(place).ok().and_then(|p| self.usual.get(p));
            month.map_or(0, |m| of(m, n))
        };
        (!places.is_empty()).then(|| Book::average(&places, value))
    }

    /// What a category has against usual by the same day.
    fn change(&self, book: &Book, category: &str) -> Option<i64> {
        let at = self.at()?;
        let usual = self.usual_by(at, |r, n| r.of(book, n, category))?;
        Some(self.now.of(book, at, category).saturating_sub(usual))
    }
}

/// The last day of a month that everything is known for: today or the month's last, or where
/// the account furthest behind ends. One long silent does not hold it up.
fn known_to(book: &Book, month: i32, today: i64) -> Option<i64> {
    let (first, last) = month_days(month);
    let end = last.min(today);
    let upto = |covered: &[(i64, i64)]| {
        let began = covered.first()?.0.max(first);
        let span = covered.iter().find(|s| s.0 <= began && s.1 >= began)?;
        Some(span.1.min(end))
    };
    let holding = book.holding(last);
    let ends: Option<Vec<i64>> = holding.iter().map(|a| upto(&a.covered)).collect();
    ends?.into_iter().min().filter(|to| *to >= first)
}

/// What the pace says in words. `finished` says no day.
fn said(book: &Book, month: &Month, change: Option<i64>, today: i64) -> String {
    let last = month.now.first + i64::try_from(month.now.days.len()).unwrap_or(1) - 1;
    let so_far = if today <= last { "So far. " } else { "" };
    let Some(to) = month.to else {
        let number = month_number(&date_of(month.now.first)).unwrap_or_default();
        let name = month_name(number);
        return format!("{so_far}Compared once bank statements reach {name}.");
    };
    let Some(change) = change else {
        return format!("{so_far}A usual month shows after three months.");
    };
    let by = if to == last {
        String::new()
    } else {
        format!(" by the {}", ordinal(day_of(&date_of(to))))
    };
    if change.abs() < AS_USUAL {
        return format!("About the same as usual{by}.");
    }
    let way = change.signum();
    let mostly = book
        .categories
        .iter()
        .filter(|c| c.counts && c.parent.is_none())
        .map(|c| (way * month.change(book, &c.id).unwrap_or_default(), &c.name))
        .filter(|c| c.0 > 0)
        .max_by_key(|c| c.0);
    let how = if way > 0 { "more" } else { "less" };
    let start = format!("{} {how} than usual{by}", rupees(change.abs()));
    match mostly {
        Some((_, name)) => format!("{start}, mostly {name}."),
        None => format!("{start}."),
    }
}

fn paced(book: &Book, month: &Month, number: i32, today: i64) -> MoneyPace {
    let spent: Vec<i64> = month.place(month.reach).map_or_else(Vec::new, |at| {
        (0..=at).map(|n| month.now.spent(n)).collect()
    });
    let usual: Vec<i64> = (0..month.now.days.len())
        .filter_map(|n| month.usual_by(n, Running::spent))
        .collect();
    let change = month
        .at()
        .and_then(|at| Some(spent.get(at)?.saturating_sub(*usual.get(at)?)));
    MoneyPace {
        month: month_of(number),
        to: month.to.map(date_of),
        sentence: said(book, month, change, today),
        spent,
        usual,
        change,
    }
}

/// How a month goes against a usual one, day by day. Home says it too.
pub(crate) fn pace(book: &Book, month: i32, today: i64) -> MoneyPace {
    paced(book, &Month::new(book, month, today), month, today)
}

pub(crate) fn asked(input: Option<&MoneySpan>) -> Result<Option<Days>, AppError> {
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

/// The accounts whose balance an `id` of `choices` or of a group asks for.
fn asked_of(book: &Book, choices: &[Choice], id: &str) -> Option<Vec<u64>> {
    let chosen = Id::account(id).and_then(|n| choices.iter().find(|c| c.ids.contains(&n)));
    chosen
        .map(|c| c.ids.clone())
        .or_else(|| book.accounts_of(id))
}

pub(crate) fn analysis(run: &Run, input: MoneyAnalysisInput) -> Result<MoneyAnalysis, AppError> {
    let kind = input.kind.unwrap_or(MoneyPeriodKind::ThisMonth);
    let asked = asked(input.span.as_ref())?;
    if asked.is_none() && kind == MoneyPeriodKind::Custom {
        return Err(AppError::validation("Choose the first and last day."));
    }
    let today = days(run.now().get(..10).unwrap_or_default()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let span = asked.unwrap_or_else(|| usual_span(&book, kind, today));
        let choices = choices(&book);
        let of = input
            .account
            .as_deref()
            .map(|id| {
                asked_of(&book, &choices, id)
                    .ok_or_else(|| AppError::validation("That account is not here."))
            })
            .transpose()?;
        // A transfer's receiving side counts nowhere. Newest first, as held.
        let items: Vec<&Item> = book.items.iter().filter(|i| !i.hidden()).collect();
        let (earlier, later) = arrows(kind, span, today);
        let one = single(span, today);
        let month_of_one = one.map(|m| Month::new(&book, m, today));
        let compared = one
            .is_none()
            .then(|| compared(&book, span, today))
            .flatten()
            .filter(|c| covered(&book, &items, c.now) && covered(&book, &items, c.then));
        let mine = within(&items, span);
        let trend = trend(&book, span, one);
        let by_month = by_month(&items, &trend, span, one.is_some());
        let months: Vec<MoneyFlow> = span
            .slices()
            .map(|(m, slice)| {
                let items = within(&mine, slice);
                flow(&book, Some(m), state(&book, slice, &items), &items)
            })
            .collect();
        let sides = compared.map(|c| (within(&mine, c.now), within(&items, c.then)));
        let against = match (&month_of_one, &sides) {
            (Some(month), _) => Against::Usual(month),
            (None, Some((now, then))) => Against::Before(sums(now), sums(then)),
            (None, None) => Against::Nothing,
        };
        let now = sums(&mine);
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
            earlier: earlier
                .filter(|e| held.first.is_some_and(|first| e.to >= first))
                .map(Days::span),
            later: later.map(Days::span),
            compared: compared.map(|c| c.then.span()),
            compared_to: compared
                .filter(|c| c.now.to < span.to)
                .map(|c| date_of(c.now.to)),
            pace: one
                .zip(month_of_one.as_ref())
                .map(|(m, month)| paced(&book, month, m, today)),
            cover: one.and_then(|m| book.cover(m)),
            total: flow(&book, None, whole, &mine),
            change: sides.as_ref().map(|(now, then)| change(&book, now, then)),
            balance: course(&book, &shared, span, of.as_deref()),
            net,
            accounts,
            categories: categories(&book, true, &mine, &now, &against, &by_month),
            uncounted: categories(&book, false, &mine, &now, &against, &by_month),
            payees: payees(&book, &mine),
            largest: largest(&book, &mine, &noted(&inner.store.data)),
            choices: choices.into_iter().map(|c| c.said).collect(),
            months,
            trend: trend.into_iter().map(month_of).collect(),
        })
    })
}
