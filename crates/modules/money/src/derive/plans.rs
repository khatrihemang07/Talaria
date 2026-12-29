//! Card purchases paid in instalments: which rows are one plan, and which purchase it pays.

use std::collections::HashMap;

use super::printed::{Instalment, What};
use super::rows::Row;

/// The days from one instalment to the next, at least and at most.
const APART: std::ops::RangeInclusive<i64> = 25..=35;
const MONTH: i64 = 30;
/// Two instalments of one plan differ by at most one part in this many.
const ALIKE: i64 = 10;
/// How long before its first instalment a purchase is moved.
const BEFORE: i64 = 45;
/// The instalments carry interest, at most one part in this many of the purchase.
const INTEREST: i64 = 2;
/// Or less than it by one part in this many, where a row leaves the tax out.
const SHORT: i64 = 20;

/// One instalment of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Part {
    pub number: u32,
    pub of: u32,
    /// The id of the plan's first instalment here.
    pub plan: i64,
    /// The id of the purchase it pays for, where that is certain.
    pub purchase: Option<i64>,
}

/// The pairs in which each side has no other partner.
fn alone(pairs: &[(usize, usize)]) -> HashMap<usize, usize> {
    let mut firsts: HashMap<usize, usize> = HashMap::new();
    let mut seconds: HashMap<usize, usize> = HashMap::new();
    for &(a, b) in pairs {
        *firsts.entry(a).or_default() += 1;
        *seconds.entry(b).or_default() += 1;
    }
    pairs
        .iter()
        .filter(|(a, b)| firsts[a] == 1 && seconds[b] == 1)
        .copied()
        .collect()
}

/// The only one of the lowest key.
fn best<K: Ord + Copy>(of: impl Iterator<Item = (K, usize)>) -> Option<usize> {
    let mut all: Vec<(K, usize)> = of.collect();
    all.sort_unstable();
    let first = all.first()?;
    all.get(1)
        .is_none_or(|second| second.0 > first.0)
        .then_some(first.1)
}

/// How unlike two instalments of one plan would be: by amount, then by how far from a month
/// apart they are. A first one often differs a little, so the later one's amount is the plan's.
fn unlike(row: &Row<'_>, later: &Row<'_>) -> (i64, i64) {
    let gap = row.day.zip(later.day).map_or(0, |(x, y)| y - x);
    (
        (row.held.amount - later.held.amount).abs(),
        (gap - MONTH).abs(),
    )
}

/// Each instalment's next one, where each is the other's best.
fn chain(rows: &[Row<'_>], instalments: &[usize]) -> HashMap<usize, usize> {
    let mut pairs = Vec::new();
    for &a in instalments {
        let later = instalments.iter().filter(|&&b| follows(&rows[a], &rows[b]));
        pairs.extend(later.map(|&b| (a, b, unlike(&rows[a], &rows[b]))));
    }
    let next = |a| best(pairs.iter().filter(|p| p.0 == a).map(|p| (p.2, p.1)));
    let previous = |b| best(pairs.iter().filter(|p| p.1 == b).map(|p| (p.2, p.0)));
    instalments
        .iter()
        .filter_map(|&a| Some((a, next(a).filter(|&b| previous(b) == Some(a))?)))
        .collect()
}

/// Whether `later` could be the instalment after `row` of the same plan.
fn follows(row: &Row<'_>, later: &Row<'_>) -> bool {
    let (a, b) = (row.held, later.held);
    a.account == b.account
        && row
            .instalment
            .zip(later.instalment)
            .is_some_and(|(x, y)| x.of == y.of && x.number + 1 == y.number)
        && row
            .day
            .zip(later.day)
            .is_some_and(|(x, y)| APART.contains(&(y - x)))
        && (a.amount - b.amount).abs() <= a.amount / ALIKE
}

/// Whether the purchase `credit` moved could be what `first` begins to pay for.
fn pays(credit: &Row<'_>, first: &Row<'_>) -> bool {
    let Some(Instalment { number: 1, of }) = first.instalment else {
        return false;
    };
    let moved = credit.held.amount;
    let all = first.held.amount.saturating_mul(i64::from(of));
    credit.held.account == first.held.account
        && credit
            .day
            .zip(first.day)
            .is_some_and(|(from, to)| (0..=BEFORE).contains(&(to - from)))
        && (moved - moved / SHORT..=moved + moved / INTEREST).contains(&all)
}

/// Each instalment's part, by its row's position. `purchases` has the purchase of each credit
/// that moved one.
pub(super) fn find(rows: &[Row<'_>], purchases: &HashMap<usize, usize>) -> HashMap<usize, Part> {
    let instalments: Vec<usize> = (0..rows.len())
        .filter(|&i| rows[i].instalment.is_some() && rows[i].held.out)
        .collect();
    let next = chain(rows, &instalments);

    let credits = (0..rows.len()).filter(|&i| {
        let row = &rows[i];
        row.what == What::EmiMoved && row.card() && !row.held.out
    });
    let mut fits = Vec::new();
    for credit in credits {
        let firsts = instalments
            .iter()
            .filter(|&&i| pays(&rows[credit], &rows[i]));
        fits.extend(firsts.map(|&i| (i, credit)));
    }
    let moved = alone(&fits);

    let mut parts = HashMap::new();
    // Rows are in order of date, so a plan is met at its first.
    for &start in &instalments {
        if parts.contains_key(&start) {
            continue;
        }
        let purchase = moved
            .get(&start)
            .and_then(|credit| purchases.get(credit))
            .map(|&at| rows[at].held.id);
        let mut at = Some(start);
        while let Some(i) = at {
            if let Some(Instalment { number, of }) = rows[i].instalment {
                let plan = rows[start].held.id;
                parts.insert(
                    i,
                    Part {
                        number,
                        of,
                        plan,
                        purchase,
                    },
                );
            }
            at = next.get(&i).copied();
        }
    }
    parts
}
