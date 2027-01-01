//! Payments from a bank account that came after a card's last bill, and are taken off it. Only
//! what is sure: what could be something else is left.

use std::collections::{BTreeSet, HashSet};

use super::bills::{Bill, Moved, Paid, RECEIPT_WITHIN};
use super::{Book, Item};
use crate::derive::{Way, prints_number, says_returned};
use crate::store::Data;
use crate::text::{days, total};
use crate::types::{MoneyAccountKind, MoneyKind};

/// A payment of a bill's own amount counts as it for this long.
const WITHIN: i64 = 45;

/// A payment that comes back does so within this.
const BACK_WITHIN: i64 = 7;
/// A shorter reference is too common to be evidence.
const SURE: usize = 8;

/// A bill payment arriving on a card.
struct Receipt {
    card: u64,
    day: i64,
    amount: i64,
    /// The payment it is matched with.
    payer: Option<u64>,
}

fn receipts(book: &Book) -> Vec<Receipt> {
    book.items
        .iter()
        .filter(|i| !i.out && matches!(i.line.way, Way::Transfer | Way::Aside))
        .filter(|i| {
            book.account(i.account)
                .is_some_and(|a| a.kind == MoneyAccountKind::Card)
        })
        .filter_map(|i| {
            Some(Receipt {
                card: i.account,
                day: days(&i.date)?,
                amount: i.amount,
                payer: i.line.other.and_then(|o| u64::try_from(o).ok()),
            })
        })
        .collect()
}

/// Whether the money in names the reference the payment carries.
fn carries(back: &Item, payment: &Item) -> bool {
    let Some(reference) = payment.reference.as_deref().filter(|r| r.len() >= SURE) else {
        return false;
    };
    back.reference.as_deref() == Some(reference)
        || back.printed.iter().any(|p| {
            p.1.split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(reference))
        })
}

/// The payments that were reversed or bounced: the same amount came back into the same account
/// soon after, carrying its reference or saying so. Each return undoes one payment.
fn returned(book: &Book, since: i64) -> HashSet<u64> {
    let bank: Vec<(i64, &Item)> = book
        .items
        .iter()
        .filter(|i| {
            book.account(i.account)
                .is_some_and(|a| a.kind == MoneyAccountKind::Bank)
        })
        .filter_map(|i| Some((days(&i.date)?, i)))
        .collect();
    let mut undone = HashSet::new();
    for &(day, back) in bank.iter().filter(|(day, i)| !i.out && *day > since) {
        let paid = || {
            bank.iter().filter(|(on, i)| {
                i.out
                    && i.account == back.account
                    && i.amount == back.amount
                    && (0..=BACK_WITHIN).contains(&(day - on))
                    && !undone.contains(&i.id)
            })
        };
        let said = || back.reversal || back.printed.iter().any(|p| says_returned(&p.1));
        let found = paid().find(|(_, i)| carries(back, i)).or_else(|| {
            // Newest first, as held: the latest one before it.
            said().then(|| paid().next()).flatten()
        });
        let id = found.map(|(_, i)| i.id);
        undone.extend(id);
    }
    undone
}

/// One payment out of a bank account.
struct Payment<'a> {
    id: u64,
    day: i64,
    amount: i64,
    texts: Vec<&'a str>,
    /// The card it is matched with as a transfer.
    matched: Option<u64>,
    /// A card's statement is awaited, so what each card received is all that is known of it.
    waiting: bool,
    /// Out to nobody in particular, such as a bill app or a bank: not to a person or a shop.
    open: bool,
}

/// Those dated after `since`.
fn payments(book: &Book, since: i64) -> Vec<Payment<'_>> {
    let undone = returned(book, since);
    let bank = |id: u64| {
        book.account(id)
            .is_some_and(|a| a.kind == MoneyAccountKind::Bank)
    };
    book.items
        .iter()
        .filter(|i| i.out && bank(i.account) && !undone.contains(&i.id))
        .filter(|i| days(&i.date).is_some_and(|d| d > since))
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
            let waiting = item.line.waiting.is_some();
            let kind = item
                .line
                .payee
                .as_ref()
                .and_then(|k| book.payees.get(k))
                .map(|p| p.kind);
            Some(Payment {
                id: item.id,
                day: days(&item.date)?,
                amount: item.amount,
                texts: item.printed.iter().map(|p| p.1.as_str()).collect(),
                matched: card,
                waiting,
                open: (item.line.way == Way::Out && kind == Some(MoneyKind::Bank))
                    || (waiting && card.is_none()),
            })
        })
        .collect()
}

/// What the cards of one bill received of a waiting payment, after that bill.
fn received(receipts: &[Receipt], bill: &Bill, at: usize, payment: &Payment) -> Option<Paid> {
    let mine: Vec<(i64, i64)> = receipts
        .iter()
        .filter(|r| r.payer == Some(payment.id) && bill.cards.contains(&r.card))
        .filter(|r| r.day > bill.date && !bill.lists(r.card, r.day, r.amount))
        .map(|r| (r.day, r.amount))
        .collect();
    (payment.day > bill.date && !mine.is_empty()).then(|| Paid {
        bill: at,
        day: payment.day,
        amount: total(mine.iter().map(|r| r.1)),
        receipts: mine,
    })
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
    let receipts = receipts(book);
    let taken = |bill: usize, p: &Payment| Paid {
        bill,
        day: p.day,
        amount: p.amount,
        receipts: receipts
            .iter()
            .filter(|r| r.payer == Some(p.id) && r.day > bills[bill].date)
            .map(|r| (r.day, r.amount))
            .collect(),
    };
    // Whether the bill has the receipt of this payment in it already.
    let held = |at: usize, p: &Payment| {
        let bill = &bills[at];
        receipts
            .iter()
            .filter(|r| bill.cards.contains(&r.card))
            .filter(|r| r.day <= bill.date || bill.lists(r.card, r.day, r.amount))
            .any(|r| {
                r.payer == Some(p.id)
                    || (r.payer.is_none()
                        && r.amount == p.amount
                        && (p.day - r.day).abs() <= RECEIPT_WITHIN)
            })
    };
    for payment in payments(book, since) {
        let printed = |numbers: &[String]| prints_number(payment.texts.iter().copied(), numbers);
        if payment.waiting && payment.matched.is_some() {
            paid.extend(
                last.iter()
                    .filter_map(|&at| received(&receipts, &bills[at], at, &payment)),
            );
            continue;
        }
        let for_bill = last.iter().copied().find(|&at| {
            let bill = &bills[at];
            payment.day > bill.date
                && match payment.matched {
                    Some(card) => bill.cards.contains(&card),
                    None => printed(&digits(&bill.cards)),
                }
        });
        match for_bill {
            Some(bill) if !held(bill, &payment) => paid.push(taken(bill, &payment)),
            None if payment.matched.is_none() && payment.open && !printed(&every_card) => {
                unsure.push(payment);
            }
            _ => {}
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
            && !held(at, only)
        {
            paid.push(taken(at, only));
        }
    }
    paid
}

/// The card rows that receive a payment: what is paired with it, or printed as one.
pub(super) fn receipt_rows(book: &Book) -> HashSet<Moved> {
    book.items
        .iter()
        .filter(|i| !i.out && i.line.moved.is_none())
        .filter(|i| matches!(i.line.way, Way::Transfer | Way::Aside))
        .filter(|i| {
            book.account(i.account)
                .is_some_and(|a| a.kind == MoneyAccountKind::Card)
        })
        .filter_map(|i| Some((i.account, days(&i.date)?, i.amount.saturating_neg())))
        .collect()
}
