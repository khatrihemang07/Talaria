//! Money between the user's own accounts, card bills and loan payments, strongest evidence
//! first. What fits more than one way is left alone: a wrong pair hides spending.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::printed::What;
use super::rows::Row;
use super::{MoneyAccountKind, Own, STALE_DAYS};

/// A card bill may arrive as receipts adding up to this much more (cashback).
const EXTRA_PAISE: i64 = 5_000;
/// Or short of it by one part in this many: the rest was paid with coins or rewards. Counted as
/// spent, the whole bill would count a second time what the cards already show.
const SHORT: i64 = 100;
/// The most cards one payment is split over, and the most receipts weighed at once.
const MAX_SPLIT: usize = 4;
const MAX_POOL: usize = 24;
/// A shorter reference or number is too common to be evidence.
const SURE: usize = 8;
/// How long after its statements end a card's next one is still awaited.
const AWAITED: i64 = 45;

/// What became of the savings and card rows, by position.
#[derive(Default)]
pub(super) struct Found {
    /// A transfer's other side.
    pub other: HashMap<usize, usize>,
    /// Payments towards a card bill that no receipt here settles.
    pub bills: HashSet<usize>,
    /// Payments into an own loan.
    pub loans: HashSet<usize>,
    /// Card bill payments the receipts here cover only in part.
    pub partly: usize,
    /// Card bill payments that wait for a card's statement, with what no receipt covers.
    pub waiting: HashMap<usize, i64>,
}

struct Sides<'a, 'r> {
    rows: &'a [Row<'r>],
    /// Savings debits, and what could receive them: savings credits and card receipts.
    debits: Vec<usize>,
    credits: Vec<usize>,
    /// Credits by amount.
    by_amount: HashMap<i64, Vec<usize>>,
}

impl Sides<'_, '_> {
    fn days_apart(&self, a: usize, b: usize) -> Option<i64> {
        Some((self.rows[a].day? - self.rows[b].day?).abs())
    }

    /// Debits and credits of one amount on two accounts, within `days`, that `evidence` holds for.
    fn pairs(&self, days: i64, evidence: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        for &debit in &self.debits {
            let held = self.rows[debit].held;
            for &credit in self.by_amount.get(&held.amount).into_iter().flatten() {
                if self.rows[credit].held.account != held.account
                    && self.days_apart(debit, credit).is_some_and(|d| d <= days)
                    && evidence(debit, credit)
                {
                    pairs.push((debit, credit));
                }
            }
        }
        pairs
    }
}

/// Takes the pairs in which each side has no other partner and neither is taken.
fn link(found: &mut Found, pairs: &[(usize, usize)]) {
    let mut partners: HashMap<usize, usize> = HashMap::new();
    for &(a, b) in pairs {
        *partners.entry(a).or_default() += 1;
        *partners.entry(b).or_default() += 1;
    }
    for &(a, b) in pairs {
        let alone = partners[&a] == 1 && partners[&b] == 1;
        if alone && !found.other.contains_key(&a) && !found.other.contains_key(&b) {
            found.other.insert(a, b);
            found.other.insert(b, a);
        }
    }
}

/// The long numbers a text prints, whole or starred out but for the last four.
fn numbers<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<(String, bool)> {
    let mut numbers = Vec::new();
    for printed in texts {
        for word in printed.split(|c: char| !c.is_ascii_alphanumeric() && c != '*') {
            let digits = word.trim_start_matches(['X', 'x', '*']);
            let starred = digits.len() < word.len();
            let all = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            if all && (digits.len() >= SURE || (starred && digits.len() >= 4)) {
                numbers.push((digits.to_owned(), starred));
            }
        }
    }
    numbers
}

/// Whether the row prints a number of this account.
pub(super) fn names(row: &Row<'_>, account: &Own) -> bool {
    prints_number(row.texts(), &account.digits)
}

