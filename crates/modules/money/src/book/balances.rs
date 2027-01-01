//! What was held and owed on a day. Worked out from what counted statements print, section by
//! section, and never stored.

use std::collections::{BTreeMap, BTreeSet};

use super::bills::{BillPaid, Bills, OneBill};
use super::series::Series;
use super::{Account, Book, payments};
use crate::derive::STALE_DAYS;
use crate::model::State;
use crate::store::Data;
use crate::text::total;
use crate::types::{MoneyAccountKind, MoneyDayBalance};

/// One amount: of one account, or of a card bill and so of its cards.
pub(crate) struct Amount {
    pub accounts: Vec<u64>,
    pub balance: MoneyDayBalance,
    /// The last day it is known for, where that is before the day asked for.
    pub as_of: Option<i64>,
}

/// Everything on one day.
#[derive(Default)]
pub(crate) struct OnDay {
    /// The day it is all of.
    pub day: i64,
    pub bank: Vec<Amount>,
    pub cards: Vec<Amount>,
    pub loans: Vec<Amount>,
    /// Bank accounts and cards long silent.
    pub old: Vec<Amount>,
    /// Bank accounts that existed, with nothing known this far back.
    pub unknown: Vec<u64>,
    /// The same of cards, which net does not wait for.
    pub unknown_cards: Vec<u64>,
}

impl OnDay {
    pub fn held(&self) -> i64 {
        total(self.bank.iter().map(|a| a.balance.amount))
    }

    pub fn owed(&self) -> i64 {
        total(self.cards.iter().map(|a| a.balance.amount))
    }

    /// What the bank accounts held. Cards are not in it: what one owed on a day is mostly not
    /// known.
    pub fn net(&self) -> Option<i64> {
        (!self.bank.is_empty()).then(|| self.held())
    }

    /// The accounts in net by an amount older than the day.
    pub fn behind(&self) -> impl Iterator<Item = u64> + '_ {
        self.bank
            .iter()
            .filter(|a| a.as_of.is_some())
            .flat_map(|a| a.accounts.iter().copied())
    }

    /// The lines that hold any of `accounts`, each once.
    pub fn of<'a>(&'a self, accounts: &'a [u64]) -> impl Iterator<Item = &'a Amount> {
        [&self.bank, &self.cards, &self.loans, &self.old]
            .into_iter()
            .flatten()
            .filter(|a| a.accounts.iter().any(|id| accounts.contains(id)))
    }

    /// Whether all that is known of `accounts` is long silent, and so listed apart.
    pub fn apart(&self, accounts: &[u64]) -> bool {
        let old = |line: &Amount| self.old.iter().any(|o| std::ptr::eq(o, line));
        let mut lines = self.of(accounts).peekable();
        lines.peek().is_some() && lines.all(old)
    }

    pub fn incomplete(&self) -> bool {
        !self.unknown.is_empty() || self.behind().next().is_some()
    }
}

#[derive(Default)]
pub(crate) struct Balances {
    /// Savings and loan accounts.
    series: BTreeMap<u64, Series>,
    cards: Bills,
    /// The first day of any statement, and the newest.
    pub first: Option<i64>,
    pub newest: Option<i64>,
}

impl Balances {
    pub(super) fn new(data: &Data, book: &Book) -> Self {
        let accounts = &book.accounts;
        let mut all = Self {
            first: accounts
                .iter()
                .filter_map(|a| a.covered.first())
                .map(|s| s.0)
                .min(),
            newest: accounts
                .iter()
                .filter_map(|a| a.covered.last())
                .map(|s| s.1)
                .max(),
            ..Self::default()
        };
        let counted = data
            .statements
            .values()
            .filter(|s| s.state == State::Counted && !s.payments());
        for statement in counted {
            let sections = statement.answer.iter().flat_map(|a| &a.statements);
            let mut cards = Vec::new();
            for (section, account) in sections.zip(&statement.accounts) {
                let kind = account.and_then(|a| data.accounts.get(&a)).map(|a| a.kind);
                let (Some(account), Some(kind)) = (*account, kind) else {
                    continue;
                };
                if kind == MoneyAccountKind::Card {
                    cards.push((account, section));
                } else {
                    let series = all.series.entry(account).or_default();
                    series.add(section, kind, statement.forced, statement.id);
                }
            }
            all.cards.add(statement, &cards);
        }
        all.cards.finish();
        all.cards.payments = payments::receipt_rows(book);
        all.cards.paid = payments::taken(book, data, &all.cards.all, &all.cards.last());
        all
    }

