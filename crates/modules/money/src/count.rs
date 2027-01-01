//! When a statement counts and when it stops, its accounts, and taking it out again.

use std::collections::HashSet;

use talaria_core::AppError;

use crate::book::groups;
use crate::model::{Account, Printing, State, Statement, Transaction};
use crate::reader::{Kind, Section};
use crate::same;
use crate::store::Store;
use crate::types::MoneyAccountKind;

pub(crate) fn kind_of(section: &Section) -> MoneyAccountKind {
    match section.account.kind.as_deref() {
        Some("credit_card") => MoneyAccountKind::Card,
        Some("loan") => MoneyAccountKind::Loan,
        _ => MoneyAccountKind::Bank,
    }
}

/// The digits after whatever hides the rest of a number.
pub(crate) fn visible_digits(section: &Section) -> Option<String> {
    let mask = section.account.mask.as_deref()?;
    let tidy: String = mask
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let tail: Vec<char> = tidy
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect();
    (tail.len() >= 3).then(|| tail.into_iter().rev().collect())
}

fn same_issuer(a: Option<&str>, b: &str) -> bool {
    a.is_none_or(|a| b.is_empty() || a.eq_ignore_ascii_case(b))
}

/// The account a section is about, if it is one already here.
pub(crate) fn account_of(store: &Store, section: &Section) -> Option<u64> {
    let kind = kind_of(section);
    let issuer = section.account.issuer.as_deref();
    // With neither a bank's name nor a number, it could be any account.
    if issuer.is_none() && visible_digits(section).is_none() {
        return None;
    }
    let mut fit = store.data.accounts.values().filter(|a| {
        a.live
            && a.kind == kind
            && same_issuer(issuer, &a.issuer)
            && match visible_digits(section) {
                Some(digits) => a
                    .digits
                    .iter()
                    .any(|d| d.ends_with(&digits) || digits.ends_with(d.as_str())),
                None => true,
            }
    });
    let first = fit.next()?;
    // Only the one account it can be; where two fit, the user says.
    fit.next().is_none().then_some(first.id)
}

/// Whether the figures allow it to count by itself.
pub(crate) fn adds_up(statement: &Statement) -> bool {
    let checks = || {
        statement
            .answer
            .iter()
            .flat_map(|a| &a.statements)
            .flat_map(|s| &s.checks)
    };
    checks().any(|c| c.outcome == "passed") && !checks().any(|c| c.outcome == "failed")
}

/// Moves a statement that has been read as far as it can go: to a stop, or counted. `true` when
/// it has just been counted.
pub(crate) fn advance(store: &mut Store, id: u64, now: &str) -> Result<bool, AppError> {
    let Some(mut statement) = store.data.statements.get(&id).cloned() else {
        return Ok(false);
    };
    let Some(answer) = statement.answer.as_ref() else {
        return Ok(false);
    };
    let payments = answer.kind == Some(Kind::PaymentHistory);
    statement.accounts.resize(answer.statements.len(), None);
    if !payments {
        for (i, section) in answer.statements.iter().enumerate() {
            let chosen = statement.accounts[i]
                .filter(|a| store.data.accounts.get(a).is_some_and(|a| a.live));
            statement.accounts[i] = chosen.or_else(|| account_of(store, section));
        }
    }
    let state = if !payments && statement.accounts.iter().any(Option::is_none) {
        State::Account
    } else if !payments && !statement.forced && !adds_up(&statement) {
        State::Figures
    } else {
        State::Counted
    };
    if state != statement.state {
        statement.since = now.into();
    }
    statement.state = state;
    if state == State::Counted && !payments {
        put_in(store, &statement)?;
    }
    store.put_statement(statement)?;
    Ok(state == State::Counted)
}

/// Counts a statement again that was counted and taken out.
pub(crate) fn recount(store: &mut Store, id: u64) -> Result<(), AppError> {
    let Some(mut statement) = store.data.statements.get(&id).cloned() else {
        return Ok(());
    };
    statement.state = State::Counted;
    if !statement.payments() {
        put_in(store, &statement)?;
        for account in statement.accounts.clone().into_iter().flatten() {
            if let Some(mut a) = store.data.accounts.get(&account).cloned() {
                a.live = true;
                store.put_account(a)?;
            }
        }
    }
    store.put_statement(statement)
}

