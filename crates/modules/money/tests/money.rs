//! Faults that would have shown wrong sums: rows left on an account no longer chosen, a monthly
//! payment that vanishes when missed, money in taken for a refund, a date or an amount that is
//! absurd, and an account number that two accounts could have.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, harbour, payments_app, section};
use serde_json::{Value, json};

fn account(mask: &str, from: &str, to: &str, lines: &[Line]) -> String {
    answer(vec![section(
        "Harbour Bank",
        "savings",
        mask,
        from,
        to,
        lines,
    )])
}

const NOVEMBER: [Line; 2] = [
    (
        "2026-11-03",
        "POS 412345/ZORBA TRADERS",
        -450,
        "600000000001",
    ),
    (
        "2026-11-09",
        "POS 412345/QUILL PAPER CO",
        -1200,
        "600000000002",
    ),
];

/// The count of rows and of rows on each account, by name.
fn by_account(w: &World) -> (usize, Vec<String>) {
    let rows = w.rows();
    let mut names: Vec<String> = rows
        .iter()
        .map(|r| r["account"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names.dedup();
    (rows.len(), names)
}

#[test]
fn rows_go_to_the_account_chosen_the_second_time() {
    let w = World::new();
    w.first(
        "old.pdf",
        &account(
            "XXXX1111",
            "2026-10-01",
            "2026-10-31",
            &[(
                "2026-10-05",
                "POS 412345/ZORBA TRADERS",
                -100,
                "500000000001",
            )],
        ),
    );
    w.add(
        "nov.pdf",
        &account("XXXX2222", "2026-11-01", "2026-11-30", &NOVEMBER),
    );
    let accepted = w.accept();
    w.undo(&accepted).unwrap();
    // This time it is the account already here.
    let id = w.stops()[0]["id"].clone();
    let here = w.overview()["accounts"][0]["id"].clone();
    w.act(
        "accept_account",
        json!({"id": id, "accounts": [
            {"id": "n0", "name": "", "kind": "bank", "same": here},
        ]}),
    );
    assert_eq!(by_account(&w), (3, vec!["Harbour Bank".to_string()]));
    // The same payments in another statement are still the same ones.
    w.add(
        "again.pdf",
        &account("XXXX2222", "2026-11-01", "2026-11-28", &NOVEMBER),
    );
    assert_eq!(by_account(&w).0, 3);
}

#[test]
fn rows_follow_an_account_accepted_again_as_another_kind() {
    let w = World::new();
    w.add(
        "nov.pdf",
        &account("XXXX2222", "2026-11-01", "2026-11-30", &NOVEMBER),
    );
    let accepted = w.accept();
    w.undo(&accepted).unwrap();
    let id = w.stops()[0]["id"].clone();
    w.act(
        "accept_account",
        json!({"id": id, "accounts": [
            {"id": "n0", "name": "Spending card", "kind": "card"},
        ]}),
    );
    assert_eq!(by_account(&w), (2, vec!["Spending card".to_string()]));
    assert_eq!(w.holdings()["accounts"][0]["transactions"], 2);
}

#[test]
fn a_file_added_again_after_removal_is_counted_as_read_this_time() {
    let w = World::new();
    let first = account("XXXX1111", "2026-11-01", "2026-11-30", &NOVEMBER);
    let better = account(
        "XXXX1111",
        "2026-11-01",
        "2026-11-30",
        &[
            NOVEMBER[0],
            (
                "2026-11-09",
                "POS 412345/QUILL PAPER COMPANY WHOLE",
                -1200,
                "600000000002",
            ),
            (
                "2026-11-20",
                "POS 412345/BRIGHT GADGETS",
                -70,
                "600000000003",
            ),
        ],
    );
    let content = format!("TWICE\n{first}\n{better}");
    w.first("nov.pdf", &content);
    let note = w.row("quill")["id"].clone();
    w.act("note", json!({"id": note, "text": "kept"}));
    let id = w.holdings()["statements"][0]["id"].clone();
    w.act("statement_remove", json!({ "id": id }));
    w.add("nov.pdf", &content);
    assert_eq!(w.rows().len(), 3);
    let quill = w.row("quill paper company whole");
    assert_eq!((&quill["id"], &quill["note"]), (&note, &json!(true)));
    let one = w.query("transaction", json!({"id": note}));
    assert_eq!(
        one["printed"].as_array().unwrap().len(),
        1,
        "the old reading is gone"
    );
}

/// Groceries each month from June to November, so that each is open, and what `paid` adds.
fn months(paid: &[(&str, &str, i64)]) -> World {
    let w = World::new();
    let mut lines: Vec<(String, String, i64)> = (6..=11)
        .map(|m| {
            (
                format!("2026-{m:02}-20"),
                "POS 412345/QUILL GROCERS".into(),
                -500,
            )
        })
        .collect();
    for (date, name, rupees) in paid {
        lines.push(((*date).into(), format!("POS 412345/{name}"), *rupees));
    }
    let lines: Vec<Line> = lines
        .iter()
        .map(|l| (l.0.as_str(), l.1.as_str(), l.2, ""))
        .collect();
    w.first("half.pdf", &harbour("2026-06-01", "2026-11-30", &lines));
    w
}

#[test]
fn a_monthly_payment_missed_once_is_shown_missed() {
    let w = months(&[
        ("2026-07-03", "ZORBA LANDLORD", -20_000),
        ("2026-08-03", "ZORBA LANDLORD", -20_000),
        ("2026-09-03", "ZORBA LANDLORD", -20_000),
        ("2026-10-03", "ZORBA LANDLORD", -20_000),
        // Missed in both open months since: it has stopped.
        ("2026-06-05", "BRIGHT GADGETS", -900),
        ("2026-07-05", "BRIGHT GADGETS", -900),
        ("2026-08-05", "BRIGHT GADGETS", -900),
        ("2026-09-05", "BRIGHT GADGETS", -900),
    ]);
    let monthly = w.query("monthly", Value::Null);
    assert_eq!(monthly["month"], "2026-11");
    assert_eq!((&monthly["of"], &monthly["seen"]), (&json!(2), &json!(1)));
    let rows: Vec<Value> = monthly["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap().clone())
        .collect();
    let rent = rows.iter().find(|r| r["amount"] == 2_000_000).unwrap();
    assert_eq!(rent["dots"][11], "missed");
    let month = w.month("2026-11");
    assert_eq!(
        (&month["monthlySeen"], &month["monthlyOf"]),
        (&json!(1), &json!(2))
    );
}

const UPI_SHOP: &str = "UPI/CR/700000000009/ZORBA TRADERS/NWBK/zorba@okx/payment";

#[test]
fn money_from_a_shop_never_paid_is_money_in() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", UPI_SHOP, 300, "700000000009")],
        ),
    );
    assert_eq!(w.rows()[0]["way"], "in");
    assert_eq!(w.month("2026-11")["moneyIn"], 30_000);
}