/// Whether any text prints a long number ending in one of `digits`.
pub(crate) fn prints_number<'a>(texts: impl Iterator<Item = &'a str>, digits: &[String]) -> bool {
    let numbers = numbers(texts);
    digits.iter().filter(|d| d.len() >= 4).any(|digits| {
        numbers
            .iter()
            .any(|(number, _)| number.ends_with(digits.as_str()))
    })
}

pub(super) fn references(row: &Row<'_>) -> Vec<String> {
    row.held
        .reference
        .iter()
        .map(|r| r.trim().to_uppercase())
        .filter(|r| r.len() >= SURE)
        .collect()
}

pub(super) fn mentions(row: &Row<'_>, reference: &str) -> bool {
    references(row).iter().any(|r| r == reference)
        || row.texts().any(|printed| {
            printed
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(reference))
        })
}

/// The receipts of one to four cards that could settle `amount`, with how far off each set is.
fn sets(amounts: &[i64], amount: i64) -> Vec<(i64, Vec<usize>)> {
    fn grow(
        amounts: &[i64],
        amount: i64,
        chosen: &mut Vec<usize>,
        sum: i64,
        found: &mut Vec<(i64, Vec<usize>)>,
    ) {
        if !chosen.is_empty() && (amount - amount / SHORT..=amount + EXTRA_PAISE).contains(&sum) {
            found.push(((sum - amount).abs(), chosen.clone()));
        }
        if chosen.len() == MAX_SPLIT {
            return;
        }
        for next in chosen.last().map_or(0, |&last| last + 1)..amounts.len() {
            if sum + amounts[next] <= amount + EXTRA_PAISE {
                chosen.push(next);
                grow(amounts, amount, chosen, sum + amounts[next], found);
                chosen.pop();
            }
        }
    }
    let mut found = Vec::new();
    grow(amounts, amount, &mut Vec::new(), 0, &mut found);
    found
}

/// The card receipts no payment has, by day.
fn unpaired(sides: &Sides<'_, '_>, found: &Found) -> BTreeMap<i64, Vec<usize>> {
    let mut receipts: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for &credit in &sides.credits {
        let row = &sides.rows[credit];
        if let Some(day) = row
            .day
            .filter(|_| row.card() && !found.other.contains_key(&credit))
        {
            receipts.entry(day).or_default().push(credit);
        }
    }
    receipts
}

/// Those within a day of a payment.
fn near(sides: &Sides<'_, '_>, receipts: &BTreeMap<i64, Vec<usize>>, debit: usize) -> Vec<usize> {
    let day = sides.rows[debit].day;
    day.map(|day| {
        receipts
            .range(day - 1..=day + 1)
            .flat_map(|(_, of)| of)
            .copied()
            .collect()
    })
    .unwrap_or_default()
}

/// Joins a payment to its receipts, pointing at the largest of them.
fn settle(sides: &Sides<'_, '_>, found: &mut Found, debit: usize, set: &[usize]) {
    let largest = set.iter().copied().max_by_key(|&r| {
        let held = sides.rows[r].held;
        (held.amount, std::cmp::Reverse(held.id))
    });
    if let Some(largest) = largest {
        found.other.insert(debit, largest);
        for &receipt in set {
            found.other.insert(receipt, debit);
        }
    }
}

/// Whether some card's next statement is still to come on the day of a payment. None is from a
/// card long silent.
fn awaited(own: &[Own], day: i64) -> bool {
    let end = |a: &Own| a.covered.iter().map(|span| span.1).max();
    let newest = own.iter().filter_map(end).max().unwrap_or_default();
    own.iter()
        .filter(|a| a.kind == MoneyAccountKind::Card)
        .filter_map(end)
        .any(|end| (1..=AWAITED).contains(&(day - end)) && newest - end <= STALE_DAYS)
}

