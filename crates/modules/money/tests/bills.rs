//! What was owed on cards: by bill, not by card.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::cards::{MAIN, NOV, OCT, SECOND, billed, card, cards, line, on, owed_on, unpaid};
use common::{World, answer, harbour, printed, section};
use serde_json::{Value, json};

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
    assert_eq!(b["net"], Value::Null);
    // Between bills whose rows add up: the last one and the rows since, borne out by the next.
    assert_eq!(cards(&w, "2026-11-05"), [line(both, 350_000, None, false)]);
    assert_eq!(cards(&w, "2026-11-10"), [line(both, 370_000, None, false)]);
    assert_eq!(cards(&w, "2026-11-12"), [line(both, 70_000, None, false)]);
    // Before the first bill's date: what it opened with and the rows.
    assert_eq!(cards(&w, "2026-10-07"), [line(both, 200_000, None, false)]);
    let before = on(&w, "2026-09-30");
    assert_eq!(before["cards"], json!([]));
    assert_eq!(before["unknownCards"], json!([]), "they opened empty");
    // After the last statement: the last known, with its date.
    assert_eq!(
        cards(&w, "2026-12-15"),
        [line(both, 70_000, Some("2026-11-30"), true)]
    );
    assert_eq!(
        on(&w, "2026-12-15")["behind"],
        json!([]),
        "bank accounts only"
    );
}

#[test]
fn a_newer_bill_that_shares_a_card_replaces_the_older() {
    let w = shared();
    // December lists the first card alone; the second has a bill of its own.
    let dec = ("2026-12-01", "2026-12-20");
    w.add("dec.pdf", &answer(vec![billed(MAIN, dec, (700, 450), &[])]));
    w.add("own.pdf", &answer(vec![billed(SECOND, dec, (0, 80), &[])]));
    assert_eq!(
        cards(&w, "2026-12-20"),
        [
            line("Harbour Card 5310", 45_000, None, false),
            line("Harbour Card 6628", 8000, None, false),
        ]
    );
    let b = on(&w, "2026-12-20");
    assert_eq!(b["unknownCards"], json!([]));
}

#[test]
fn a_card_overpaid_is_below_zero() {
    let w = World::new();
    w.first("nov.pdf", &answer(vec![billed(MAIN, NOV, (0, -250), &[])]));
    assert_eq!(
        cards(&w, "2026-11-30"),
        [line("Harbour Card", -25_000, None, false)]
    );
    assert_eq!(on(&w, "2026-11-30")["owed"], -25_000);
}

#[test]
fn before_a_first_bill_that_opened_owing_the_card_is_unknown() {
    let w = World::new();
    w.first("nov.pdf", &answer(vec![billed(MAIN, NOV, (900, 900), &[])]));
    let b = on(&w, "2026-10-31");
    assert_eq!(b["unknownCards"], json!(["Harbour Card"]));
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
        [line("Harbour Card", 250_000, Some("2026-10-31"), true)]
    );
}

#[test]
fn a_payment_of_the_bills_own_amount_is_taken_off_within_45_days() {
    let pay = |date: &'static str| unpaid(&[(date, "BILLPAY DR-HARBOUR CREDIT CARD", -4000, "7")]);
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

/// A card's section that prints no last day.
fn open_ended(mask: &str, start: Option<&str>, owed: (i64, i64), lines: &[common::Line]) -> Value {
    let mut section = billed(mask, NOV, owed, lines);
    section["period"] = json!({"start": start, "end": null});
    section
}

#[test]
fn a_shared_bill_that_prints_no_end_is_still_owed_once() {
    for start in [Some("2026-11-01"), None] {
        let w = World::new();
        w.first(
            "nov.pdf",
            &answer(vec![
                open_ended(
                    MAIN,
                    start,
                    (0, 700),
                    &[("2026-11-05", "ZORBA TRADERS", -500, "1")],
                ),
                open_ended(
                    SECOND,
                    start,
                    (0, 700),
                    &[("2026-11-20", "QUILL PAPER", -200, "2")],
                ),
            ]),
        );
        let both = "Harbour Card 5310 + Harbour Card 6628";
        assert_eq!(
            cards(&w, "2026-11-20"),
            [line(both, 70_000, None, false)],
            "{start:?}"
        );
    }
}

#[test]
fn two_bills_of_one_file_that_close_alike_over_other_days_stay_two() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &answer(vec![
            billed(MAIN, ("2026-11-01", "2026-11-30"), (0, 0), &[]),
            billed(SECOND, ("2026-11-05", "2026-11-30"), (0, 0), &[]),
        ]),
    );
    assert_eq!(cards(&w, "2026-11-30").len(), 2);
}

