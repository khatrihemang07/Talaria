//! When a statement counts and when it stops, its accounts, and taking it out again.

use std::collections::{BTreeMap, HashMap, HashSet};

use talaria_core::AppError;

use crate::book::groups;
use crate::model::{Account, Printing, State, Statement, Transaction, covered};
use crate::reader::{Kind, Section};
use crate::same;
use crate::store::Store;
use crate::text::days;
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

/// What a payment app calls the account of a section, as one label.
fn label(section: &Section) -> (Option<String>, Option<String>) {
    let low = |text: &Option<String>| text.as_deref().map(str::to_lowercase);
    (low(&section.account.issuer), low(&section.account.mask))
}

/// The account a section of a payment app's export is about, if that can be told: the one a
/// label like it was counted on before, else the one its digits fit, whatever its kind, else
/// the one its rows pair with.
fn app_account(store: &Store, section: &Section) -> Option<u64> {
    counted_before(store, section)
        .or_else(|| by_digits(store, section))
        .or_else(|| by_pairs(store, section))
}

fn live(store: &Store, account: u64) -> bool {
    store.data.accounts.get(&account).is_some_and(|a| a.live)
}

fn counted_before(store: &Store, section: &Section) -> Option<u64> {
    let wanted = label(section);
    let before = store
        .data
        .statements
        .values()
        .rev()
        .filter(|s| s.payments() && matches!(s.state, State::Counted | State::Removed));
    before
        .flat_map(|s| {
            let sections = s.answer.iter().flat_map(|a| &a.statements);
            sections.zip(s.accounts.iter().copied())
        })
        .filter(|(theirs, _)| label(theirs) == wanted)
        .find_map(|(_, account)| account.filter(|a| live(store, *a)))
}

fn by_digits(store: &Store, section: &Section) -> Option<u64> {
    let digits = visible_digits(section)?;
    let issuer = section.account.issuer.as_deref();
    let mut fit = store.data.accounts.values().filter(|a| {
        a.live
            && same_issuer(issuer, &a.issuer)
            && a.digits
                .iter()
                .any(|d| d.ends_with(&digits) || digits.ends_with(d.as_str()))
    });
    let first = fit.next()?;
    fit.next().is_none().then_some(first.id)
}

/// What one account's transactions say of a section's rows.
#[derive(Default)]
struct Fit {
    /// The first and last day it has anything on.
    days: Option<(i64, i64)>,
    /// Rows that pair with one of its transactions, each with a transaction of its own.
    paired: HashSet<usize>,
    taken: HashSet<u64>,
}

/// The account by far most of the rows pair with: by reference, else by amount and day. By
/// amount nearly every row inside the days the account has anything on must pair, and twice as
/// many as with any other account.
fn by_pairs(store: &Store, section: &Section) -> Option<u64> {
    let rows = &section.transactions;
    let enough = rows.len().min(3);
    let mut fits: BTreeMap<u64, Fit> = BTreeMap::new();
    let mut by_sum: HashMap<(bool, i64), Vec<&Transaction>> = HashMap::new();
    for t in store.data.transactions.values() {
        let Some(day) = t
            .printings
            .iter()
            .filter(|p| p.live)
            .find_map(|p| days(&p.date))
        else {
            continue;
        };
        if live(store, t.account) {
            let fit = fits.entry(t.account).or_default();
            let (from, to) = fit.days.unwrap_or((day, day));
            fit.days = Some((from.min(day), to.max(day)));
            by_sum.entry((t.out, t.amount)).or_default().push(t);
        }
    }
    let mut named: BTreeMap<u64, usize> = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        let out = row.direction == crate::reader::Direction::Debit;
        let mut referred = HashSet::new();
        for t in by_sum.get(&(out, row.amount_paise)).into_iter().flatten() {
            let Some(by_reference) = same::could_be(row, true, t) else {
                continue;
            };
            if by_reference {
                referred.insert(t.account);
            }
            if let Some(fit) = fits.get_mut(&t.account)
                && !fit.paired.contains(&i)
                && fit.taken.insert(t.id)
            {
                fit.paired.insert(i);
            }
        }
        if let [only] = referred.into_iter().collect::<Vec<_>>()[..] {
            *named.entry(only).or_default() += 1;
        }
    }
    let total: usize = named.values().sum();
    let leader = named.into_iter().max_by_key(|n| n.1);
    if let Some((account, n)) = leader
        && n >= enough
        && n * 10 >= total * 9
    {
        return Some(account);
    }
    let mut most: Vec<(usize, u64)> = fits.iter().map(|(id, f)| (f.paired.len(), *id)).collect();
    most.sort_unstable_by(|a, b| b.cmp(a));
    let (n, account) = *most.first()?;
    let second = most.get(1).map_or(0, |m| m.0);
    let (from, to) = fits.get(&account)?.days?;
    let inside = rows
        .iter()
        .filter_map(|r| days(&r.date))
        .filter(|d| (from - 1..=to + 1).contains(d))
        .count();
    (n >= enough && n > 0 && n * 10 >= inside * 9 && n >= 2 * second).then_some(account)
}

