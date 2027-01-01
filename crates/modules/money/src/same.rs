//! Telling a transaction already held from a new one. The same one appears in overlapping
//! statements and counts once, yet two look-alikes on one statement are two, so rows are paired
//! one to one. Both must share account, direction and amount, within a day. Then, strongest
//! first, what both printed decides, and a disagreement means they are not the same: the bank's
//! id, the balance after, the reference, and at last the text, on the same day.
//!
//! A payment app's export tells of payments statements tell of too. Between the two only the
//! reference and the amount can be compared: by reference, as far apart as holidays move a
//! payment, and differing ones are never the same; where a side has none, by amount within a
//! day, below every other rule. The
//! app's id and a bank's are never compared. Where a transaction has printings of the row's own
//! sort, statement or app, only those are looked at, so that one of the other sort never makes a
//! row match what its own sort already rules out.
//!
//! What is paid on a bank holiday may stand under its own day on one statement and under the next
//! working day on another. So a few days apart will do too, where the reference agrees, or the
//! balance does and both texts hold the same long transaction id.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::model::{Printing, Transaction};
use crate::reader::Row;
use crate::text::days;

/// How much two texts must share, in pairs of letters, out of 100.
const ALIKE: u32 = 60;
/// How far a run of holidays can move a payment, in days.
const HOLIDAYS: i64 = 4;
/// How long a word with digits in it is, to be taken for the id of one transaction. A cash
/// machine's or a shop's number is shorter.
const ID: usize = 16;
/// A text that begins another counts only when at least this long.
const PREFIX: usize = 8;

/// The place of a reference among what decides, and of the amount alone between the two sorts.
const REFERENCE: u8 = 2;
const AMOUNT: u8 = 4;

/// What decided, strongest first, then days apart, then how alike.
type Verdict = (u8, i64, Reverse<u32>);

fn plain(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

fn alike(a: &str, b: &str) -> Option<u32> {
    let (a, b) = (plain(a), plain(b));
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if short == long || (short.chars().count() >= PREFIX && long.starts_with(short.as_str())) {
        return Some(100);
    }
    let pairs = |text: &str| {
        let chars: Vec<char> = text.chars().collect();
        chars.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
    };
    let (first, second) = (pairs(&a), pairs(&b));
    let mut left: HashMap<(char, char), u32> = HashMap::new();
    for pair in &first {
        *left.entry(*pair).or_default() += 1;
    }
    let mut shared = 0;
    for pair in &second {
        if let Some(n) = left.get_mut(pair).filter(|n| **n > 0) {
            *n -= 1;
            shared += 1;
        }
    }
    let score = u32::try_from(200 * shared / (first.len() + second.len()).max(1)).unwrap_or(0);
    (score >= ALIKE).then_some(score)
}

/// Both texts hold one transaction's id, and it is the same.
fn same_id(a: &str, b: &str) -> bool {
    let ids = |text: &str| -> HashSet<String> {
        plain(text)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= ID && w.chars().any(|c| c.is_ascii_digit()))
            .map(str::to_owned)
            .collect()
    };
    !ids(a).is_disjoint(&ids(b))
}

/// Each printed, and equal or not.
fn both(a: Option<&String>, b: Option<&String>) -> Option<bool> {
    a.zip(b).map(|(a, b)| a == b)
}

/// What decided where the row, from a payment app or not as `app` says, is another printing of
/// `held`.
fn verdict(row: &Row, app: bool, held: &Transaction) -> Option<Verdict> {
    let day = days(&row.date)?;
    let of_its_sort = held.printings.iter().any(|p| p.app == app);
    let printings = held
        .printings
        .iter()
        .filter(|p| !of_its_sort || p.app == app);
    if !of_its_sort {
        return across(row, day, &printings.collect::<Vec<_>>());
    }
    let own = if app { export } else { bank };
    printings.filter_map(|p| own(row, day, p)).min()
}