/// A bill of the first card alone, closing on 20 December.
fn without_the_second(w: &World, owed: (i64, i64), lines: &[common::Line]) {
    let days = ("2026-12-01", "2026-12-20");
    w.add("dec.pdf", &answer(vec![billed(MAIN, days, owed, lines)]));
}

/// The second card's own bill, over days that bill covers too.
fn the_second_alone(w: &World) {
    let days = ("2026-12-05", "2026-12-24");
    w.add("own.pdf", &answer(vec![billed(SECOND, days, (0, 80), &[])]));
}

#[test]
fn a_card_not_listed_for_two_months_is_within_the_shared_bill() {
    let w = shared();
    without_the_second(&w, (700, 450), &[]);
    let jan = ("2027-01-01", "2027-01-20");
    w.add("jan.pdf", &answer(vec![billed(MAIN, jan, (450, 300), &[])]));
    let again = ("2027-02-01", "2027-02-05");
    w.add(
        "feb.pdf",
        &answer(vec![
            billed(MAIN, again, (300, 200), &[]),
            billed(SECOND, again, (300, 200), &[]),
        ]),
    );
    for day in ["2026-12-20", "2027-01-20", "2027-02-05"] {
        let b = on(&w, day);
        assert_eq!(b["unknownCards"], json!([]), "{day}");
        for line in b["cards"].as_array().unwrap() {
            assert_eq!(line["asOf"], Value::Null, "{day}");
        }
    }
}

#[test]
fn a_card_never_listed_again_is_within_the_shared_bill() {
    let w = shared();
    without_the_second(&w, (700, 450), &[]);
    assert_eq!(on(&w, "2026-12-20")["unknownCards"], json!([]));
    assert_eq!(on(&w, "2026-12-20")["owed"], 45_000);
}

#[test]
fn a_card_that_really_left_is_unknown_until_its_own_bill() {
    let w = shared();
    without_the_second(&w, (700, 450), &[]);
    the_second_alone(&w);
    let b = on(&w, "2026-12-20");
    assert_eq!(b["unknownCards"], json!(["Harbour Card 6628"]));
    assert_eq!(b["owed"], 45_000);
    assert_eq!(on(&w, "2026-11-30")["unknownCards"], json!([]));
    let b = on(&w, "2026-12-24");
    assert_eq!(b["unknownCards"], json!([]));
    assert_eq!(b["owed"], 53_000);
}

#[test]
fn a_card_that_leaves_a_bill_paid_in_full_owes_nothing() {
    let w = shared();
    without_the_second(
        &w,
        (700, 0),
        &[("2026-12-10", "PAYMENT RECEIVED - THANK YOU", 700, "9")],
    );
    the_second_alone(&w);
    assert_eq!(on(&w, "2026-12-20")["unknownCards"], json!([]));
}

/// A savings section from a day to the end of November, with 5,000 before its one payment.
fn bank(from: &str) -> Value {
    let section = section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        from,
        "2026-11-30",
        &[("2026-11-10", "POS 412345/ZORBA TRADERS", -100, "1")],
    );
    printed(section, Some(5000), Some(4900), &[])
}

#[test]
fn a_card_bill_does_not_change_net() {
    let w = World::new();
    let nov = bank("2026-11-01");
    w.first("bank.pdf", &answer(vec![nov]));
    assert_eq!(on(&w, "2026-11-30")["net"], 490_000);
    w.first("card.pdf", &answer(vec![billed(MAIN, NOV, (0, 700), &[])]));
    let b = on(&w, "2026-11-30");
    assert_eq!(b["owed"], 70_000);
    assert_eq!(b["net"], 490_000);
    assert_eq!(b["course"][12]["amount"], 490_000);
}

