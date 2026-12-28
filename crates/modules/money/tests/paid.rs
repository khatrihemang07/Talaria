//! What a payment from the bank takes off a card's last bill, and what it must not.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::cards::{MAIN, billed, card, cards, line, on, owed_on, unpaid};
use common::{Line, World, answer, harbour};
use serde_json::json;

const NAMED: &str = "IMPS/DR/631000000001/OWN HARBOUR CARD XX5310";
const BILL_PAY: &str = "BILLPAY DR-HARBOUR CREDIT CARD";

/// A bill of ₹1,000 dated 12 November that holds a receipt of that day, and one bank payment.
fn received_in_the_bill(receipt: i64, payment: Line) -> World {
    let w = World::new();
    let days = ("2026-10-13", "2026-11-12");
    let rows: &[Line] = &[("2026-11-12", "PAYMENT RECEIVED - THANK YOU", receipt, "")];
    w.first(
        "nov.pdf",
        &answer(vec![billed(MAIN, days, (4000, 1000), rows)]),
    );
    w.first("bank.pdf", &harbour("2026-11-01", "2026-12-20", &[payment]));
    w
}

#[test]
fn a_payment_whose_receipt_the_bill_holds_is_not_taken_off_again() {
    for (receipt, payment) in [
        // Debited the day after the card had it.
        (3000, ("2026-11-13", NAMED, -3000, "631000000001")),
        // Too far off to be matched, but equal.
        (3000, ("2026-11-14", NAMED, -3000, "631000000001")),
        // Matched though the amounts differ a little.
        (2980, ("2026-11-13", BILL_PAY, -3000, "7")),
    ] {
        let w = received_in_the_bill(receipt, payment);
        assert_eq!(owed_on(&w, "2026-11-20"), 100_000, "{payment:?}");
    }
}

/// The unpaid bill of ₹4,000, with a download of the card's rows since.
fn downloaded(payment: Line, receipts: &[Line]) -> World {
    let w = unpaid(&[payment]);
    w.add(
        "part.pdf",
        &answer(vec![card(MAIN, "2026-11-01", "2026-11-15", receipts)]),
    );
    w
}

#[test]
fn a_matched_receipt_of_another_amount_is_the_payment() {
    let w = downloaded(
        ("2026-11-10", BILL_PAY, -3000, "7"),
        &[("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 2980, "")],
    );
    assert_eq!(owed_on(&w, "2026-11-15"), 102_000);
}

#[test]
fn a_payment_over_two_receipts_is_taken_once() {
    let w = downloaded(
        ("2026-11-10", BILL_PAY, -3000, "7"),
        &[
            ("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 1000, ""),
            ("2026-11-10", "PAYMENT RECEIVED BBPS", 2000, ""),
        ],
    );
    assert_eq!(owed_on(&w, "2026-11-15"), 100_000);
}

#[test]
fn a_payment_that_came_back_lowers_nothing() {
    let paid = ("2026-11-10", NAMED, -1500, "631000000001");
    for back in [
        ("2026-11-11", "IMPS RETURN", 1500, "631000000001"),
        ("2026-11-12", "UPI/631000000009/REVERSAL", 1500, ""),
        ("2026-11-12", "IMPS BOUNCED OWN HARBOUR CARD", 1500, ""),
        ("2026-11-16", "NEFT RETURNED 631000000001", 1500, ""),
    ] {
        let w = unpaid(&[paid, back]);
        assert_eq!(owed_on(&w, "2026-11-30"), 400_000, "{back:?}");
    }
    // Money that only happens to be as much.
    for other in [
        ("2026-11-11", "UPI/CR/631000000007/ASHA KUMARI", 1500, ""),
        ("2026-11-30", "IMPS RETURN", 1500, ""),
    ] {
        let w = unpaid(&[paid, other]);
        assert_eq!(owed_on(&w, "2026-12-05"), 250_000, "{other:?}");
    }
}

#[test]
fn payments_take_off_no_more_than_is_owed() {
    let w = unpaid(&[
        ("2026-11-10", NAMED, -3000, "631000000001"),
        ("2026-12-10", NAMED, -3000, "631000000002"),
    ]);
    assert_eq!(owed_on(&w, "2026-12-10"), 0);
    // A bill that is itself in credit stays so.
    let w = World::new();
    w.first(
        "oct.pdf",
        &answer(vec![billed(MAIN, common::cards::OCT, (0, -250), &[])]),
    );
    w.first(
        "bank.pdf",
        &harbour(
            "2026-10-01",
            "2026-12-20",
            &[("2026-11-10", NAMED, -100, "1")],
        ),
    );
    assert_eq!(owed_on(&w, "2026-11-30"), -25_000);
}

#[test]
fn a_payment_does_not_make_a_card_up_to_date() {
    let w = unpaid(&[("2026-11-10", NAMED, -1500, "631000000001")]);
    assert_eq!(
        cards(&w, "2026-11-10"),
        [line("Harbour Card", 250_000, Some("2026-10-31"), true)]
    );
    assert_eq!(
        on(&w, "2026-11-10")["behind"],
        json!([]),
        "bank accounts only"
    );
}

#[test]
fn a_receipt_the_bill_lists_past_its_last_day_is_in_it() {
    let w = World::new();
    let days = ("2026-10-13", "2026-11-12");
    let rows: &[Line] = &[("2026-11-13", "PAYMENT RECEIVED - THANK YOU", 3000, "")];
    w.first(
        "nov.pdf",
        &answer(vec![billed(MAIN, days, (4000, 1000), rows)]),
    );
    let paid = ("2026-11-13", NAMED, -3000, "631000000001");
    w.first("bank.pdf", &harbour("2026-11-01", "2026-12-20", &[paid]));
    assert_eq!(owed_on(&w, "2026-11-20"), 100_000);
}
