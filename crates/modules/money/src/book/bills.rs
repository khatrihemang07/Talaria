//! Card bills. A bill that lists several cards prints one amount for all of them, so what is
//! owed belongs to the bill: it is counted once, and a newer bill that shares a card replaces it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::series::Spans;
use crate::model::Statement;
use crate::reader::{Direction, Section};
use crate::text::{days, total};

/// How far apart a payment and its receipt on the card may be dated.
const RECEIPT_WITHIN: i64 = 3;

/// One card row: card, day, and what it adds to what is owed.
type Moved = (u64, i64, i64);

/// The bills of one file by period and closing, each with its opening.
type InFile = BTreeMap<(Option<i64>, i64, i64), (Bill, Option<i64>)>;

pub(super) struct Bill {
    pub date: i64,
    pub cards: BTreeSet<u64>,
    pub closing: i64,
    /// The opening of a first bill, standing for the day before its period: nothing printed it
    /// as a bill.
    opening_only: bool,
    forced: bool,
    statement: u64,
    /// The rows of its sections.
    rows: Vec<Moved>,
    /// The days its cards' statements cover.
    covered: Spans,
    /// The rows after its date while it can stand, by day, each with what it adds.
    after: Vec<(i64, i64)>,
}

/// A payment from a bank account taken off the last bill of its cards.
pub(super) struct Paid {
    /// The bill's place among all.
    pub bill: usize,
    pub day: i64,
    pub amount: i64,
}

#[derive(Default)]
pub(super) struct Bills {
    /// Every bill, oldest first.
    pub all: Vec<Bill>,
    /// The rows of each file's card sections that print no closing.
    unbilled: Vec<Vec<Moved>>,
    covered: BTreeMap<u64, Spans>,
    pub paid: Vec<Paid>,
}

/// What a card line shows on a day.
pub(super) struct Owed {
    pub amount: i64,
    pub worked_out: bool,
    /// The last day its statements cover, up to the day asked.
    pub known: i64,
    /// The latest of `known` and the payments taken off.
    pub as_of: i64,
}

fn moved(card: u64, section: &Section) -> impl Iterator<Item = Moved> + '_ {
    section.transactions.iter().filter_map(move |row| {
        let amount = match row.direction {
            Direction::Debit => row.amount_paise,
            Direction::Credit => row.amount_paise.saturating_neg(),
        };
        Some((card, days(&row.date)?, amount))
    })
}

impl Bills {
    /// Adds the card sections of one file, each with its card.
    pub fn add(&mut self, statement: &Statement, sections: &[(u64, &Section)]) {
        // A bill is all the card sections of one file with the same period and closing.
        let mut groups = InFile::new();
        let mut unbilled = Vec::new();
        for &(card, section) in sections {
            let start = section.period.start.as_deref().and_then(days);
            let end = section.period.end.as_deref().and_then(days);
            let rows: Vec<Moved> = moved(card, section).collect();
            let first = start.or_else(|| rows.iter().map(|r| r.1).min());
            let last = end.or_else(|| rows.iter().map(|r| r.1).max());
            let (Some(first), Some(last)) = (first, last) else {
                continue;
            };
            self.covered
                .entry(card)
                .or_default()
                .add(first.min(last), last.max(first));
            let Some(closing) = section.summary.closing_paise else {
                unbilled.extend(rows);
                continue;
            };
            let (bill, opening) = groups.entry((start, last, closing)).or_insert_with(|| {
                let bill = Bill {
                    date: last,
                    cards: BTreeSet::new(),
                    closing,
                    opening_only: false,
                    forced: statement.forced,
                    statement: statement.id,
                    rows: Vec::new(),
                    covered: Spans::default(),
                    after: Vec::new(),
                };
                (bill, None)
            });
            bill.cards.insert(card);
            bill.rows.extend(rows);
            *opening = opening.or(section.summary.opening_paise);
        }
        if !unbilled.is_empty() {
            self.unbilled.push(unbilled);
        }
        for ((start, date, _), (bill, opening)) in groups {
            // Kept for now as the opening of this bill; `finish` keeps only the first ones.
            if let (Some(start), Some(opening)) = (start, opening)
                && start <= date
            {
                self.all.push(Bill {
                    date: start - 1,
                    cards: bill.cards.clone(),
                    closing: opening,
                    opening_only: true,
                    forced: bill.forced,
                    statement: bill.statement,
                    rows: Vec::new(),
                    covered: Spans::default(),
                    after: Vec::new(),
                });
            }
            self.all.push(bill);
        }
    }

    /// Puts the bills in order, once every file is added.
    pub fn finish(&mut self) {
        self.all
            .sort_by_key(|b| (b.date, !b.opening_only, b.statement));
        // An opening stands only where no bill of those cards is as old.
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        let real: Vec<(i64, BTreeSet<u64>)> = self
            .all
            .iter()
            .filter(|b| !b.opening_only)
            .map(|b| (b.date, b.cards.clone()))
            .collect();
        self.all.retain(|b| {
            if !b.opening_only {
                return true;
            }
            let older = real
                .iter()
                .any(|(date, cards)| *date <= b.date && !cards.is_disjoint(&b.cards));
            let first = !older && b.cards.iter().all(|c| !seen.contains(c));
            if first {
                seen.extend(&b.cards);
            }
            first
        });
        self.work_out();
    }

