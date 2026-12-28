//! What was held and owed on a day. Worked out from what counted statements print, section by
//! section, and never stored.

use std::collections::BTreeMap;

use super::Account;
use super::series::{Series, Spans};
use crate::model::{State, covered};
use crate::store::Data;
use crate::text::{days, total};
use crate::types::{MoneyAccountKind, MoneyDayBalance};

/// An account whose statements ended this long before the newest holds no month up, and is
/// not in net.
pub(super) const STALE_DAYS: i64 = 60;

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
    pub bank: Vec<Amount>,
    pub cards: Vec<Amount>,
    pub loans: Vec<Amount>,
    /// Bank accounts and cards long silent.
    pub old: Vec<Amount>,
    /// Accounts that existed, with nothing known this far back.
    pub unknown: Vec<u64>,
}

impl OnDay {
    pub fn held(&self) -> i64 {
        total(self.bank.iter().map(|a| a.balance.amount))
    }

    pub fn owed(&self) -> i64 {
        total(self.cards.iter().map(|a| a.balance.amount))
    }

    pub fn net(&self) -> Option<i64> {
        (!self.bank.is_empty() || !self.cards.is_empty())
            .then(|| self.held().saturating_sub(self.owed()))
    }

    /// The accounts in net by an amount older than the day.
    pub fn behind(&self) -> impl Iterator<Item = u64> + '_ {
        self.bank
            .iter()
            .chain(&self.cards)
            .filter(|a| a.as_of.is_some())
            .flat_map(|a| a.accounts.iter().copied())
    }

    pub fn incomplete(&self) -> bool {
        !self.unknown.is_empty() || self.behind().next().is_some()
    }
}

#[derive(Default)]
pub(crate) struct Balances {
    /// Savings and loan accounts.
    series: BTreeMap<u64, Series>,
    /// The first day of any statement, and the newest.
    pub first: Option<i64>,
    pub newest: Option<i64>,
}

impl Balances {
    pub(super) fn new(data: &Data, accounts: &[Account]) -> Self {
        let mut all = Self {
            first: accounts.iter().filter_map(|a| a.covered.first()).map(|s| s.0).min(),
            newest: accounts.iter().filter_map(|a| a.covered.last()).map(|s| s.1).max(),
            ..Self::default()
        };
        let counted = data
            .statements
            .values()
            .filter(|s| s.state == State::Counted && !s.payments());
        for statement in counted {
            let sections = statement.answer.iter().flat_map(|a| &a.statements);
            for (section, account) in sections.zip(&statement.accounts) {
                let kind = account.and_then(|a| data.accounts.get(&a)).map(|a| a.kind);
                let (Some(account), Some(kind)) = (*account, kind) else {
                    continue;
                };
                if kind != MoneyAccountKind::Card {
                    let series = all.series.entry(account).or_default();
                    series.add(section, kind, statement.forced);
                }
            }
        }
        all
    }

    /// Whether an account with nothing known on `day` had stopped long before it.
    fn silent(&self, account: &Account, day: i64) -> bool {
        let reference = self.newest.map_or(day, |n| n.min(day));
        account
            .covered
            .last()
            .is_some_and(|s| reference.saturating_sub(s.1) > STALE_DAYS)
    }

    pub fn on(&self, day: i64, accounts: &[Account]) -> OnDay {
        let mut all = OnDay::default();
        let reference = self.newest.map_or(day, |n| n.min(day));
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

/// The days a section covers, where it says.
pub(super) fn section_days(section: &crate::reader::Section) -> Option<(i64, i64)> {
    let (from, to) = covered(section);
    Some((days(from?)?, days(to?)?))
}

pub(super) fn merged(spans: impl IntoIterator<Item = (i64, i64)>) -> Spans {
    let mut all = Spans::default();
    for (from, to) in spans {
        all.add(from, to);
    }
    all
}