/// Whether only a payment app tells of an account: no counted statement has it.
pub(crate) fn app_only(store: &Store, account: u64) -> bool {
    let has = |payments: bool, counted: bool| {
        store.data.statements.values().any(|s| {
            s.payments() == payments
                && (!counted || s.state == State::Counted)
                && s.accounts.contains(&Some(account))
        })
    };
    live(store, account) && has(true, false) && !has(false, true)
}

fn fits_digits(account: &Account, section: &Section) -> bool {
    visible_digits(section).is_none_or(|digits| {
        account.digits.is_empty()
            || account
                .digits
                .iter()
                .any(|d| d.ends_with(&digits) || digits.ends_with(d.as_str()))
    })
}

/// `by_pairs` from the other side, for a statement whose account is not known: the one account
/// only a payment app tells of, of whose transactions inside the statement's days nearly all
/// pair with its rows. Where another has half as many, the user says.
fn by_app_pairs(store: &Store, section: &Section) -> Option<u64> {
    let (from, to) = covered(section);
    let (from, to) = (days(from?)?, days(to?)?);
    let rows: Vec<_> = section.transactions.iter().collect();
    let issuer = section.account.issuer.as_deref();
    let candidates = store.data.accounts.values().filter(|a| {
        same_issuer(issuer, &a.issuer) && fits_digits(a, section) && app_only(store, a.id)
    });
    // The pairs inside the days, and whether they are enough, for each.
    let found: Vec<(usize, bool, u64)> = candidates
        .map(|account| {
            let held: Vec<&Transaction> = store
                .data
                .transactions
                .values()
                .filter(|t| t.account == account.id && t.printings.iter().any(|p| p.live))
                .collect();
            let paired: HashSet<u64> = same::pair(&rows, false, &held)
                .into_iter()
                .flatten()
                .collect();
            let inside: Vec<u64> = held
                .iter()
                .filter(|t| {
                    let mut dates = t.printings.iter().filter(|p| p.live);
                    dates.any(|p| days(&p.date).is_some_and(|d| (from..=to).contains(&d)))
                })
                .map(|t| t.id)
                .collect();
            let n = inside.len();
            let pairs = inside.iter().filter(|id| paired.contains(id)).count();
            let enough = pairs > 0 && pairs >= n.min(3) && pairs * 10 >= n * 9;
            (pairs, enough, account.id)
        })
        .collect();
    let (pairs, _, account) = *found.iter().filter(|f| f.1).max_by_key(|f| f.0)?;
    let competes = found.iter().any(|f| f.2 != account && f.0 * 2 > pairs);
    (!competes).then_some(account)
}

