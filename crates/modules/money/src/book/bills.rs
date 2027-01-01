//! Card bills. A bill that lists several cards prints one amount for all of them, so what is
//! owed belongs to the bill: it is counted once, and a newer bill that shares a card replaces it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::series::Spans;
use crate::model::Statement;
use crate::reader::{Direction, Section};
use crate::text::{date_of, days, month_number, total};

/// How far apart a payment and its receipt on the card may be dated.
pub(super) const RECEIPT_WITHIN: i64 = 3;

/// One card row: card, day, and what it adds to what is owed.
pub(super) type Moved = (u64, i64, i64);

/// The bills of one file by printed period and closing, each with its opening.
type InFile = BTreeMap<(Option<i64>, Option<i64>, i64), (Bill, Option<i64>)>;

pub(super) struct Bill {
    pub date: i64,
    /// The first day of the period it prints, or else its date.
    start: i64,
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
    /// The rows after its date while it can stand, by day.
    after: Vec<Moved>,
    /// It was paid off before a newer bill took its place.
    settled: bool,
}

impl Bill {
    /// Whether it lists this receipt itself, which may be dated past its last day.
    pub fn lists(&self, card: u64, day: i64, amount: i64) -> bool {
        self.rows.contains(&(card, day, amount.saturating_neg()))
    }
}

/// A payment from a bank account taken off the last bill of its cards.
pub(super) struct Paid {
    /// The bill's place among all.
    pub bill: usize,
    pub day: i64,
    pub amount: i64,
    /// The day and amount of each receipt on a card that it is matched with, after the bill.
    pub receipts: Vec<(i64, i64)>,
}

#[derive(Default)]
pub(super) struct Bills {
    /// Every bill, oldest first.
    pub all: Vec<Bill>,
    /// The rows of each file's card sections that print no closing.
    unbilled: Vec<Vec<Moved>>,
    covered: BTreeMap<u64, Spans>,
    pub paid: Vec<Paid>,
    /// The card rows that receive a payment, which a refund or another credit is not.
    pub payments: HashSet<Moved>,
}

/// Cards that are one, as they share a bill.
pub(super) struct OneBill {
    pub cards: BTreeSet<u64>,
    /// Those on its newest bill, which it goes by.
    pub named: BTreeSet<u64>,
    /// The day of that bill. None where none was printed.
    pub to: Option<i64>,
}

/// A bill with what was paid of it.
pub(crate) struct BillPaid {
    /// Its last day.
    pub day: i64,
    /// Every card it lists.
    pub cards: Vec<u64>,
    pub amount: i64,
    /// What its cards received after it, up to the next bill.
    pub paid: i64,
    /// The first day by which it was covered and a payment had come, or where none did, the
    /// day it was covered.
    pub paid_on: Option<i64>,
}

