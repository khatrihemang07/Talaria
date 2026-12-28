//! Telling a transaction already held from a new one. The same one appears in overlapping
//! statements and counts once, yet two look-alikes on one statement are two, so rows are paired
//! one to one. Both must share account, direction and amount, within a day. Then, strongest
//! first, what both printed decides, and a disagreement means they are not the same: the bank's
//! id, the balance after, the reference, and at last the text, on the same day.
//!
//! What is paid on a bank holiday may stand under its own day on one statement and under the next
//! working day on another. So a few days apart will do too, where the reference agrees, or the
//! balance does and both texts hold the same long transaction id.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::model::Transaction;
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

fn verdict(row: &Row, held: &Transaction) -> Option<Verdict> {
    let day = days(&row.date)?;
    held.printings
        .iter()
        .filter_map(|p| {
            let apart = (days(&p.date)? - day).abs();
            if apart > HOLIDAYS {
                return None;
            }
            let near = apart <= 1;
            let decided = |rung, closeness| Some((rung, apart, Reverse(closeness)));
            let same = |a: &Option<String>, b: &Option<String>| {
                a.as_ref().zip(b.as_ref()).map(|(a, b)| a == b)
            };
            if let Some(same) = same(&row.source_id, &p.source_id) {
                return decided(0, 0).filter(|_| same);
            }
            if let (Some(a), Some(b)) = (row.balance_paise, p.balance) {
                let sure = || {
                    same(&row.reference, &p.reference)
                        .unwrap_or_else(|| same_id(&row.description, &p.text))
                };
                return decided(1, 0).filter(|_| a == b && (near || sure()));
            }
            if let Some(same) = same(&row.reference, &p.reference) {
                return decided(2, 0).filter(|_| same);
            }
            if apart != 0 {
                return None;
            }
            decided(3, alike(&row.description, &p.text)?)
        })
        .min()
}

/// For each row of one file, the transaction among `held` it is another printing of. Those of
/// `held` must be of the rows' account. Each is paired at most once.
pub(crate) fn pair(rows: &[&Row], held: &[&Transaction]) -> Vec<Option<u64>> {
    let mut by_sum: HashMap<(bool, i64), Vec<&Transaction>> = HashMap::new();
    for t in held {
        by_sum.entry((t.out, t.amount)).or_default().push(t);
    }
    let mut candidates = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let out = row.direction == crate::reader::Direction::Debit;
        for t in by_sum.get(&(out, row.amount_paise)).into_iter().flatten() {
            if let Some(found) = verdict(row, t) {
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