#[test]
fn money_back_is_a_refund_after_paying_on_a_card_or_when_it_says_so() {
    let w = World::new();
    w.first(
        "card.pdf",
        &answer(vec![section(
            "Harbour Card",
            "credit_card",
            "XXXX5310",
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", "QUILL PAPER", 300, "")],
        )]),
    );
    assert_eq!(
        w.rows()[0]["way"],
        "refund",
        "a card only gets money back from a shop"
    );
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-05", "POS 412345/BRIGHT GADGETS", -900, ""),
                ("2026-11-08", "POS 412345/BRIGHT GADGETS", 100, ""),
            ],
        ),
    );
    assert_eq!(w.row("gadgets")["way"], "refund", "paid before");
}

fn failed(w: &World) -> Vec<String> {
    w.overview()["reading"]["failed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["reason"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn one_absurd_date_is_refused() {
    let w = World::new();
    let dated = |date: &str| {
        harbour(
            "2026-11-01",
            "2026-11-30",
            &[NOVEMBER[0], (date, "POS 412345/X CO", -5, "")],
        )
    };
    w.send("far.pdf", &dated("2031-03-03")).unwrap();
    w.send("long-ago.pdf", &dated("2026-09-01")).unwrap();
    // No period printed: not in the future, and not before 2000.
    let bare = |date: &str| payments_app(&[(date, "Paid to Somebody", -5, "1")]);
    w.send("next-year.pdf", &bare("2027-05-05")).unwrap();
    w.send("old.pdf", &bare("1999-12-31")).unwrap();
    let mut ahead: Value = serde_json::from_str(&dated("2026-11-05")).unwrap();
    ahead["statements"][0]["period"]["end"] = json!("2031-01-01");
    w.send("period.pdf", &ahead.to_string()).unwrap();
    // A card prints what was bought before its period began.
    w.send("card.pdf", &dated("2026-10-01")).unwrap();
    w.settle();
    assert_eq!(
        failed(&w),
        [
            "It has a payment dated 3 March 2031, far outside the period it covers.",
            "It has a payment dated 1 September 2026, far outside the period it covers.",
            "It has a payment dated 5 May 2027, which cannot be right.",
            "It has a payment dated 31 December 1999, which cannot be right.",
            "The period it says it covers cannot be right.",
        ]
    );
    assert_eq!(w.stops().len(), 1, "the card's counted on");
}

#[test]
fn absurd_amounts_are_refused_and_sums_never_overflow() {
    let w = World::new();
    let mut huge: Value =
        serde_json::from_str(&account("XXXX1111", "2026-11-01", "2026-11-30", &NOVEMBER)).unwrap();
    huge["statements"][0]["transactions"][0]["amount_paise"] = json!(20_000_000_000_000_i64);
    w.send("huge.pdf", &huge.to_string()).unwrap();
    w.settle();
    assert_eq!(failed(&w), ["It has an amount too large to be right."]);
    let mut totals: Value =
        serde_json::from_str(&account("XXXX1111", "2026-11-01", "2026-11-30", &NOVEMBER)).unwrap();
    totals["statements"][0]["summary"] = json!({"opening_paise": i64::MAX, "closing_paise": i64::MIN,
        "total_debit_paise": i64::MAX});
    totals["statements"][0]["checks"] = json!([{"name": "summary_totals", "outcome": "failed"}]);
    w.first("totals.pdf", &totals.to_string());
    let stop = w.stops()[0]["id"].clone();
    let seen = w.query("stop", json!({ "id": stop }));
    assert_eq!(seen["checks"][0]["name"], "Closing balance");
}

#[test]
fn a_number_that_two_accounts_could_have_is_asked_about() {
    let w = World::new();
    w.first(
        "a.pdf",
        &account("XXXX117788", "2026-09-01", "2026-09-30", &[]),
    );
    w.add(
        "b.pdf",
        &account("XXXX227788", "2026-10-01", "2026-10-31", &[]),
    );
    w.accept();
    w.add(
        "c.pdf",
        &account("XXXX7788", "2026-11-01", "2026-11-30", &NOVEMBER),
    );
    assert_eq!(w.stops()[0]["kind"], "account");
    assert_eq!(w.rows().len(), 0);
}
