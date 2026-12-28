//! What was held and owed on one day.

use talaria_core::AppError;

use crate::book::Book;
use crate::book::balances::Amount;
use crate::ids::Id;
use crate::run::Run;
use crate::text::{date_of, days, month_days, month_number};
use crate::types::{MoneyAccountName, MoneyBalance, MoneyBalances, MoneyBalancesInput};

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
        kind: book
            .account(id)
            .map_or(crate::types::MoneyAccountKind::Bank, |a| a.kind),
    }
}

fn lines(book: &Book, amounts: &[Amount]) -> Vec<MoneyBalance> {
    let mut all: Vec<MoneyBalance> = amounts
        .iter()
        .map(|a| MoneyBalance {
            accounts: a
                .accounts
                .iter()
                .map(|id| account_name(book, *id))
                .collect(),
            endings: a
                .accounts
                .iter()
                .map(|id| book.account(*id).and_then(|a| a.ending.clone()))
                .collect(),
            balance: a.balance.clone(),
            as_of: a.as_of.map(date_of),
        })
        .collect();
    all.sort_by(|a, b| {
        let first = |l: &MoneyBalance| l.accounts.first().map(|a| a.name.clone());
        first(a).cmp(&first(b))
    });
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

pub(crate) fn balances(run: &Run, input: MoneyBalancesInput) -> Result<MoneyBalances, AppError> {
    let asked = input.day.as_deref().map(day_input).transpose()?;
    let today = run.now().get(..10).unwrap_or_default().to_string();
    let now = days(&today).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let held = &book.balances;
        let open = book.open_months().last().map(|m| month_days(*m).1);
        let day = asked.or(open).or(held.newest).unwrap_or(now);
        let (before, after) = month_ends(day);
        let has_before = held.first.is_some_and(|first| before >= first);
        let has_after = held.newest.is_some_and(|newest| {
            let month = month_number(&date_of(after)).unwrap_or_default();
            month_days(month).0 <= newest
        });
        let on = held.on(day, &book.accounts);
        Ok(MoneyBalances {
            day: date_of(day),
            today: today.clone(),
            earlier: has_before.then(|| date_of(before)),
            later: has_after.then(|| date_of(after)),
            net: on.net(),
            held: on.held(),
            owed: on.owed(),
            behind: names(&book, on.behind()),
            unknown: names(&book, on.unknown.iter().copied()),
            unknown_cards: names(&book, on.unknown_cards.iter().copied()),
            bank: lines(&book, &on.bank),
            cards: lines(&book, &on.cards),
            loans: lines(&book, &on.loans),
            old: lines(&book, &on.old),
        })
    })
}