/// Payments of one amount are interchangeable: where each of several that share receipts has
/// one of exactly that amount, they take them in order.
fn alike(sides: &Sides<'_, '_>, found: &mut Found, open: &[usize]) {
    let receipts = unpaired(sides, found);
    let amount = |i: usize| sides.rows[i].held.amount;
    let exact = |debit: usize| {
        let mut pool = near(sides, &receipts, debit);
        pool.retain(|&r| amount(r) == amount(debit));
        pool
    };
    let mut by_amount: BTreeMap<i64, Vec<(usize, Vec<usize>)>> = BTreeMap::new();
    for &debit in open {
        by_amount
            .entry(amount(debit))
            .or_default()
            .push((debit, exact(debit)));
    }
    for payments in by_amount.values() {
        // Those that reach a receipt in common, one after another by date.
        let share =
            |a: &(usize, Vec<usize>), b: &(usize, Vec<usize>)| a.1.iter().any(|r| b.1.contains(r));
        for group in payments.chunk_by(share).filter(|g| g.len() > 1) {
            let mut taken: Vec<(usize, usize)> = Vec::new();
            for (debit, pool) in group {
                let free = pool.iter().find(|&&r| taken.iter().all(|t| t.1 != r));
                taken.extend(free.map(|&r| (*debit, r)));
            }
            if taken.len() == group.len() {
                for (debit, receipt) in taken {
                    settle(sides, found, debit, &[receipt]);
                }
            }
        }
    }
}

/// While a card's statement is awaited, what no receipt here settles may be that card's, so it
/// counts nowhere. It takes the receipts that fit within it and no other open payment.
fn wait(sides: &Sides<'_, '_>, own: &[Own], found: &mut Found, bills: &[usize]) {
    let is_awaited = |d: &usize| sides.rows[*d].day.is_some_and(|day| awaited(own, day));
    let unmatched = |found: &Found| -> Vec<usize> {
        let open = bills.iter().copied();
        open.filter(|d| !found.other.contains_key(d)).collect()
    };
    let mut due = unmatched(found);
    due.retain(is_awaited);
    alike(sides, found, &due);
    let receipts = unpaired(sides, found);
    let amount = |i: usize| sides.rows[i].held.amount;
    let open = unmatched(found);
    let mut wanted: HashMap<usize, usize> = HashMap::new();
    let mut could = Vec::new();
    for &debit in &open {
        let mut pool = near(sides, &receipts, debit);
        pool.retain(|&r| amount(r) <= amount(debit) + EXTRA_PAISE);
        for &receipt in &pool {
            *wanted.entry(receipt).or_default() += 1;
        }
        could.push((debit, pool));
    }
    for (debit, mut pool) in could {
        if !is_awaited(&debit) {
            continue;
        }
        pool.retain(|r| wanted[r] == 1);
        let sum = pool.iter().map(|&r| amount(r)).fold(0, i64::saturating_add);
        let left = if sum < amount(debit) {
            settle(sides, found, debit, &pool);
            amount(debit) - sum
        } else {
            amount(debit)
        };
        found.waiting.insert(debit, left);
    }
}

/// Card bills: each payment takes the one best set of receipts that no other payment could
/// take on equal or better terms.
fn settle_bills(sides: &Sides<'_, '_>, found: &mut Found, bills: &[usize]) {
    let receipts = unpaired(sides, found);
    let amount = |i: usize| sides.rows[i].held.amount;
    let open: Vec<usize> = bills
        .iter()
        .copied()
        .filter(|d| !found.other.contains_key(d))
        .collect();
    let mut claims: Vec<(usize, i64, Vec<usize>)> = Vec::new();
    for &debit in &open {
        let pool = near(sides, &receipts, debit);
        if pool.len() > MAX_POOL {
            continue;
        }
        let amounts: Vec<i64> = pool.iter().map(|&i| amount(i)).collect();
        let mut sets = sets(&amounts, amount(debit));
        sets.sort_unstable();
        if let Some((extra, set)) = sets.first()
            && sets.get(1).is_none_or(|second| second.0 > *extra)
        {
            claims.push((debit, *extra, set.iter().map(|&i| pool[i]).collect()));
        }
    }
    let mut wanted: HashMap<usize, Vec<(i64, usize)>> = HashMap::new();
    for (debit, extra, set) in &claims {
        for &receipt in set {
            wanted.entry(receipt).or_default().push((*extra, *debit));
        }
    }
    for (debit, extra, set) in &claims {
        let rivalled = set.iter().any(|r| {
            wanted[r]
                .iter()
                .any(|(theirs, who)| who != debit && theirs <= extra)
        });
        if rivalled || set.iter().any(|r| found.other.contains_key(r)) {
            continue;
        }
        settle(sides, found, *debit, set);
    }
    for debit in open {
        let free: Vec<i64> = near(sides, &receipts, debit)
            .into_iter()
            .filter(|r| !found.other.contains_key(r))
            .map(amount)
            .collect();
        let short = !free.is_empty() && free.iter().sum::<i64>() < amount(debit);
        found.partly += usize::from(short && !found.other.contains_key(&debit));
    }
}