#[test]
fn a_card_behind_or_unknown_does_not_leave_net_incomplete() {
    let w = World::new();
    let since = bank("2026-09-01");
    w.first("bank.pdf", &answer(vec![since]));
    w.first("oct.pdf", &answer(vec![billed(MAIN, OCT, (900, 640), &[])]));
    // Before its first bill nothing is known of the card; after its last it is behind.
    for (day, unknown) in [
        ("2026-09-30", json!(["Harbour Card"])),
        ("2026-11-30", json!([])),
    ] {
        let b = on(&w, day);
        assert_eq!(b["unknownCards"], unknown, "{day}");
        assert_eq!(b["unknown"], json!([]), "{day}");
        assert_eq!(b["behind"], json!([]), "{day}");
    }
    for day in ["2026-09-30", "2026-11-30"] {
        assert_eq!(on(&w, day)["course"][12]["incomplete"], false, "{day}");
    }
    let course = w.query("analysis", json!({}))["balance"].clone();
    for point in course.as_array().unwrap() {
        assert_eq!(point["incomplete"], false, "{point}");
    }
}

#[test]
fn cards_alone_give_no_net() {
    let w = World::new();
    let rows: &[common::Line] = &[("2026-11-04", "ZORBA TRADERS", -700, "3")];
    w.first("card.pdf", &answer(vec![billed(MAIN, NOV, (0, 700), rows)]));
    let b = on(&w, "2026-11-30");
    assert_eq!(b["owed"], 70_000);
    assert_eq!(b["net"], Value::Null);
    assert_eq!(w.query("analysis", json!({}))["balance"], json!([]));
}

#[test]
fn the_course_of_net_starts_with_the_first_bank_statement() {
    let w = World::new();
    w.first("card.pdf", &answer(vec![billed(MAIN, OCT, (0, 640), &[])]));
    let nov = bank("2026-11-01");
    w.first("bank.pdf", &answer(vec![nov]));
    let course = w.query("analysis", json!({"kind": "three"}))["balance"].clone();
    assert_eq!(course[0]["day"], "2026-11-01");
    assert_eq!(course[0]["amount"], 500_000);
}

#[test]
fn a_waiting_payment_takes_off_each_card_only_what_it_received() {
    let w = World::new();
    w.first("a.pdf", &answer(vec![billed(MAIN, OCT, (0, 9000), &[])]));
    w.first("b.pdf", &answer(vec![billed(SECOND, OCT, (0, 3000), &[])]));
    // The first card's next download shows its part, a day after the bank's payment. The
    // second card's November statement is still to come.
    let receipt = ("2026-11-11", "PAYMENT RECEIVED - THANK YOU", 4000, "1");
    w.add(
        "part.pdf",
        &answer(vec![card(MAIN, "2026-11-01", "2026-11-15", &[receipt])]),
    );
    let pay = ("2026-11-10", "BILLPAY DR-HARBOUR CREDIT CARD", -7000, "2");
    w.first("pay.pdf", &harbour("2026-10-01", "2026-11-30", &[pay]));
    assert_eq!(w.rows()[0]["waiting"], 300_000);
    let owed = |day: &str| -> Vec<i64> { cards(&w, day).iter().map(|c| c.1).collect() };
    assert_eq!(owed("2026-11-10"), [500_000, 300_000]);
    assert_eq!(owed("2026-11-30"), [500_000, 300_000]);
}

