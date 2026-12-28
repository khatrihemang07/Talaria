//! What was owed on cards: by bill, not by card.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, harbour, printed, section};
use serde_json::{Value, json};

fn card(mask: &str, from: &str, to: &str, lines: &[Line]) -> Value {
    section("Harbour Card", "credit_card", mask, from, to, lines)
}

/// A card's section with the bill's opening and closing, in rupees.
fn billed(mask: &str, (from, to): (&str, &str), owed: (i64, i64), lines: &[Line]) -> Value {
    printed(
        card(mask, from, to, lines),
        Some(owed.0),
        Some(owed.1),
        &[],
    )
}

const MAIN: &str = "XXXX5310";
const SECOND: &str = "XXXX6628";
const OCT: (&str, &str) = ("2026-10-01", "2026-10-31");
const NOV: (&str, &str) = ("2026-11-01", "2026-11-30");

fn on(w: &World, day: &str) -> Value {
    w.query("balances", json!({ "day": day }))
}

/// Each card line as its names, what is owed, the date it is of and whether it was worked out.
fn cards(w: &World, day: &str) -> Vec<(String, i64, Value, bool)> {
    on(w, day)["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let names: Vec<&str> = line["accounts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["name"].as_str().unwrap())
                .collect();
            assert_eq!(line["balance"]["owed"], true);
            (
                names.join(" + "),
                line["balance"]["amount"].as_i64().unwrap(),
                line["asOf"].clone(),
                line["balance"]["workedOut"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn line(name: &str, amount: i64, as_of: Option<&str>, worked_out: bool) -> (String, i64, Value, bool) {
    (name.into(), amount, json!(as_of), worked_out)
}

/// October and November of two cards on one bill.
fn shared() -> World {
    let w = World::new();
    w.first(
        "oct.pdf",
        &answer(vec![
            billed(
                MAIN,
                OCT,
                (0, 3000),
                &[("2026-10-05", "ZORBA TRADERS", -2000, "1")],
            ),
            billed(
                SECOND,
                OCT,
                (0, 3000),
                &[("2026-10-09", "QUILL PAPER", -1000, "2")],
            ),
        ]),
    );
    w.add(
        "nov.pdf",
        &answer(vec![
            billed(
                MAIN,
                NOV,
                (3000, 700),
                &[
                    ("2026-11-04", "ZORBA TRADERS", -500, "3"),
                    ("2026-11-12", "PAYMENT RECEIVED - THANK YOU", 3000, "4"),
                ],
            ),
            billed(
                SECOND,
                NOV,
                (3000, 700),
                &[("2026-11-08", "QUILL PAPER", -200, "5")],
            ),
        ]),
    );
    w
}

#[test]
fn a_shared_bill_is_owed_once() {
    let w = shared();
    let both = "Harbour Card 5310 + Harbour Card 6628";
    assert_eq!(cards(&w, "2026-10-31"), [line(both, 300_000, None, false)]);
    assert_eq!(cards(&w, "2026-11-30"), [line(both, 70_000, None, false)]);
    let b = on(&w, "2026-11-30");
    assert_eq!(b["owed"], 70_000);
    assert_eq!(b["held"], 0);
    assert_eq!(b["net"], -70_000);
    assert_eq!(b["cards"][0]["endings"], json!(["5310", "6628"]));
    // Between bills: the last one and the rows since, of every card on it.
    assert_eq!(cards(&w, "2026-11-05"), [line(both, 350_000, None, true)]);
    assert_eq!(cards(&w, "2026-11-10"), [line(both, 370_000, None, true)]);
    assert_eq!(cards(&w, "2026-11-12"), [line(both, 70_000, None, true)]);
    // Before the first bill's date: what it opened with and the rows.
    assert_eq!(cards(&w, "2026-10-07"), [line(both, 200_000, None, true)]);
    let before = on(&w, "2026-09-30");
    assert_eq!(before["cards"], json!([]));
    assert_eq!(before["unknown"], json!([]), "they opened empty");
    // After the last statement: the last known, with its date.
    assert_eq!(
        cards(&w, "2026-12-15"),
        [line(both, 70_000, Some("2026-11-30"), false)]
    );
    assert_eq!(
        on(&w, "2026-12-15")["behind"],
        json!(["Harbour Card 5310", "Harbour Card 6628"])
    );
}

#[test]
fn a_newer_bill_that_shares_a_card_replaces_the_older() {
    let w = shared();
    // December lists the first card alone; the second has a bill of its own.
    let dec = ("2026-12-01", "2026-12-20");
    w.add(
        "dec.pdf",
        &answer(vec![billed(MAIN, dec, (700, 450), &[])]),
    );
    w.add(
        "own.pdf",
        &answer(vec![billed(SECOND, dec, (0, 80), &[])]),
    );
    assert_eq!(
        cards(&w, "2026-12-20"),
        [
            line("Harbour Card 5310", 45_000, None, false),
            line("Harbour Card 6628", 8000, None, false),
        ]
    );
    let b = on(&w, "2026-12-20");
    assert_eq!(b["unknown"], json!([]));
}

#[test]
fn a_card_overpaid_is_below_zero() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &answer(vec![billed(MAIN, NOV, (0, -250), &[])]),
    );
    assert_eq!(
        cards(&w, "2026-11-30"),
        [line("Harbour Card", -25_000, None, false)]
    );
    assert_eq!(on(&w, "2026-11-30")["net"], 25_000);
}

#[test]
fn before_a_first_bill_that_opened_owing_the_card_is_unknown() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &answer(vec![billed(MAIN, NOV, (900, 900), &[])]),
    );
    let b = on(&w, "2026-10-31");
    assert_eq!(b["unknown"], json!(["Harbour Card"]));
    assert_eq!(b["net"], Value::Null);
}

