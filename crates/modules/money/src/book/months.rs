//! Which months are open, what is usual, and how far a month goes.

use std::collections::BTreeMap;

use super::{Account, Book};
use crate::derive::STALE_DAYS;
use crate::text::{date_of, day_and_month, month_days, total};
use crate::types::{MoneyAccountKind, MoneyMonthState};

impl Book {
    pub(super) fn month_states(&self) -> BTreeMap<i32, MoneyMonthState> {
        let Some((from, to)) = self.range() else {
            return BTreeMap::new();
        };
        (from..=to).map(|m| (m, self.state_of(m))).collect()
    }

    /// The accounts a month cannot be open without, if their statements have begun by then.
    fn holding(&self, last: i64) -> Vec<&Account> {
        let newest = self
            .accounts
            .iter()
            .filter_map(|a| a.covered.last())
            .map(|s| s.1)
            .max()
            .unwrap_or_default();
        let banks = self
            .accounts
            .iter()
            .any(|a| a.kind == MoneyAccountKind::Bank);
        let needed = if banks {
            MoneyAccountKind::Bank
        } else {
            MoneyAccountKind::Card
        };
        self.accounts
            .iter()
            .filter(|a| a.kind == needed)
            .filter(|a| a.covered.first().is_some_and(|s| s.0 <= last))
            .filter(|a| {
                a.covered
                    .last()
                    .is_some_and(|s| s.1 >= last || newest - s.1 <= STALE_DAYS)
            })
            .collect()
    }

    fn state_of(&self, month: i32) -> MoneyMonthState {
        let (first, last) = month_days(month);
        self.state_between(first, last, self.months.contains_key(&month))
    }

    /// The state of the days, as of a month. `paid` says whether anything is dated in them.
    pub fn state_between(&self, first: i64, last: i64, paid: bool) -> MoneyMonthState {
        let holding = self.holding(last);
        let full = |a: &&Account| {
            let began = a.covered.first().map_or(first, |s| s.0.max(first));
            a.covered.iter().any(|s| s.0 <= began && s.1 >= last)
        };
        if !holding.is_empty() && holding.iter().all(full) {
            return MoneyMonthState::Open;
        }
        let touched = self
            .accounts
            .iter()
            .flat_map(|a| &a.covered)
            .any(|s| s.0 <= last && s.1 >= first);
        if touched || paid {
            MoneyMonthState::Partly
        } else {
            MoneyMonthState::None
        }
    }

    pub fn state(&self, month: i32) -> MoneyMonthState {
        self.states
            .get(&month)
            .copied()
            .unwrap_or(MoneyMonthState::None)
    }

    /// Open months, oldest first.
    pub fn open_months(&self) -> Vec<i32> {
        self.states
            .iter()
            .filter(|s| *s.1 == MoneyMonthState::Open)
            .map(|s| *s.0)
            .collect()
    }

    /// The months an average is made of: up to six open ones before, from three on.
    pub fn usual_months(&self, month: i32) -> Option<Vec<i32>> {
        if self.state(month) != MoneyMonthState::Open {
            return None;
        }
        let mut before: Vec<i32> = self
            .open_months()
            .into_iter()
            .filter(|m| *m < month)
            .collect();
        before.drain(..before.len().saturating_sub(6));
        (before.len() >= 3).then_some(before)
    }

    pub fn average(months: &[i32], of: impl Fn(i32) -> i64) -> i64 {
        let n = i64::try_from(months.len()).unwrap_or(1).max(1);
        let sum = total(months.iter().map(|m| of(*m)));
        sum.saturating_add(sum.signum() * n / 2) / n
    }

    pub fn usual(&self, month: i32) -> Option<i64> {
        let months = self.usual_months(month)?;
        Some(Self::average(&months, |m| self.spent(m)))
    }

    /// How far a month goes, where not everything is in.
    pub fn cover(&self, month: i32) -> Option<String> {
        let (first, last) = month_days(month);
        let began = |a: &&Account| a.covered.first().is_some_and(|s| s.0 <= last);
        let end = |a: &Account| a.covered.last().map(|s| s.1);
        let said = |what: &str, day: i64| {
            let date = date_of(day);
            format!("{what} up to {}", day_and_month(&date))
        };
        match self.state(month) {
            MoneyMonthState::None => None,
            MoneyMonthState::Open => {
                let behind: Vec<(i64, u64)> = self
                    .accounts
                    .iter()
                    .filter(|a| a.kind == MoneyAccountKind::Card)
                    .filter(began)
                    .filter_map(|a| Some((end(a)?.max(self.balances.billed_to(a.id)), a.id)))
                    .filter(|&(e, _)| e < last && e + STALE_DAYS >= last)
                    .collect();
                let day = behind.iter().map(|b| b.0).min()?;
                let furthest: Vec<u64> =
                    behind.iter().filter(|b| b.0 == day).map(|b| b.1).collect();
                let who = match furthest[..] {
                    [one] => self.account_name(one),
                    [one, two] => {
                        format!("{} and {}", self.account_name(one), self.account_name(two))
                    }
                    _ => format!("{} cards", furthest.len()),
                };
                let more = match behind.len() - furthest.len() {
                    0 => String::new(),
                    1 => ", 1 more card behind".into(),
                    n => format!(", {n} more cards behind"),
                };
                Some(said(&who, day) + &more)
            }
            MoneyMonthState::Partly => {
                // The bank account furthest behind, or how far the cards go where no bank
                // statement is in.
                let ends = |card: bool| {
                    self.accounts
                        .iter()
                        .filter(move |a| (a.kind == MoneyAccountKind::Card) == card)
                        .filter(|a| a.kind != MoneyAccountKind::Loan)
                        .filter_map(move |a| {
                            a.covered
                                .iter()
                                .filter(|s| s.0 <= last && s.1 >= first)
                                .map(|s| s.1.min(last))
                                .max()
                        })
                };
                ends(false)
                    .min()
                    .map(|day| said("Statements", day))
                    .or_else(|| ends(true).max().map(|day| said("Cards", day)))
            }
        }
    }
}