/// Places a statement's rows on the accounts now chosen, as its reading is now: as further
/// printings of what is held, or as new transactions. A transaction it had before keeps its id,
/// and so what the user said of it, also where the account or the text is another now.
fn put_in(store: &mut Store, statement: &Statement) -> Result<(), AppError> {
    let Some(answer) = statement.answer.as_ref() else {
        return Ok(());
    };
    let own = |p: &Printing| p.statement == statement.id;
    let before: Vec<u64> = store
        .data
        .transactions
        .values()
        .filter(|t| t.printings.iter().any(own))
        .map(|t| t.id)
        .collect();
    // What only this statement has goes where its section goes now.
    for id in &before {
        let Some(mut t) = store.data.transactions.get(id).cloned() else {
            continue;
        };
        let chosen = t
            .printings
            .first()
            .and_then(|p| statement.accounts.get(p.place.0).copied().flatten());
        if let Some(account) = chosen.filter(|a| *a != t.account && t.printings.iter().all(own)) {
            t.account = account;
            store.put_transaction(t)?;
        }
    }
    let mut accounts: Vec<u64> = statement.accounts.iter().flatten().copied().collect();
    accounts.sort_unstable();
    accounts.dedup();
    let mut placed = HashSet::new();
    for account in accounts {
        let rows: Vec<_> = answer
            .statements
            .iter()
            .enumerate()
            .filter(|(i, _)| statement.accounts[*i] == Some(account))
            .flat_map(|(i, s)| {
                s.transactions
                    .iter()
                    .enumerate()
                    .map(move |(j, r)| ((i, j), r))
            })
            .collect();
        let held: Vec<&Transaction> = store
            .data
            .transactions
            .values()
            .filter(|t| t.account == account)
            .collect();
        let just: Vec<_> = rows.iter().map(|r| r.1).collect();
        let paired = same::pair(&just, &held);
        for ((place, row), found) in rows.into_iter().zip(paired) {
            let printing = Printing {
                statement: statement.id,
                place,
                live: true,
                app: false,
                date: row.date.clone(),
                time: row.time.clone(),
                text: row.description.clone(),
                balance: row.balance_paise,
                reference: row.reference.clone(),
                source_id: row.source_id.clone(),
            };
            let mut t = match found.and_then(|id| store.data.transactions.get(&id)) {
                Some(t) => t.clone(),
                None => Transaction {
                    id: store.next()?,
                    account,
                    out: row.direction == crate::reader::Direction::Debit,
                    amount: row.amount_paise,
                    printings: Vec::new(),
                },
            };
            t.printings.retain(|p| !own(p));
            t.printings.push(printing);
            placed.insert(t.id);
            store.put_transaction(t)?;
        }
    }
    // An old reading's row that is nowhere now goes, unless it is all a transaction has: that
    // one stays unseen, with what was said of it.
    for id in before.into_iter().filter(|id| !placed.contains(id)) {
        if let Some(mut t) = store.data.transactions.get(&id).cloned()
            && !t.printings.iter().all(own)
        {
            t.printings.retain(|p| !own(p));
            store.put_transaction(t)?;
        }
    }
    Ok(())
}

/// Switches a statement's printings off. A transaction no other statement has is no longer seen.
pub(crate) fn take_out(store: &mut Store, id: u64) -> Result<(), AppError> {
    let theirs: Vec<Transaction> = store
        .data
        .transactions
        .values()
        .filter(|t| t.printings.iter().any(|p| p.statement == id && p.live))
        .cloned()
        .collect();
    for mut t in theirs {
        for p in &mut t.printings {
            if p.statement == id {
                p.live = false;
            }
        }
        store.put_transaction(t)?;
    }
    Ok(())
}