/// The same bill often comes twice: once from Mail and once by hand.
#[test]
fn a_bill_held_in_two_files_is_one_and_is_paid() {
    let w = World::new();
    let october = answer(vec![billed(MAIN, OCT, (0, 4000), &[])]);
    w.first("mail.pdf", &october);
    w.add("hand.pdf", &format!("{october} "));
    let paid: &[common::Line] = &[("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 4000, "1")];
    w.add("nov.pdf", &answer(vec![billed(MAIN, NOV, (4000, 0), paid)]));
    let id = w.overview()["accounts"][0]["id"].clone();
    let bills = w.query("account", json!({ "id": id }))["bills"].clone();
    let of_october: Vec<&Value> = bills
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["day"] == "2026-10-31")
        .collect();
    assert_eq!(of_october.len(), 1, "{bills}");
    assert_eq!(of_october[0]["paid"], 400_000);
    assert_eq!(of_october[0]["paidOn"], "2026-11-10");
}

/// The bill of `day` on the page of the card of this name.
fn bill_of(w: &World, card: &str, day: &str) -> Vec<Value> {
    let accounts = w.overview()["accounts"].clone();
    let mut found = accounts.as_array().unwrap().iter();
    let id = found.find(|a| a["name"] == card).unwrap()["id"].clone();
    let bills = w.query("account", json!({ "id": id }))["bills"].clone();
    let of_day = bills.as_array().unwrap().iter();
    of_day.filter(|b| b["day"] == day).cloned().collect()
}

#[test]
fn a_receipt_counts_for_a_shared_bill_until_that_cards_own_next_one() {
    let w = World::new();
    let shared = ("2026-11-01", "2026-11-05");
    w.first(
        "shared.pdf",
        &answer(vec![
            billed(MAIN, shared, (0, 1000), &[]),
            billed(SECOND, shared, (0, 1000), &[]),
        ]),
    );
    let own = ("2026-11-06", "2026-11-20");
    w.add("own.pdf", &answer(vec![billed(MAIN, own, (0, 0), &[])]));
    let receipt = ("2026-11-25", "PAYMENT RECEIVED - THANK YOU", 1000, "1");
    let after = card(SECOND, "2026-11-06", "2026-11-30", &[receipt]);
    w.add("after.pdf", &answer(vec![after]));
    let bill = bill_of(&w, "Harbour Card 6628", "2026-11-05");
    assert_eq!(bill[0]["paidOn"], "2026-11-25", "{bill:?}");
}

#[test]
fn of_two_bills_of_a_day_the_later_file_stands_unless_it_does_not_add_up() {
    let w = World::new();
    let file = |closing: i64| answer(vec![billed(MAIN, OCT, (0, closing), &[])]);
    w.first("a.pdf", &file(4000));
    w.add("b.pdf", &file(5000));
    let amounts = |w: &World| -> Vec<Value> {
        let bills = bill_of(w, "Harbour Card", "2026-10-31");
        bills.iter().map(|b| b["amount"].clone()).collect()
    };
    assert_eq!(amounts(&w), [json!(500_000)]);
    let mut failed = billed(MAIN, OCT, (0, 6000), &[]);
    failed["checks"] = json!([{"name": "balance_chain", "outcome": "failed"}]);
    w.add("c.pdf", &answer(vec![failed]));
    w.act("count_anyway", json!({"id": w.stops()[0]["id"]}));
    assert_eq!(amounts(&w), [json!(500_000)]);
    assert_eq!(owed_on(&w, "2026-10-31"), 500_000);
}

/// A bill of ₹4,000, then a shop gives back more than it comes to.
#[test]
fn a_bill_is_paid_on_the_day_of_a_payment_and_not_of_a_refund() {
    let w = World::new();
    w.first("oct.pdf", &answer(vec![billed(MAIN, OCT, (0, 4000), &[])]));
    let refund = ("2026-11-10", "POS 412345/ZORBA TRADERS", 5000, "1");
    let only = card(MAIN, "2026-11-01", "2026-11-12", &[refund]);
    w.add("refund.pdf", &answer(vec![only]));
    let bill = || bill_of(&w, "Harbour Card", "2026-10-31")[0].clone();
    // With no payment at all, the day it was covered.
    assert_eq!(bill()["paidOn"], "2026-11-10");
    let payment = ("2026-11-16", "PAYMENT RECEIVED - THANK YOU", 4000, "2");
    let later = card(MAIN, "2026-11-13", "2026-11-20", &[payment]);
    w.add("payment.pdf", &answer(vec![later]));
    assert_eq!(bill()["paid"], 900_000);
    assert_eq!(bill()["paidOn"], "2026-11-16");
}