/// The account of each section of a file: the one already chosen, else the one that can be told
/// without asking. Two accounts of one file are never told to be the same one of an app's.
pub(crate) fn resolve_all(
    store: &Store,
    sections: &[Section],
    chosen: &[Option<u64>],
    app: bool,
) -> Vec<Option<u64>> {
    let chosen = |i: usize| chosen.get(i).copied().flatten().filter(|a| live(store, *a));
    let mut found: Vec<Option<u64>> = sections
        .iter()
        .enumerate()
        .map(|(i, section)| {
            chosen(i).or_else(|| {
                if app {
                    app_account(store, section)
                } else {
                    account_of(store, section).or_else(|| by_app_pairs(store, section))
                }
            })
        })
        .collect();
    if !app {
        let told = found.clone();
        for (i, account) in found.iter_mut().enumerate() {
            let another = |(j, other): (usize, &Option<u64>)| {
                *other == *account && new_key(&sections[j], app) != new_key(&sections[i], app)
            };
            if chosen(i).is_none()
                && account.is_some_and(|a| app_only(store, a))
                && told.iter().enumerate().any(another)
            {
                *account = None;
            }
        }
    }
    found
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
    statement.accounts = resolve_all(store, &answer.statements, &statement.accounts, payments);
    // A payment app prints no figures to check.
    let state = if statement.accounts.iter().any(Option::is_none) {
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
    if state == State::Counted {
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
    for account in statement.accounts.clone().into_iter().flatten() {
        if let Some(mut a) = store.data.accounts.get(&account).cloned() {
            a.live = true;
            store.put_account(a)?;
        }
    }
    // One removed before app files had accounts has none yet, and may have to ask.
    if statement.payments() {
        let since = statement.added.clone();
        return advance(store, id, &since).map(drop);
    }
    statement.state = State::Counted;
    put_in(store, &statement)?;
    store.put_statement(statement)
}

/// Files of a payment app counted before their rows were transactions are counted again, once.
/// One whose account cannot be told stops and asks; a removed or left out one stays so.
pub(crate) fn count_payments_already_here(store: &mut Store, now: &str) -> Result<(), AppError> {
    const DONE: &str = "payments_counted";
    if store.meta(DONE)?.is_some() {
        return Ok(());
    }
    let mut waiting: Vec<u64> = store
        .data
        .statements
        .values()
        .filter(|s| s.state == State::Counted && s.payments())
        .map(|s| s.id)
        .collect();
    // Again while one counted tells which account another is about.
    loop {
        let before = waiting.len();
        let mut stopped = Vec::new();
        for id in waiting {
            if !advance(store, id, now)? {
                stopped.push(id);
            }
        }
        waiting = stopped;
        if waiting.is_empty() || waiting.len() == before {
            break;
        }
    }
    store.set_meta(DONE, "1")
}

/// Places a statement's rows on the accounts now chosen, as its reading is now: as further
/// printings of what is held, or as new transactions. A transaction it had before keeps its id,
/// and so what the user said of it, also where the account or the text is another now.
fn put_in(store: &mut Store, statement: &Statement) -> Result<(), AppError> {
    let Some(answer) = statement.answer.as_ref() else {
        return Ok(());
    };
    let app = statement.payments();
    if !app {
        take_over(store, statement)?;
    }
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
        let paired = same::pair(&just, app, &held);
        for ((place, row), found) in rows.into_iter().zip(paired) {
            let printing = Printing {
                statement: statement.id,
                place,
                live: true,
                app,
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

/// Whether an account still has the name it was suggested under for an app's label.
fn only_suggested(store: &Store, account: &Account) -> bool {
    let theirs = store.data.statements.values().filter(|s| s.payments());
    theirs
        .flat_map(|s| {
            let sections = s.answer.iter().flat_map(|a| &a.statements);
            sections.zip(&s.accounts)
        })
        .filter(|(_, id)| **id == Some(account.id))
        .any(|(section, _)| {
            let more = account.name.strip_prefix(&plain_name(section));
            more.is_some_and(|m| m.chars().all(|c| c == ' ' || c.is_ascii_digit()))
        })
}

/// A statement says what an account is. One only a payment app told of takes the statement's
/// kind, bank and digits, and its name where it had only a suggested one. Any other gets the
/// bank's name where it had none.
fn take_over(store: &mut Store, statement: &Statement) -> Result<(), AppError> {
    let sections = statement.answer.iter().flat_map(|a| &a.statements);
    for (section, id) in sections.zip(&statement.accounts) {
        let Some(mut account) = id.and_then(|id| store.data.accounts.get(&id)).cloned() else {
            continue;
        };
        let app = app_only(store, account.id);
        if let Some(issuer) = &section.account.issuer
            && (app || account.issuer.is_empty())
        {
            account.issuer.clone_from(issuer);
        }
        if app {
            account.kind = kind_of(section);
            if let Some(digits) = visible_digits(section)
                && !account.digits.contains(&digits)
            {
                account.digits.push(digits);
            }
            let name = plain_name(section);
            if only_suggested(store, &account) && !name_taken(store, &name, Some(account.id)) {
                account.name = name;
            }
        }
        store.put_account(account)?;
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
    let unnumbered = visible_digits(section).is_none() && section.account.kind.is_none();
    if issuer.is_empty()
        && unnumbered
        && let Some(label) = &section.account.mask
    {
        label.chars().take(40).collect()
    } else if issuer.is_empty() {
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
pub(crate) fn new_key(
    section: &Section,
    app: bool,
) -> (Option<String>, Option<String>, Option<String>) {
    // Each label of an app is asked about by itself.
    if app {
        let (issuer, mask) = label(section);
        return (issuer, None, mask);
    }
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
