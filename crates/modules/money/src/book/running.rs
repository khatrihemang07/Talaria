//! The balance after every transaction: the day's close of its account, less what came later
//! that day, unless a statement printed it. Each account is walked once, and nothing is stored.

use std::collections::{BTreeMap, HashMap};

use super::balances::Balances;
use super::series::{Series, Spans};
use super::{Book, Item};
use crate::store::Data;
use crate::text::days;
use crate::types::{MoneyAccountKind, MoneyDayBalance};

/// The order of the transactions, latest first, which a day's balances follow: the one the
/// list is in. An account's rows must never stand in another order than its balances.
fn latest_first(book: &Book) -> impl Iterator<Item = &Item> {
    book.items.iter()
}

/// What an amount paid out or got does to what is held on a bank account, or to what is owed
/// on a card or loan.
fn signed(kind: MoneyAccountKind, out: bool, amount: i64) -> i64 {
    if (kind == MoneyAccountKind::Bank) == out {
        amount.saturating_neg()
    } else {
        amount
    }
}

/// What is known of one account beside what its statements print of balances.
#[derive(Default)]
pub(super) struct Rows {
    pub covered: Spans,
    /// The days of its transactions, in order.
    pub days: Vec<i64>,
}

impl Rows {
    /// The first and last day anything is known of it.
    pub fn known(&self) -> Option<(i64, i64)> {
        let first = [self.covered.first(), self.days.first().copied()];
        let last = [self.covered.last(), self.days.last().copied()];
        Some((
            first.into_iter().flatten().min()?,
            last.into_iter().flatten().max()?,
        ))
    }

    /// The last day up to `day` that a statement or a transaction tells of it. A day before
    /// its first statement counts as told of, as the account had not stopped then.
    pub fn alive(&self, day: i64) -> i64 {
        if self.covered.first().is_some_and(|first| day < first) {
            return day;
        }
        let row = self.days[..self.days.partition_point(|d| *d <= day)].last();
        let told = [self.covered.known(day), row.copied()];
        told.into_iter().flatten().max().unwrap_or(day)
    }
}

/// A savings or loan account: what its statements print, and what is known where they print
/// nothing.
#[derive(Default)]
pub(super) struct Ledger {
    pub series: Series,
    /// For each day with transactions that no printed close holds, all of them up to its end.
    carried: Vec<(i64, i64)>,
}

impl Ledger {
    /// Adds what one day's transactions moved, each day after the one before.
    fn carry(&mut self, day: i64, moved: i64) {
        let so_far = self.carried.last().map_or(0, |c| c.1);
        match self.carried.last_mut() {
            Some(last) if last.0 == day => last.1 = last.1.saturating_add(moved),
            _ => self.carried.push((day, so_far.saturating_add(moved))),
        }
    }

    /// All carried up to the end of `day`.
    fn up_to(&self, day: i64) -> i64 {
        let at = self.carried.partition_point(|c| c.0 <= day);
        self.carried[..at].last().map_or(0, |c| c.1)
    }

    /// What moved after `from` and by the end of `to`.
    fn between(&self, from: i64, to: i64) -> i64 {
        self.up_to(to).saturating_sub(self.up_to(from))
    }

    /// The close of `day` and whether it is estimated: printed where statements cover the day,
    /// else carried on from the last printed, or back from the first opening, or from 0 where
    /// none prints any. None before anything is known.
    pub fn close(&self, day: i64, rows: &Rows) -> Option<(i64, bool)> {
        let Some((from, opening)) = self.series.opening() else {
            let begun = rows.known().is_some_and(|k| k.0 <= day);
            return begun.then(|| (self.up_to(day), true));
        };
        if let Some((known, close)) = self.series.on(day) {
            if known == day {
                return Some((close.amount, close.worked_out));
            }
            let since = self.between(known, day);
            return Some((close.amount.saturating_add(since), true));
        }
        let first_row = rows.days.first()?;
        let until = self.between(day, from - 1);
        (*first_row <= day).then(|| (opening.saturating_sub(until), true))
    }

    /// Whether nothing was there before the first statement, as far as can be told.
    pub fn opened_empty(&self, rows: &Rows) -> bool {
        self.series.opening().is_some_and(|(from, opening)| {
            opening == 0 && rows.days.first().is_none_or(|d| *d >= from)
        })
    }
}

/// One transaction as the balances take it.
struct Row<'a> {
    item: &'a Item,
    kind: MoneyAccountKind,
    day: i64,
    /// What it adds. Nothing where only the payment app tells of it and a statement covers its
    /// day: what the bank printed decides there.
    moved: i64,
    /// Only the payment app tells of it, on a day no statement covers.
    app: bool,
}

