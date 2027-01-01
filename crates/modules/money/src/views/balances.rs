//! What was held and owed on one day.

use talaria_core::AppError;

use crate::book::balances::{Amount, OnDay};
use crate::book::groups::Group;
use crate::book::{Account, Book};
use crate::ids::Id;
use crate::run::Run;
use crate::text::{date_of, day_and_month, days, month_days, month_name, month_number, total};
use crate::types::{
    MoneyAccountKind, MoneyAccountName, MoneyBalance, MoneyBalances, MoneyBalancesInput,
    MoneyDayBalance, MoneyHolding, MoneyMember, MoneyPoint,
};

/// A day as it may be asked for: a real date of a year a statement could be of.
pub(crate) fn day_input(input: &str) -> Result<i64, AppError> {
    days(input)
        .filter(|_| ("2000-01-01"..="2100-12-31").contains(&input))
        .ok_or_else(|| AppError::validation("That is not a date."))
}

pub(crate) fn account_name(book: &Book, id: u64) -> MoneyAccountName {
    MoneyAccountName {
        id: Id::Account(id).to_string(),
        name: book.account_name(id),
        kind: kind_of(book, id),
    }
}

fn kind_of(book: &Book, id: u64) -> MoneyAccountKind {
    book.account(id).map_or(MoneyAccountKind::Bank, |a| a.kind)
}

fn line(book: &Book, amount: &Amount) -> MoneyBalance {
    MoneyBalance {
        accounts: amount
            .accounts
            .iter()
            .map(|id| account_name(book, *id))
            .collect(),
        endings: amount
            .accounts
            .iter()
            .map(|id| book.account(*id).and_then(|a| a.ending.clone()))
            .collect(),
        balance: amount.balance.clone(),
        as_of: amount.as_of.map(date_of),
    }
}

/// The stretches no statement covers, in words. A single day and a day of another year than
/// `today`'s say their year.
fn gap(account: &Account, today: i64) -> Option<String> {
    let this = date_of(today);
    let said = |date: &str, always: bool| {
        let day = day_and_month(date);
        if always || date.get(..4) != this.get(..4) {
            format!("{day} {}", &date[..4])
        } else {
            day
        }
    };
    let gaps: Vec<String> = account
        .covered
        .windows(2)
        .map(|w| {
            let (from, to) = (date_of(w[0].1 + 1), date_of(w[1].0 - 1));
            let whole = from.ends_with("-01")
                && date_of(w[1].0).ends_with("-01")
                && from.get(..7) == to.get(..7);
            if whole {
                let month = month_number(&from).map_or("", month_name);
                format!("{month} {}", &from[..4])
            } else if from == to {
                said(&from, true)
            } else {
                format!("{} to {}", said(&from, false), said(&to, false))
            }
        })
        .collect();
    (!gaps.is_empty()).then(|| format!("Nothing for {}", gaps.join(", ")))
}

fn member(book: &Book, account: &Account, today: i64) -> MoneyMember {
    let transactions = book.items.iter().filter(|i| i.account == account.id);
    MoneyMember {
        id: Id::Account(account.id).to_string(),
        name: account.name.clone(),
        kind: account.kind,
        ending: account.ending.clone(),
        transactions: u32::try_from(transactions.count()).unwrap_or(u32::MAX),
        from: account.covered.first().map(|s| date_of(s.0)),
        to: account.covered.last().map(|s| date_of(s.1)),
        gap: gap(account, today),
    }
}

/// The amounts that make up what `ids` held or owed, each bill once. Those long silent are
/// left out beside ones that are not, as Net balance leaves them out.
pub(crate) fn counted<'a>(on: &'a OnDay, ids: &'a [u64]) -> Vec<&'a Amount> {
    let old = |line: &Amount| on.old.iter().any(|o| std::ptr::eq(o, line));
    let mut lines: Vec<&Amount> = on.of(ids).collect();
    if lines.iter().any(|l| !old(l)) {
        lines.retain(|l| !old(l));
    }
    lines
}

/// One row of Accounts, and the head of an account's page: a single account, or a group.
pub(crate) fn holding(
    book: &Book,
    on: &OnDay,
    ids: &[u64],
    group: Option<&Group>,
    course_days: &[i64],
) -> MoneyHolding {
    let first = ids.first().copied().unwrap_or_default();
    let kind = kind_of(book, first);
    let owed = kind != MoneyAccountKind::Bank;
    let lines = counted(on, ids);
    let (older, accounts): (Vec<&Account>, Vec<&Account>) = ids
        .iter()
        .filter_map(|id| book.account(*id))
        .partition(|a| group.is_some() && book.balances.silent(a, on.day));
    let course = course_days
        .iter()
        .map(|&day| {
            let then = book.balances.on(day, &book.accounts);
            let lines = counted(&then, ids);
            (!lines.is_empty()).then(|| total(lines.iter().map(|l| l.balance.amount)))
        })
        .collect();
    let mut all: Vec<MoneyBalance> = lines.iter().map(|l| line(book, l)).collect();
    all.sort_by(|a, b| {
        let first = |l: &MoneyBalance| l.accounts.first().map(|a| a.name.clone());
        first(a).cmp(&first(b))
    });
    MoneyHolding {
        id: group.map_or_else(|| Id::Account(first).to_string(), |g| g.id.clone()),
        name: group.map_or_else(|| book.account_name(first), |g| g.name.clone()),
        kind,
        group: group.is_some(),
        accounts: accounts.iter().map(|a| member(book, a, on.day)).collect(),
        older: older.iter().map(|a| member(book, a, on.day)).collect(),
        lines: all,
        balance: (!lines.is_empty()).then(|| MoneyDayBalance {
            amount: total(lines.iter().map(|l| l.balance.amount)),
            owed,
            worked_out: lines.iter().any(|l| l.balance.worked_out),
        }),
        as_of: lines.iter().filter_map(|l| l.as_of).min().map(date_of),
        course,
    }
}