#[test]
fn rows_printed_on_two_statements_count_once_between_bills() {
    let w = shared();
    // A download of the first half of November, with no bill of its own.
    w.add(
        "part.pdf",
        &answer(vec![card(
            MAIN,
            "2026-11-01",
            "2026-11-15",
            &[("2026-11-04", "ZORBA TRADERS", -500, "3")],
        )]),
    );
    assert_eq!(cards(&w, "2026-11-05")[0].1, 350_000);
}

/// A bank account, and a card bill of ₹4,000 dated 31 October.
fn unpaid(payments: &[Line]) -> World {
    let w = World::new();
    w.first(
        "oct.pdf",
        &answer(vec![billed(MAIN, OCT, (0, 4000), &[])]),
    );
    w.first(
        "bank.pdf",
        &answer(vec![printed(
            section(
                "Harbour Bank",
                "savings",
                "XXXXXXXX7788",
                "2026-10-01",
                "2026-12-20",
                &[],
            ),
            Some(50_000),
            Some(50_000),
            &[],
        )]),
    );
    w.add(
        "pay.pdf",
        &harbour("2026-10-01", "2026-12-20", payments),
    );
    w
}

fn owed_on(w: &World, day: &str) -> i64 {
    let lines = cards(w, day);
    assert_eq!(lines.len(), 1, "{lines:?}");
    lines[0].1
}

#[test]
fn a_payment_naming_the_card_is_taken_off_after_the_last_bill() {
    let w = unpaid(&[(
        "2026-11-10",
        "IMPS/DR/631000000001/OWN HARBOUR CARD XX5310",
        -1500,
        "631000000001",
    )]);
    assert_eq!(owed_on(&w, "2026-11-09"), 400_000);
    assert_eq!(owed_on(&w, "2026-11-10"), 250_000);
    let now = cards(&w, "2026-11-30");
    assert_eq!(
        now,
        [line("Harbour Card", 250_000, Some("2026-11-10"), true)]
    );
}

#[test]
fn a_payment_of_the_bills_own_amount_is_taken_off_within_45_days() {
    let pay = |date: &'static str| {
        unpaid(&[(date, "BILLPAY DR-HARBOUR CREDIT CARD", -4000, "7")])
    };
    assert_eq!(owed_on(&pay("2026-12-15"), "2026-12-20"), 0);
    assert_eq!(owed_on(&pay("2026-12-16"), "2026-12-20"), 400_000);
}

#[test]
fn a_payment_that_may_be_something_else_is_left() {
    // The same amount to a person, and a part of it to no card in particular.
    let w = unpaid(&[
        (
            "2026-11-10",
            "UPI/DR/631000000002/ASHA KUMARI/NWBK/asha.kumari@nw/rent",
            -4000,
            "631000000002",
        ),
        ("2026-11-11", "IMPS/DR/631000000003/SOMEONE", -1000, "3"),
    ]);
    assert_eq!(owed_on(&w, "2026-11-30"), 400_000);
}

#[test]
fn a_matched_payment_is_counted_once() {
    // The card's own download shows the receipt the bank's payment is matched with.
    let w = unpaid(&[(
        "2026-11-10",
        "IMPS/DR/631000000001/OWN HARBOUR CARD XX5310",
        -1500,
        "631000000001",
    )]);
    w.add(
        "part.pdf",
        &answer(vec![card(
            MAIN,
            "2026-11-01",
            "2026-11-15",
            &[(
                "2026-11-10",
                "PAYMENT RECEIVED 631000000001",
                1500,
                "631000000001",
            )],
        )]),
    );
    assert_eq!(owed_on(&w, "2026-11-30"), 250_000);
}

#[test]
fn a_card_long_silent_is_listed_apart_and_left_out_of_net() {
    let w = World::new();
    let july = ("2026-07-01", "2026-07-31");
    w.first("jul.pdf", &answer(vec![billed(MAIN, july, (0, 640), &[])]));
    let since = harbour("2026-07-01", "2026-11-30", &[]);
    let savings = section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        "2026-07-01",
        "2026-11-30",
        &[],
    );
    w.first("nov.pdf", &since);
    w.add(
        "figures.pdf",
        &answer(vec![printed(savings, Some(5000), Some(5000), &[])]),
    );
    let b = on(&w, "2026-11-30");
    assert_eq!(b["net"], 500_000);
    assert_eq!(b["owed"], 0);
    assert_eq!(b["old"][0]["balance"]["amount"], 64_000);
    assert_eq!(b["old"][0]["asOf"], "2026-07-31");
}