    /// What each day asked about needs of a bill, found once.
    fn work_out(&mut self) {
        for at in 0..self.all.len() {
            let bill = &self.all[at];
            // It stands until a later bill shares a card with it.
            let until = self.all[at + 1..]
                .iter()
                .find(|b| !b.cards.is_disjoint(&bill.cards))
                .map_or(i64::MAX, |b| b.date);
            let after = self.since(bill, until);
            let covered = self.covered_of(&bill.cards);
            let bill = &mut self.all[at];
            bill.after = after;
            bill.covered = covered;
        }
    }

    /// The bills that stand on `day`, by their place.
    fn standing(&self, day: i64) -> Vec<usize> {
        let mut standing: Vec<usize> = Vec::new();
        for (at, bill) in self.all.iter().enumerate() {
            if bill.date > day {
                continue;
            }
            standing.retain(|&old| self.all[old].cards.is_disjoint(&bill.cards));
            standing.push(at);
        }
        standing
    }

    /// The last bill of its cards: no newer one shares any.
    pub fn last(&self) -> Vec<usize> {
        self.standing(i64::MAX)
            .into_iter()
            .filter(|&at| !self.all[at].opening_only)
            .collect()
    }

    fn covered_of(&self, cards: &BTreeSet<u64>) -> Spans {
        let mut all = Spans::default();
        for spans in cards.iter().filter_map(|c| self.covered.get(c)) {
            all.extend(spans);
        }
        all
    }

    /// The rows after a bill and before `until`, by day. A row on two files counts once.
    fn since(&self, bill: &Bill, until: i64) -> Vec<(i64, i64)> {
        let newer = self
            .all
            .iter()
            .filter(|b| !b.opening_only && b.date > bill.date)
            .map(|b| &b.rows);
        let mut all: HashMap<Moved, usize> = HashMap::new();
        for rows in newer.chain(&self.unbilled) {
            let mut here: HashMap<Moved, usize> = HashMap::new();
            for row in rows
                .iter()
                .filter(|r| bill.cards.contains(&r.0) && r.1 > bill.date && r.1 < until)
            {
                *here.entry(*row).or_default() += 1;
            }
            for (row, n) in here {
                let held = all.entry(row).or_default();
                *held = (*held).max(n);
            }
        }
        let mut rows: Vec<(i64, i64)> = all
            .into_iter()
            .flat_map(|((_, day, moved), n)| std::iter::repeat_n((day, moved), n))
            .collect();
        rows.sort_unstable();
        rows
    }

    fn owed(&self, at: usize, day: i64) -> Option<Owed> {
        let bill = &self.all[at];
        let known = bill.covered.known(day)?;
        let since = &bill.after[..bill.after.partition_point(|r| r.0 <= known)];
        let mut amount = total(since.iter().map(|r| r.1)).saturating_add(bill.closing);
        let mut as_of = known;
        let mut worked_out = bill.forced || bill.opening_only || known > bill.date;
        // The rows that are the receipt of a payment already taken off.
        let mut receipts: Vec<usize> = Vec::new();
        for paid in self.paid.iter().filter(|p| p.bill == at && p.day <= day) {
            // The card may show the receipt itself already.
            let receipt = since.iter().enumerate().find(|(n, (on, moved))| {
                !receipts.contains(n)
                    && *moved == paid.amount.saturating_neg()
                    && (on - paid.day).abs() <= RECEIPT_WITHIN
            });
            if let Some((n, _)) = receipt {
                receipts.push(n);
                continue;
            }
            amount = amount.saturating_sub(paid.amount);
            as_of = as_of.max(paid.day);
            worked_out = true;
        }
        Some(Owed {
            amount,
            worked_out,
            known,
            as_of,
        })
    }

    /// What is owed on `day`, each bill that stands with its cards.
    pub fn on(&self, day: i64) -> Vec<(&BTreeSet<u64>, Owed)> {
        self.standing(day)
            .into_iter()
            .filter_map(|at| Some((&self.all[at].cards, self.owed(at, day)?)))
            .collect()
    }

    /// Whether a card was ever on one bill with another of `held`.
    pub fn with_any(&self, card: u64, held: &BTreeSet<u64>) -> bool {
        self.all
            .iter()
            .any(|b| b.cards.contains(&card) && !b.cards.is_disjoint(held))
    }

    /// Whether it ever shared its bill.
    pub fn shared(&self, card: u64) -> bool {
        self.all
            .iter()
            .any(|b| b.cards.len() > 1 && b.cards.contains(&card))
    }

    /// Every card that was ever on one bill with this one, or with one of those.
    pub fn group(&self, card: u64) -> Vec<u64> {
        let mut all = BTreeSet::from([card]);
        loop {
            let before = all.len();
            for bill in &self.all {
                if !bill.cards.is_disjoint(&all) {
                    all.extend(&bill.cards);
                }
            }
            if all.len() == before {
                return all.into_iter().collect();
            }
        }
    }

    /// Whether `day` is before the first statement of a card that opened with nothing.
    pub fn nothing_yet(&self, card: u64, day: i64) -> bool {
        let before = |spans: &Spans| spans.known(day).is_none();
        self.opened_empty(card) && self.covered.get(&card).is_some_and(before)
    }

    /// Whether nothing was owed before its first statement.
    pub fn opened_empty(&self, card: u64) -> bool {
        self.all
            .iter()
            .find(|b| b.cards.contains(&card))
            .is_some_and(|b| b.opening_only && b.closing == 0)
    }
}