/// What a card line shows on a day.
pub(super) struct Owed {
    pub amount: i64,
    pub worked_out: bool,
    /// The last day its statements cover, up to the day asked. A payment taken off says
    /// nothing about what else the card did since.
    pub known: i64,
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
        // A bill is all the card sections of one file that print the same period, whole, in
        // part or not at all, and the same closing. It is dated by the latest day among them.
        let mut groups = InFile::new();
        let mut unbilled = Vec::new();
        for &(card, section) in sections {
            let start = section.period.start.as_deref().and_then(days);
            let end = section.period.end.as_deref().and_then(days);
            let rows: Vec<Moved> = moved(card, section).collect();
            let first = start.or_else(|| rows.iter().map(|r| r.1).min());
            let last = end.or_else(|| rows.iter().map(|r| r.1).max());
            if let (Some(first), Some(last)) = (first, last) {
                self.covered
                    .entry(card)
                    .or_default()
                    .add(first.min(last), last.max(first));
            }
            let Some(closing) = section.summary.closing_paise else {
                unbilled.extend(rows);
                continue;
            };
            let (bill, opening) = groups.entry((start, end, closing)).or_insert_with(|| {
                let bill = Bill {
                    date: i64::MIN,
                    start: i64::MIN,
                    cards: BTreeSet::new(),
                    closing,
                    opening_only: false,
                    forced: statement.forced,
                    statement: statement.id,
                    rows: Vec::new(),
                    covered: Spans::default(),
                    after: Vec::new(),
                    settled: false,
                };
                (bill, None)
            });
            bill.date = bill.date.max(last.unwrap_or(i64::MIN));
            bill.cards.insert(card);
            bill.rows.extend(rows);
            *opening = opening.or(section.summary.opening_paise);
        }
        if !unbilled.is_empty() {
            self.unbilled.push(unbilled);
        }
        // One with no day at all cannot be put anywhere.
        for ((start, _, _), (bill, opening)) in groups {
            let date = bill.date;
            if date == i64::MIN {
                continue;
            }
            let mut bill = bill;
            bill.start = start.unwrap_or(date);
            // Kept for now as the opening of this bill; `finish` keeps only the first ones.
            if let (Some(start), Some(opening)) = (start, opening)
                && start <= date
            {
                self.all.push(Bill {
                    date: start - 1,
                    start: start - 1,
                    cards: bill.cards.clone(),
                    closing: opening,
                    opening_only: true,
                    forced: bill.forced,
                    statement: bill.statement,
                    rows: Vec::new(),
                    covered: Spans::default(),
                    after: Vec::new(),
                    settled: false,
                });
            }
            self.all.push(bill);
        }
    }

    /// Puts the bills in order, once every file is added.
    pub fn finish(&mut self) {
        // Of two of one day the later stands, as with balances: one that adds up first, then
        // the one added later.
        self.all
            .sort_by_key(|b| (b.date, !b.opening_only, !b.forced, b.statement));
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

    /// The day of the next bill, of a later day, that shares a card with the one at `at`.
    fn replaced(&self, at: usize) -> i64 {
        let bill = &self.all[at];
        self.all[at + 1..]
            .iter()
            .find(|b| b.date > bill.date && !b.cards.is_disjoint(&bill.cards))
            .map_or(i64::MAX, |b| b.date)
    }

    /// Every bill that lists any of `cards`, oldest first. One day's bill of the same cards
    /// is one, however many files hold it and whatever they make of it.
    pub fn of(&self, cards: &[u64]) -> Vec<BillPaid> {
        let mut same: BTreeMap<(i64, &BTreeSet<u64>), Vec<usize>> = BTreeMap::new();
        let listed = self
            .all
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.opening_only && cards.iter().any(|c| b.cards.contains(c)));
        for (at, bill) in listed {
            let of = (bill.date, &bill.cards);
            same.entry(of).or_default().push(at);
        }
        same.into_values().map(|at| self.paid_of(&at)).collect()
    }

    /// The day of the next bill that lists `card`, after the one at `at`.
    fn next_of(&self, at: usize, card: u64) -> i64 {
        let day = self.all[at].date;
        self.all[at + 1..]
            .iter()
            .find(|b| !b.opening_only && b.date > day && b.cards.contains(&card))
            .map_or(i64::MAX, |b| b.date)
    }

    /// `twins` are the places of one bill, which is held once for each file it is in, the one
    /// that stands last.
    fn paid_of(&self, twins: &[usize]) -> BillPaid {
        let at = twins[twins.len() - 1];
        let bill = &self.all[at];
        // A card pays this one until its own next bill, whose day may be the day it did.
        let mut receipts: Vec<(i64, i64, bool)> = self
            .since(bill, i64::MAX)
            .iter()
            .filter(|r| r.2 < 0 && r.1 <= self.next_of(at, r.0))
            .map(|r| (r.1, r.2.saturating_neg(), self.payments.contains(r)))
            .collect();
        // A payment from a bank account that no card shows receiving counts as well.
        let mut unshown = receipts.clone();
        for paid in self.paid.iter().filter(|p| twins.contains(&p.bill)) {
            let matched = unshown.iter().position(|&(day, amount, _)| {
                paid.receipts.contains(&(day, amount))
                    || (amount == paid.amount && (day - paid.day).abs() <= RECEIPT_WITHIN)
            });
            match matched {
                Some(n) => {
                    // What the bank paid, the card may print as any credit.
                    let (day, amount, _) = unshown.remove(n);
                    if let Some(row) = receipts
                        .iter_mut()
                        .find(|r| (r.0, r.1, r.2) == (day, amount, false))
                    {
                        row.2 = true;
                    }
                }
                None => receipts.push((paid.day, paid.amount, true)),
            }
        }
        receipts.sort_unstable();
        let mut paid = 0_i64;
        let mut covered = (bill.closing <= 0).then_some(bill.date);
        let mut received = false;
        let mut paid_on = covered;
        for (day, amount, payment) in receipts {
            paid = paid.saturating_add(amount);
            received |= payment;
            if paid >= bill.closing {
                covered.get_or_insert(day);
                if received {
                    paid_on.get_or_insert(day);
                }
            }
        }
        let paid_on = paid_on.or(covered);
        BillPaid {
            day: bill.date,
            cards: bill.cards.iter().copied().collect(),
            amount: bill.closing,
            paid,
            paid_on,
        }
    }

    /// What each day asked about needs of a bill, found once.
    fn work_out(&mut self) {
        for at in 0..self.all.len() {
            let bill = &self.all[at];
            // It stands until a later bill shares a card with it.
            let until = self.replaced(at);
            let after = self.since(bill, until);
            // What the newer bill's day itself brought may be the payment of this one.
            let paid = total(
                self.since(bill, until.saturating_add(1))
                    .iter()
                    .filter(|r| r.2 < 0)
                    .map(|r| r.2),
            );
            let settled = bill.closing.saturating_add(paid) <= 0;
            let covered = self.covered_of(&bill.cards);
            let bill = &mut self.all[at];
            bill.after = after;
            bill.settled = settled;
            bill.covered = covered;
        }
    }

    /// The latest bill up to `day` that lists a card.
    pub fn latest_with(&self, card: u64, day: i64) -> Option<usize> {
        self.all
            .iter()
            .rposition(|b| !b.opening_only && b.date <= day && b.cards.contains(&card))
    }

    /// Whether a card missing since the bill at `at` really left it: it has a later bill of
    /// its own over the same days, or of the same month, as one of the others without it. A
    /// card merely not listed, as one not used in a month, is within their bill.
    pub fn left(&self, at: usize, card: u64) -> bool {
        let group = BTreeSet::from_iter(self.group(card));
        let month = |b: &Bill| month_number(&date_of(b.date));
        let later = || {
            self.all
                .iter()
                .filter(|b| !b.opening_only && b.date > self.all[at].date)
        };
        later().filter(|own| own.cards.contains(&card)).any(|own| {
            later()
                .filter(|other| other.cards.is_disjoint(&own.cards))
                .filter(|other| !other.cards.is_disjoint(&group))
                .any(|other| {
                    let overlap = own.start <= other.date && other.start <= own.date;
                    overlap || month(own) == month(other)
                })
        })
    }

    /// The cards that are one with this one: those it has shared a bill with, as a card not
    /// used in a month is not listed. A card that left stands for itself.
    pub fn one_bill(&self, card: u64) -> OneBill {
        let cards: BTreeSet<u64> = if self.gone(card) {
            BTreeSet::from([card])
        } else {
            let group = self.group(card).into_iter();
            group.filter(|&c| !self.gone(c)).collect()
        };
        let bills = || {
            self.all
                .iter()
                .filter(|b| !b.opening_only && !b.cards.is_disjoint(&cards))
        };
        let to = bills().map(|b| b.date).max();
        let mut named: BTreeSet<u64> = bills()
            .filter(|b| Some(b.date) == to)
            .flat_map(|b| b.cards.intersection(&cards).copied())
            .collect();
        if named.is_empty() {
            named.clone_from(&cards);
        }
        OneBill { cards, named, to }
    }

    /// Whether a card has left the last bill it shared.
    fn gone(&self, card: u64) -> bool {
        self.all
            .iter()
            .rposition(|b| !b.opening_only && b.cards.len() > 1 && b.cards.contains(&card))
            .is_some_and(|at| self.left(at, card))
    }

    /// Whether a card owed nothing when it left a bill, as far as can be told.
    pub fn owed_nothing(&self, at: usize, card: u64, day: i64) -> bool {
        let bill = &self.all[at];
        bill.settled
            && !bill
                .after
                .iter()
                .any(|r| r.0 == card && r.1 <= day && r.2 > 0)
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
    fn since(&self, bill: &Bill, until: i64) -> Vec<Moved> {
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
        let mut rows: Vec<Moved> = all
            .into_iter()
            .flat_map(|(row, n)| std::iter::repeat_n(row, n))
            .collect();
        rows.sort_unstable_by_key(|r| (r.1, r.2, r.0));
        rows
    }

    fn owed(&self, at: usize, day: i64) -> Option<Owed> {
        let bill = &self.all[at];
        let known = bill.covered.known(day)?;
        let since = &bill.after[..bill.after.partition_point(|r| r.1 <= known)];
        let mut amount = total(since.iter().map(|r| r.2)).saturating_add(bill.closing);
        let mut worked_out = bill.forced || bill.opening_only || known > bill.date;
        let paid = || self.paid.iter().filter(|p| p.bill == at && p.day <= day);
        // The rows that are the receipt of a payment already.
        let mut receipts: Vec<usize> = Vec::new();
        let mut find = |amount: i64, on: &dyn Fn(i64) -> bool| {
            let found = since.iter().enumerate().find(|(n, row)| {
                !receipts.contains(n) && row.2 == amount.saturating_neg() && on(row.1)
            });
            receipts.extend(found.map(|f| f.0));
            found.is_some()
        };
        // A payment matched with receipts the card shows already is those rows.
        let shown: Vec<bool> = paid()
            .map(|p| {
                p.receipts
                    .iter()
                    .filter(|&&(date, amount)| find(amount, &|d| d == date))
                    .count()
                    > 0
            })
            .collect();
        for (paid, shown) in paid().zip(shown) {
            // The card may show the receipt of an unmatched one, too.
            if shown || find(paid.amount, &|d| (d - paid.day).abs() <= RECEIPT_WITHIN) {
                continue;
            }
            // Payments take off no more than is owed; a bill in credit stays so.
            let left = amount.saturating_sub(paid.amount).max(amount.min(0));
            worked_out |= left != amount;
            amount = left;
        }
        Some(Owed {
            amount,
            worked_out,
            known,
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
