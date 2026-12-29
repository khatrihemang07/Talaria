//! Card purchases paid in instalments: which rows are one plan, and which purchase it pays.

use std::collections::HashMap;

use super::printed::What;
use super::rows::Row;

/// The days from one instalment to the next, at least and at most.
const APART: std::ops::RangeInclusive<i64> = 20..=45;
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

/// Whether `later` is the instalment after `row` of the same plan.
fn follows(row: &Row<'_>, later: &Row<'_>) -> bool {
    let (a, b) = (row.held, later.held);
    a.account == b.account
        && row
            .instalment
            .zip(later.instalment)
            .is_some_and(|(x, y)| x.1 == y.1 && x.0 + 1 == y.0)
        && row
            .day
            .zip(later.day)
            .is_some_and(|(x, y)| APART.contains(&(y - x)))
        && (a.amount - b.amount).abs() <= a.amount / ALIKE
}

/// Whether the purchase `credit` moved could be what `first` begins to pay for.
fn pays(credit: &Row<'_>, first: &Row<'_>) -> bool {
    let Some((1, of)) = first.instalment else {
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
    let months: Vec<usize> = (0..rows.len())
        .filter(|&i| rows[i].instalment.is_some() && rows[i].held.out)
        .collect();
    let mut pairs = Vec::new();
    for &a in &months {
        let later = months.iter().filter(|&&b| follows(&rows[a], &rows[b]));
        pairs.extend(later.map(|&b| (a, b)));
    }
    let next = alone(&pairs);

    let credits = (0..rows.len()).filter(|&i| {
        let row = &rows[i];
        row.what == What::EmiMoved && row.card() && !row.held.out
    });
    let mut fits = Vec::new();
    for credit in credits {
        let firsts = months.iter().filter(|&&i| pays(&rows[credit], &rows[i]));
        fits.extend(firsts.map(|&i| (i, credit)));
    }
    let moved = alone(&fits);

    let mut parts = HashMap::new();
    // Rows are in order of date, so a plan is met at its first.
    for &start in &months {
        if parts.contains_key(&start) {
            continue;
        }
        let purchase = moved
            .get(&start)
            .and_then(|credit| purchases.get(credit))
            .map(|&at| rows[at].held.id);
        let mut at = Some(start);
        while let Some(i) = at {
            if let Some((number, of)) = rows[i].instalment {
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