/// Whether no statement has it: every way it was printed is a payment app's.
fn app_only(data: &Data, id: u64) -> bool {
    data.transactions
        .get(&id)
        .is_some_and(|t| t.printings.iter().filter(|p| p.live).all(|p| p.app))
}

/// Every transaction with what it moves, latest first.
fn rows<'a>(
    data: &Data,
    book: &'a Book,
    accounts: &BTreeMap<u64, Rows>,
) -> impl Iterator<Item = Row<'a>> {
    latest_first(book).filter_map(move |item| {
        let kind = book.account(item.account)?.kind;
        let day = days(&item.date)?;
        let app = app_only(data, item.id);
        let covered = accounts
            .get(&item.account)
            .is_some_and(|a| a.covered.known(day) == Some(day));
        let moved = if app && covered {
            0
        } else {
            signed(kind, item.out, item.amount)
        };
        Some(Row {
            item,
            kind,
            day,
            moved,
            app: app && !covered,
        })
    })
}

/// Purchases moved to instalments: the credit that moves one, and each instalment. A bill's
/// totals leave them out.
fn of_a_plan(item: &Item) -> bool {
    item.line.part.is_some() || item.line.moved.is_some()
}

impl Balances {
    /// Takes in every transaction: its day, what it moves where nothing printed holds it, and
    /// what a card's bills leave out.
    pub(super) fn take_rows(&mut self, data: &Data, book: &Book) {
        for account in &book.accounts {
            let rows = self.rows.entry(account.id).or_default();
            for &(from, to) in &account.covered {
                rows.covered.add(from, to);
            }
        }
        for item in &book.items {
            if let (Some(rows), Some(day)) = (self.rows.get_mut(&item.account), days(&item.date)) {
                rows.days.push(day);
            }
        }
        for rows in self.rows.values_mut() {
            rows.days.sort_unstable();
        }
        let mut plans = Vec::new();
        let mut apps = Vec::new();
        let mut all: Vec<Row> = rows(data, book, &self.rows).collect();
        // Oldest first, as a ledger carries.
        all.sort_by_key(|r| r.day);
        for row in all {
            let account = row.item.account;
            if row.kind == MoneyAccountKind::Card {
                let moved = (
                    account,
                    row.day,
                    signed(row.kind, row.item.out, row.item.amount),
                );
                if of_a_plan(row.item) {
                    plans.push(moved);
                }
                if row.app {
                    apps.push((moved, of_a_plan(row.item)));
                }
            } else if row.moved != 0 {
                let ledger = self.ledgers.entry(account).or_default();
                if ledger.series.spans.known(row.day) != Some(row.day) {
                    ledger.carry(row.day, row.moved);
                }
            }
        }
        self.cards.leave_out(&plans);
        for (moved, plan) in apps {
            if !plan || self.cards.counts_plans(moved.0) {
                self.cards.app_row(moved);
            }
        }
    }

    /// The balance after each transaction, and on a card the others it is of too.
    pub(super) fn after_each(
        &self,
        data: &Data,
        book: &Book,
    ) -> HashMap<u64, (MoneyDayBalance, Vec<u64>)> {
        let mut all = HashMap::new();
        // Of one day: what came later on each account or card bill, and what the cards stood at.
        let mut day = i64::MIN;
        let mut later: HashMap<u64, i64> = HashMap::new();
        let mut cards = Vec::new();
        let mut asked = false;
        for row in rows(data, book, &self.rows) {
            if row.day != day {
                day = row.day;
                later.clear();
                asked = false;
            }
            let account = row.item.account;
            let (close, worked_out, line, with) = if row.kind == MoneyAccountKind::Card {
                if !asked {
                    cards = self.cards.on(day);
                    asked = true;
                }
                let Some((of, owed)) = cards.iter().find(|c| c.0.contains(&account)) else {
                    continue;
                };
                let line = of.first().copied().unwrap_or(account);
                let with = of.iter().copied().filter(|&c| c != account).collect();
                (owed.amount, owed.worked_out, line, with)
            } else {
                let Some((close, worked_out)) = self.close(account, day) else {
                    continue;
                };
                (close, worked_out, account, Vec::new())
            };
            let after = later.entry(line).or_default();
            let balance = row.item.balance.clone().unwrap_or(MoneyDayBalance {
                amount: close.saturating_sub(*after),
                owed: row.kind != MoneyAccountKind::Bank,
                worked_out,
            });
            let plan = of_a_plan(row.item) && row.kind == MoneyAccountKind::Card;
            if !plan || self.cards.counts_plans(account) {
                *after = after.saturating_add(row.moved);
            }
            all.insert(row.item.id, (balance, with));
        }
        all
    }
}

#[cfg(test)]
mod tests;