    /// Whether an account with nothing known on `day` had stopped long before it.
    pub fn silent(&self, account: &Account, day: i64) -> bool {
        let reference = self.newest.map_or(day, |n| n.min(day));
        account
            .covered
            .last()
            .is_some_and(|s| reference.saturating_sub(s.1) > STALE_DAYS)
    }

    /// What one account held or owed at the end of `day`, where statements cover that day. None
    /// for a card that shares its bill: its own is not printed.
    pub fn of_day(&self, id: u64, day: i64, accounts: &[Account]) -> Option<MoneyDayBalance> {
        if self.cards.shared(id) {
            return None;
        }
        let on = self.on(day, accounts);
        let ids = [id];
        let amount = on.of(&ids).next().filter(|a| a.as_of.is_none())?;
        Some(amount.balance.clone())
    }

    /// Every bill that lists any of `cards`, oldest first.
    pub fn bills_of(&self, cards: &[u64]) -> Vec<BillPaid> {
        self.cards.of(cards)
    }

    /// The cards on one bill with this one, at any time, and itself.
    pub fn billed_with(&self, account: u64) -> Vec<u64> {
        self.cards.group(account)
    }

    /// The cards that are one with this one now, and itself.
    pub(super) fn one_bill(&self, account: u64) -> OneBill {
        self.cards.one_bill(account)
    }

    /// Whether `day` is before the first statement of accounts that opened with nothing.
    pub fn nothing_yet(&self, accounts: &[u64], day: i64) -> bool {
        accounts.iter().all(|id| match self.series.get(id) {
            Some(series) => series.spans.known(day).is_none() && series.opened_empty(),
            None => self.cards.nothing_yet(*id, day),
        })
    }

    pub fn on(&self, day: i64, accounts: &[Account]) -> OnDay {
        let mut all = OnDay {
            day,
            ..OnDay::default()
        };
        let reference = self.newest.map_or(day, |n| n.min(day));
        let mut held: BTreeSet<u64> = BTreeSet::new();
        for (cards, owed) in self.cards.on(day) {
            held.extend(cards);
            let amount = Amount {
                accounts: cards.iter().copied().collect(),
                balance: MoneyDayBalance {
                    amount: owed.amount,
                    owed: true,
                    worked_out: owed.worked_out,
                },
                as_of: (owed.known < day).then_some(owed.known),
            };
            if reference.saturating_sub(owed.known) > STALE_DAYS {
                all.old.push(amount);
            } else {
                all.cards.push(amount);
            }
        }
        for account in accounts.iter().filter(|a| a.kind == MoneyAccountKind::Card) {
            let id = account.id;
            if held.contains(&id) || self.silent(account, day) {
                continue;
            }
            let unknown = match self.cards.latest_with(id, day) {
                // It was on a bill that another has replaced. Where it really left, what it
                // owes is not known until its own bill comes.
                Some(at) => self.cards.left(at, id) && !self.cards.owed_nothing(at, id, day),
                // No bill of its own yet: within one it shares later, or else unknown.
                None => !self.cards.with_any(id, &held) && !self.cards.opened_empty(id),
            };
            if unknown {
                all.unknown_cards.push(id);
            }
        }
        for account in accounts.iter().filter(|a| a.kind != MoneyAccountKind::Card) {
            let loan = account.kind == MoneyAccountKind::Loan;
            let series = self.series.get(&account.id);
            let Some((known, close)) = series.and_then(|s| s.on(day)) else {
                let empty = series.is_some_and(Series::opened_empty);
                if !loan && !empty && !self.silent(account, day) {
                    all.unknown.push(account.id);
                }
                continue;
            };
            let amount = Amount {
                accounts: vec![account.id],
                balance: MoneyDayBalance {
                    amount: close.amount,
                    owed: loan,
                    worked_out: close.worked_out,
                },
                as_of: (known < day).then_some(known),
            };
            if loan {
                all.loans.push(amount);
            } else if reference.saturating_sub(known) > STALE_DAYS {
                all.old.push(amount);
            } else {
                all.bank.push(amount);
            }
        }
        all
    }
}