pub(super) fn find(rows: &[Row<'_>], own: &[Own], refused: &HashSet<i64>) -> Found {
    let savings = |row: &Row<'_>| row.kind == MoneyAccountKind::Bank;
    let open = |row: &Row<'_>| !refused.contains(&row.held.id);
    let debits: Vec<usize> = (0..rows.len())
        .filter(|&i| savings(&rows[i]) && rows[i].held.out)
        .collect();
    let credits: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            let row = &rows[i];
            let ours = savings(row) && row.what != What::Reversal;
            !row.held.out && open(row) && (ours || row.receipt())
        })
        .collect();
    let mut by_amount: HashMap<i64, Vec<usize>> = HashMap::new();
    for &i in &credits {
        by_amount.entry(rows[i].held.amount).or_default().push(i);
    }
    let sides = Sides {
        rows,
        debits: debits.iter().copied().filter(|&i| open(&rows[i])).collect(),
        credits,
        by_amount,
    };
    let account = |i: usize| own.iter().find(|a| a.id == rows[i].held.account);
    let mut found = Found::default();

    let by_reference = sides.pairs(1, |d, c| {
        references(&rows[d]).iter().any(|r| mentions(&rows[c], r))
            || references(&rows[c]).iter().any(|r| mentions(&rows[d], r))
    });
    link(&mut found, &by_reference);
    let by_number = sides.pairs(0, |d, c| account(c).is_some_and(|a| names(&rows[d], a)));
    link(&mut found, &by_number);

    let bills: Vec<usize> = debits.iter().copied().filter(|&i| rows[i].bill()).collect();
    let payable: Vec<usize> = bills.iter().copied().filter(|&i| open(&rows[i])).collect();
    settle_bills(&sides, &mut found, &payable);
    link(&mut found, &sides.pairs(1, |_, _| true));
    wait(&sides, own, &mut found, &payable);

    loans(rows, own, &debits, &mut found);
    found.bills = bills
        .into_iter()
        .filter(|i| !found.other.contains_key(i) && !found.waiting.contains_key(i))
        .collect();
    found
}

/// Payments that name an own loan, or that alone fit what a loan account received.
fn loans(rows: &[Row<'_>], own: &[Own], debits: &[usize], found: &mut Found) {
    let mut received: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        if row.kind == MoneyAccountKind::Loan && !row.held.out {
            received.entry(row.held.amount).or_default().push(i);
        }
    }
    let mut pairs = Vec::new();
    for &debit in debits.iter().filter(|d| !found.other.contains_key(d)) {
        let row = &rows[debit];
        if own
            .iter()
            .any(|a| a.kind == MoneyAccountKind::Loan && names(row, a))
        {
            found.loans.insert(debit);
        }
        for &credit in received.get(&row.held.amount).into_iter().flatten() {
            if row
                .day
                .zip(rows[credit].day)
                .is_some_and(|(a, b)| (a - b).abs() <= 1)
            {
                pairs.push((debit, credit));
            }
        }
    }
    let mut alone = Found::default();
    link(&mut alone, &pairs);
    found
        .loans
        .extend(debits.iter().filter(|d| alone.other.contains_key(d)));
}