/// Whether a statement of any of `ids` begins by `day`.
fn existed(book: &Book, ids: &[u64], day: i64) -> bool {
    let mut accounts = ids.iter().filter_map(|id| book.account(*id));
    accounts.any(|a| a.covered.first().is_some_and(|s| s.0 <= day))
}

/// The holdings of one kind, groups first, each kind of row by name. `old` picks those long
/// silent, whatever their kind.
fn holdings(
    book: &Book,
    on: &OnDay,
    course_days: &[i64],
    wanted: impl Fn(MoneyAccountKind, bool) -> bool,
) -> Vec<MoneyHolding> {
    let alone = book
        .accounts
        .iter()
        .filter(|a| book.group_of(a.id).is_none())
        .map(|a| (std::slice::from_ref(&a.id), None));
    let groups = book.groups.iter().map(|g| (g.accounts.as_slice(), Some(g)));
    let mut all: Vec<MoneyHolding> = groups
        .chain(alone)
        // Every one that existed by then has its row, whether an amount is known or not.
        .filter(|(ids, _)| on.of(ids).next().is_some() || existed(book, ids, on.day))
        .filter(|(ids, _)| {
            let kind = kind_of(book, ids.first().copied().unwrap_or_default());
            let old = if on.of(ids).next().is_some() {
                on.apart(ids)
            } else {
                let mut accounts = ids.iter().filter_map(|id| book.account(*id));
                accounts.all(|a| book.balances.silent(a, on.day))
            };
            wanted(kind, old)
        })
        .map(|(ids, group)| holding(book, on, ids, group, course_days))
        .collect();
    all.sort_by(|a, b| (!a.group, &a.name).cmp(&(!b.group, &b.name)));
    all
}

fn names(book: &Book, ids: impl Iterator<Item = u64>) -> Vec<String> {
    let mut all: Vec<String> = ids.map(|id| book.account_name(id)).collect();
    all.sort();
    all
}

/// The end of the month before `day`, and the one after it.
fn month_ends(day: i64) -> (i64, i64) {
    let month = month_number(&date_of(day)).unwrap_or_default();
    let (_, last) = month_days(month);
    let next = if day < last {
        last
    } else {
        month_days(month + 1).1
    };
    (month_days(month - 1).1, next)
}

/// The twelve month ends before `day`, and the day.
pub(crate) fn course_days(day: i64) -> Vec<i64> {
    let month = month_number(&date_of(day)).unwrap_or_default();
    let mut days: Vec<i64> = (month - 12..month).map(|m| month_days(m).1).collect();
    days.push(day);
    days
}

pub(crate) fn balances(run: &Run, input: MoneyBalancesInput) -> Result<MoneyBalances, AppError> {
    let asked = input.day.as_deref().map(day_input).transpose()?;
    let today = run.now().get(..10).unwrap_or_default().to_string();
    let now = days(&today).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let held = &book.balances;
        let day = asked.unwrap_or(now);
        let (before, after) = month_ends(day);
        let has_before = held.first.is_some_and(|first| before >= first);
        let has_after = day < now
            && held.newest.is_some_and(|newest| {
                let month = month_number(&date_of(after)).unwrap_or_default();
                month_days(month).0 <= newest
            });
        let on = held.on(day, &book.accounts);
        let course_days = course_days(day);
        let of = |kind| holdings(&book, &on, &course_days, |k, old| k == kind && !old);
        let course = course_days
            .iter()
            .map(|&d| {
                let then = held.on(d, &book.accounts);
                MoneyPoint {
                    day: date_of(d),
                    amount: then.net(),
                    incomplete: then.incomplete(),
                }
            })
            .collect();
        Ok(MoneyBalances {
            day: date_of(day),
            today: today.clone(),
            earlier: has_before.then(|| date_of(before)),
            later: has_after.then(|| date_of(after.min(now))),
            net: on.net(),
            held: on.held(),
            owed: on.owed(),
            behind: names(&book, on.behind()),
            unknown: names(&book, on.unknown.iter().copied()),
            unknown_cards: names(&book, on.unknown_cards.iter().copied()),
            bank: of(MoneyAccountKind::Bank),
            cards: of(MoneyAccountKind::Card),
            loans: of(MoneyAccountKind::Loan),
            old: holdings(&book, &on, &course_days, |_, old| old),
            course,
        })
    })
}
