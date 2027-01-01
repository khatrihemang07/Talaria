//! The day's close of one savings or loan account, from the sections its statements print.

use std::collections::BTreeMap;

use crate::reader::{Direction, Section};
use crate::text::{days, total};
use crate::types::MoneyAccountKind;

/// Days, first and last, in order and apart.
#[derive(Default)]
pub(super) struct Spans(Vec<(i64, i64)>);

impl Spans {
    pub fn add(&mut self, from: i64, to: i64) {
        self.0.push((from, to));
        self.0.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::with_capacity(self.0.len());
        for (from, to) in self.0.drain(..) {
            match merged.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ => merged.push((from, to)),
            }
        }
        self.0 = merged;
    }

    pub fn extend(&mut self, other: &Self) {
        for &(from, to) in &other.0 {
            self.add(from, to);
        }
    }

    pub fn first(&self) -> Option<i64> {
        self.0.first().map(|s| s.0)
    }

    pub fn last(&self) -> Option<i64> {
        self.0.last().map(|s| s.1)
    }

    /// The last day up to `day` that is covered. None before the first.
    pub fn known(&self, day: i64) -> Option<i64> {
        let span = self.0.iter().rev().find(|s| s.0 <= day)?;
        Some(span.1.min(day))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Close {
    pub amount: i64,
    pub worked_out: bool,
    rank: Rank,
}

/// Which of two statements to believe about a day: one that adds up, then the longer, then the
/// one with more of the day's rows, so that a file made during a day gives way, and at last the
/// one added later.
type Rank = (bool, i64, u32, u64);

#[derive(Default)]
pub(super) struct Series {
    closes: BTreeMap<i64, Close>,
    pub spans: Spans,
    /// The first day covered, and what it opened with.
    first: Option<(i64, i64)>,
}

/// One day's rows: what they moved, and the balance printed after each with its own move.
#[derive(Default)]
struct Day {
    net: i64,
    printed: Vec<(i64, i64)>,
    unprinted: bool,
    rows: u32,
}

impl Day {
    /// The printed balance that no other row of the day starts from, whatever the order.
    fn close(&self) -> Option<i64> {
        let mut after: Vec<i64> = self.printed.iter().map(|p| p.0).collect();
        for &(balance, moved) in &self.printed {
            let before = balance.saturating_sub(moved);
            if let Some(at) = after.iter().position(|a| *a == before) {
                after.swap_remove(at);
            }
        }
        match after.as_slice() {
            [only] => Some(*only),
            _ => self.printed.last().map(|p| p.0),
        }
    }
}

impl Series {
    /// Adds what one statement prints of the account. One with no balance at all adds nothing.
    pub fn add(&mut self, section: &Section, kind: MoneyAccountKind, forced: bool, file: u64) {
        // A loan's balance is what is owed, printed with either sign.
        let loan = kind == MoneyAccountKind::Loan;
        let shown = |b: i64| if loan { b.saturating_abs() } else { b };
        let mut by_day: BTreeMap<i64, Day> = BTreeMap::new();
        for row in &section.transactions {
            let Some(date) = days(&row.date) else {
                continue;
            };
            let credit = row.direction == Direction::Credit;
            let moved = if credit == loan {
                row.amount_paise.saturating_neg()
            } else {
                row.amount_paise
            };
            let day = by_day.entry(date).or_default();
            day.net = day.net.saturating_add(moved);
            day.rows += 1;
            match row.balance_paise {
                Some(balance) => day.printed.push((shown(balance), moved)),
                None => day.unprinted = true,
            }
        }
        let start = section.period.start.as_deref().and_then(days);
        let end = section.period.end.as_deref().and_then(days);
        let first_row = by_day.keys().next().copied();
        let last_row = by_day.keys().next_back().copied();
        let (Some(from), Some(to)) = (
            [start, first_row].into_iter().flatten().min(),
            [end, last_row].into_iter().flatten().max(),
        ) else {
            return;
        };
        let closing = section.summary.closing_paise.map(shown);
        let printed_opening = section.summary.opening_paise.map(shown);
        // With no opening printed, it is worked back from the first balance that is.
        let opening = printed_opening.or_else(|| {
            let mut moved = 0_i64;
            for day in by_day.values() {
                moved = moved.saturating_add(day.net);
                if let Some(close) = day.close() {
                    return Some(close.saturating_sub(moved));
                }
            }
            closing.map(|c| c.saturating_sub(total(by_day.values().map(|d| d.net))))
        });
        let Some(opening) = opening else {
            return;
        };
        let rank = |date: i64| {
            let rows = by_day.get(&date).map_or(0, |d| d.rows);
            (!forced, to, rows, file)
        };
        let mut running = opening;
        let from_opening = forced || printed_opening.is_none();
        if first_row != Some(from) {
            self.put(from, running, from_opening, rank(from));
        }
        // Whether a printed amount stands behind, and the days since that none has borne out.
        let mut anchored = printed_opening.is_some();
        let mut open = Vec::new();
        for (date, day) in &by_day {
            running = running.saturating_add(day.net);
            let met = day.printed.iter().any(|p| p.0 == running);
            let close = day.close().filter(|_| !met && !day.unprinted);
            if let Some(close) = close {
                running = close;
                open.clear();
            }
            let worked_out = if met || close.is_some() {
                if anchored {
                    self.bear_out(&mut open, forced, rank);
                }
                open.clear();
                anchored = true;
                forced
            } else {
                open.push((*date, running));
                true
            };
            self.put(*date, running, worked_out, rank(*date));
        }
        if let Some(closing) = closing {
            if anchored && closing == running {
                self.bear_out(&mut open, forced, rank);
            }
            self.put(to, closing, forced, rank(to));
        }
        self.spans.add(from, to);
        if self.first.is_none_or(|f| from < f.0) {
            self.first = Some((from, opening));
        }
    }

    /// Days that the transactions lead to from one printed amount to the next are as good as
    /// printed.
    fn bear_out(&mut self, days: &mut Vec<(i64, i64)>, forced: bool, rank: impl Fn(i64) -> Rank) {
        for (date, amount) in days.drain(..) {
            self.put(date, amount, forced, rank(date));
        }
    }

    fn put(&mut self, date: i64, amount: i64, worked_out: bool, rank: Rank) {
        if self.closes.get(&date).is_none_or(|c| c.rank <= rank) {
            let close = Close {
                amount,
                worked_out,
                rank,
            };
            self.closes.insert(date, close);
        }
    }

    /// The close on the last day known up to `day`, and that day.
    pub fn on(&self, day: i64) -> Option<(i64, Close)> {
        let known = self.spans.known(day)?;
        let close = self.closes.range(..=known).next_back()?;
        Some((known, *close.1))
    }

    /// The first day covered, and what it opened with.
    pub fn opening(&self) -> Option<(i64, i64)> {
        self.first
    }
}