/// A statement's row against a statement's printing.
fn bank(row: &Row, day: i64, p: &Printing) -> Option<Verdict> {
    let apart = (days(&p.date)? - day).abs();
    if apart > HOLIDAYS {
        return None;
    }
    let near = apart <= 1;
    let decided = |rung, closeness| Some((rung, apart, Reverse(closeness)));
    if let Some(same) = both(row.source_id.as_ref(), p.source_id.as_ref()) {
        return decided(0, 0).filter(|_| same);
    }
    if let (Some(a), Some(b)) = (row.balance_paise, p.balance) {
        let sure = || {
            both(row.reference.as_ref(), p.reference.as_ref())
                .unwrap_or_else(|| same_id(&row.description, &p.text))
        };
        return decided(1, 0).filter(|_| a == b && (near || sure()));
    }
    if let Some(same) = both(row.reference.as_ref(), p.reference.as_ref()) {
        return decided(2, 0).filter(|_| same);
    }
    if apart != 0 {
        return None;
    }
    decided(3, alike(&row.description, &p.text)?)
}

/// An app's row against an app's printing: its id, else the reference and the day.
fn export(row: &Row, day: i64, p: &Printing) -> Option<Verdict> {
    let apart = (days(&p.date)? - day).abs();
    let decided = |rung, closeness| Some((rung, apart, Reverse(closeness)));
    if let Some(same) = both(row.source_id.as_ref(), p.source_id.as_ref()) {
        return decided(0, 0).filter(|_| same && apart <= HOLIDAYS);
    }
    if apart != 0 {
        return None;
    }
    if let Some(same) = both(row.reference.as_ref(), p.reference.as_ref()) {
        return decided(REFERENCE, 0).filter(|_| same);
    }
    decided(3, alike(&row.description, &p.text)?)
}

/// A row against a transaction told of only by the other sort.
fn across(row: &Row, day: i64, printings: &[&Printing]) -> Option<Verdict> {
    let apart = printings
        .iter()
        .filter_map(|p| Some((days(&p.date)? - day).abs()))
        .min()?;
    let decided = |rung| Some((rung, apart, Reverse(0)));
    let mut references = printings
        .iter()
        .filter_map(|p| p.reference.as_ref())
        .peekable();
    match &row.reference {
        Some(reference) if references.peek().is_some() => {
            decided(REFERENCE).filter(|_| apart <= HOLIDAYS && references.any(|r| r == reference))
        }
        _ => decided(AMOUNT).filter(|_| apart <= 1),
    }
}

/// Whether the row and the transaction, already of one amount and direction, can be the same,
/// and if so whether an id or a reference says it.
pub(crate) fn could_be(row: &Row, app: bool, held: &Transaction) -> Option<bool> {
    verdict(row, app, held).map(|v| v.0 == 0 || v.0 == REFERENCE)
}

/// For each row of one file, the transaction among `held` it is another printing of. Those of
/// `held` must be of the rows' account. Each is paired at most once.
pub(crate) fn pair(rows: &[&Row], app: bool, held: &[&Transaction]) -> Vec<Option<u64>> {
    let mut by_sum: HashMap<(bool, i64), Vec<&Transaction>> = HashMap::new();
    for t in held {
        by_sum.entry((t.out, t.amount)).or_default().push(t);
    }
    let mut candidates = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let out = row.direction == crate::reader::Direction::Debit;
        for t in by_sum.get(&(out, row.amount_paise)).into_iter().flatten() {
            if let Some(found) = verdict(row, app, t) {
                candidates.push((found, i, t.id));
            }
        }
    }
    candidates.sort_unstable();
    let mut taken = HashSet::new();
    let mut paired = vec![None; rows.len()];
    for (_, i, id) in candidates {
        if paired[i].is_none() && taken.insert(id) {
            paired[i] = Some(id);
        }
    }
    paired
}