/// Forgets that accounts were accepted, where no counted statement is about them.
pub(crate) fn retire(store: &mut Store, accounts: &[u64]) -> Result<(), AppError> {
    for &id in accounts {
        let used = store
            .data
            .statements
            .values()
            .any(|s| s.state == State::Counted && s.accounts.contains(&Some(id)));
        if let Some(mut account) = store.data.accounts.get(&id).cloned()
            && !used
        {
            account.live = false;
            store.put_account(account)?;
        }
    }
    Ok(())
}

/// What an account would be called if it were the only one of its sort.
fn plain_name(section: &Section) -> String {
    let issuer = section.account.issuer.as_deref().unwrap_or_default();
    let what = match kind_of(section) {
        MoneyAccountKind::Card => "Card",
        MoneyAccountKind::Loan => "Loan",
        MoneyAccountKind::Bank => "Bank",
    };
    if issuer.is_empty() {
        format!("{what} account")
    } else if issuer.to_lowercase().ends_with(&what.to_lowercase()) {
        issuer.to_string()
    } else if what == "Bank" {
        format!("{issuer} account")
    } else {
        format!("{issuer} {what}")
    }
}

/// Names for the new accounts of one stop, such as "Harbour Card", as they can all be accepted:
/// none is an account's here or another's of the same stop. Where the plain name is not one
/// account's alone, the ending is added, and a number where that is still not enough.
pub(crate) fn suggested(store: &Store, sections: &[&Section]) -> Vec<String> {
    let plain: Vec<String> = sections.iter().map(|s| plain_name(s)).collect();
    let mut all: Vec<String> = Vec::new();
    for (section, name) in sections.iter().zip(&plain) {
        let free = |name: &str, all: &[String]| {
            !name_taken(store, name, None) && !all.iter().any(|a| a.eq_ignore_ascii_case(name))
        };
        let shared = plain
            .iter()
            .filter(|p| p.eq_ignore_ascii_case(name))
            .count()
            > 1;
        let mut name = name.clone();
        if (shared || !free(&name, &all))
            && let Some(digits) = visible_digits(section)
        {
            name = format!("{name} {}", &digits[digits.len().saturating_sub(4)..]);
        }
        let ended = name.clone();
        let mut nth = 1;
        while !free(&name, &all) {
            nth += 1;
            name = format!("{ended} {nth}");
        }
        all.push(name);
    }
    all
}

pub(crate) const TAKEN: &str = "There is an account of that name.";

/// Whether a group, or an account here other than `but`, has this name, however it is written.
pub(crate) fn name_taken(store: &Store, name: &str, but: Option<u64>) -> bool {
    account_named(store, name, but) || group_named(store, name, None)
}

/// Whether a group other than `but` has this name.
pub(crate) fn group_named(store: &Store, name: &str, but: Option<&str>) -> bool {
    let all = groups::find(&store.data, store.data.accounts.keys().copied());
    all.iter()
        .any(|g| Some(g.id.as_str()) != but && g.name.eq_ignore_ascii_case(name))
}

pub(crate) fn account_named(store: &Store, name: &str, but: Option<u64>) -> bool {
    store.data.accounts.values().any(|a| {
        a.live && Some(a.id) != but && store.data.account_name(a).eq_ignore_ascii_case(name)
    })
}

/// The key under which two sections are about the same new account.
pub(crate) fn new_key(section: &Section) -> (Option<String>, Option<String>, Option<String>) {
    (
        section.account.issuer.as_deref().map(str::to_lowercase),
        section.account.kind.clone(),
        visible_digits(section),
    )
}

/// Accepts an account. One accepted before and taken back comes back as itself.
pub(crate) fn new_account(
    store: &mut Store,
    section: &Section,
    name: &str,
    kind: MoneyAccountKind,
) -> Result<u64, AppError> {
    let issuer = section.account.issuer.clone().unwrap_or_default();
    let digits: Vec<String> = visible_digits(section).into_iter().collect();
    let before = store
        .data
        .accounts
        .values()
        .find(|a| !a.live && a.kind == kind && a.issuer == issuer && a.digits == digits)
        .map(|a| a.id);
    let id = match before {
        Some(id) => id,
        None => store.next()?,
    };
    store.put_account(Account {
        id,
        issuer,
        kind,
        name: name.into(),
        digits,
        live: true,
    })?;
    Ok(id)
}
