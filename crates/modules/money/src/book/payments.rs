//! Payments from a bank account that came after a card's last bill, and are taken off it. Only
//! what is sure: what could be something else is left.

use std::collections::BTreeSet;

use super::Book;
use super::bills::{Bill, Paid};
use crate::derive::{Way, prints_number};
use crate::store::Data;
use crate::text::days;
use crate::types::{MoneyAccountKind, MoneyKind};

/// A payment of a bill's own amount counts as it for this long.
const WITHIN: i64 = 45;

/// One payment out of a bank account.
struct Payment<'a> {
    day: i64,
    amount: i64,
    texts: Vec<&'a str>,
    /// The card it is matched with as a transfer.
    matched: Option<u64>,
    /// Out to nobody in particular, such as a bill app or a bank: not to a person or a shop.
    open: bool,
}

/// Those dated after `since`.
fn payments(book: &Book, since: i64) -> Vec<Payment<'_>> {
    let bank = |id: u64| {
        book.account(id)
            .is_some_and(|a| a.kind == MoneyAccountKind::Bank)
    };
    book.items
        .iter()
        .filter(|i| i.out && bank(i.account) && days(&i.date).is_some_and(|d| d > since))
        .filter_map(|item| {
            let other = item
                .line
                .other
                .and_then(|o| book.item(u64::try_from(o).ok()?))
                .map(|o| o.account);
            // Matched with another account of the user's: it paid no card.
            let card = other.filter(|a| {
                book.account(*a)
                    .is_some_and(|a| a.kind == MoneyAccountKind::Card)
            });
            if other.is_some() && card.is_none() {
                return None;
            }
            let kind = item
                .line
                .payee
                .as_ref()
                .and_then(|k| book.payees.get(k))
                .map(|p| p.kind);
            Some(Payment {
                day: days(&item.date)?,
                amount: item.amount,
                texts: item.printed.iter().map(|p| p.1.as_str()).collect(),
                matched: card,
                open: item.line.way == Way::Out && kind == Some(MoneyKind::Bank),
            })
        })
        .collect()
}

/// Which payments are taken off which of the last bills.
pub(super) fn taken(book: &Book, data: &Data, bills: &[Bill], last: &[usize]) -> Vec<Paid> {
    let digits = |cards: &BTreeSet<u64>| -> Vec<String> {
        cards
            .iter()
            .filter_map(|id| data.accounts.get(id))
            .flat_map(|a| a.digits.iter().cloned())
            .collect()
    };
    let every_card: Vec<String> = digits(
        &data
            .accounts
            .values()
            .filter(|a| a.kind == MoneyAccountKind::Card)
            .map(|a| a.id)
            .collect(),
    );
    let mut paid = Vec::new();
    let mut unsure = Vec::new();
    let Some(since) = last.iter().map(|&at| bills[at].date).min() else {
        return paid;
    };
    for payment in payments(book, since) {
        let printed = |numbers: &[String]| prints_number(payment.texts.iter().copied(), numbers);
        let for_bill = last.iter().copied().find(|&at| {
            let bill = &bills[at];
            payment.day > bill.date
                && match payment.matched {
                    Some(card) => bill.cards.contains(&card),
                    None => printed(&digits(&bill.cards)),
                }
        });
        match for_bill {
            Some(bill) => paid.push(Paid {
                bill,
                day: payment.day,
                amount: payment.amount,
            }),
            None if payment.matched.is_none() && payment.open && !printed(&every_card) => {
                unsure.push(payment);
            }
            None => {}
        }
    }
    // The bill's own amount, where it can be only that bill's and only that payment.
    let fits = |at: usize, p: &Payment| {
        let bill = &bills[at];
        p.amount == bill.closing && p.day > bill.date && p.day - bill.date <= WITHIN
    };
    for &at in last {
        if paid.iter().any(|p| p.bill == at) {
            continue;
        }
        let mine: Vec<&Payment> = unsure.iter().filter(|p| fits(at, p)).collect();
        if let [only] = mine.as_slice()
            && last.iter().filter(|&&other| fits(other, only)).count() == 1
        {
            paid.push(Paid {
                bill: at,
                day: only.day,
                amount: only.amount,
            });
        }
    }
    paid
}
