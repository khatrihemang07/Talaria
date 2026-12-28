//! The list over days, with each day's closing balance, and the balance after a payment.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, printed, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn dates(list: &Value) -> Vec<String> {
    list["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["date"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn days_are_both_included_and_either_may_stand_alone() {
    let w = World::new();
    let lines: &[Line] = &[
        ("2026-09-30", "POS 412345/ZORBA TRADERS", -1, "1"),
        ("2026-10-01", "POS 412345/ZORBA TRADERS", -2, "2"),
        ("2026-10-15", "POS 412345/ZORBA TRADERS", -4, "3"),
        ("2026-11-02", "POS 412345/ZORBA TRADERS", -8, "4"),
    ];
    w.first(
        "all.pdf",
        &common::harbour("2026-09-01", "2026-11-30", lines),
    );
    for (input, out, days) in [
        (
            json!({"from": "2026-10-01", "to": "2026-10-15"}),
            600,
            vec!["2026-10-15", "2026-10-01"],
        ),
        (
            json!({"from": "2026-10-15"}),
            1200,
            vec!["2026-11-02", "2026-10-15"],
        ),
        (
            json!({"to": "2026-10-01"}),
            300,
            vec!["2026-10-01", "2026-09-30"],
        ),
    ] {
        let list = w.list(input.clone());
        assert_eq!(list["out"], out, "{input}");
        assert_eq!(dates(&list), days, "{input}");
        assert_eq!(list["count"], 2, "{input}");
    }
}

#[test]
fn days_are_paged_whole_within_their_range() {
    let w = World::new();
    let all: Vec<String> = (1..=4).map(|d| format!("2026-11-{d:02}")).collect();
    let mut lines: Vec<Line> = Vec::new();
    for date in &all {
        for _ in 0..60 {
            lines.push((date, "POS 412345/ZORBA TRADERS", -10, ""));
        }
    }
    w.first(
        "nov.pdf",
        &common::harbour("2026-11-01", "2026-11-30", &lines),
    );
    let asked = json!({"from": "2026-11-01", "to": "2026-11-03"});
    let page = w.list(asked);
    assert_eq!(page["count"], 180);
    assert_eq!(page["out"], 180_000);
    assert_eq!(dates(&page), ["2026-11-03", "2026-11-02"]);
    let rest = w.list(json!({
        "from": "2026-11-01", "to": "2026-11-03", "after": page["next"],
    }));
    assert_eq!(dates(&rest), ["2026-11-01"]);
    assert_eq!(rest["next"], Value::Null);
    assert_eq!(rest["count"], 180);
}

#[test]
fn a_range_that_cannot_be_is_refused() {
    let w = World::new();
    for (input, said) in [
        (json!({"from": "2026-11-31"}), "That is not a date."),
        (json!({"to": "soon"}), "That is not a date."),
        (
            json!({"from": "2026-11-02", "to": "2026-11-01"}),
            "The first day is after the last.",
        ),
        (
            json!({"month": "2026-11", "from": "2026-11-01"}),
            "Choose a month or days, not both.",
        ),
    ] {
        let refused = w
            .call(
                "module_query",
                json!({"module": "money", "name": "transactions", "input": input}),
            )
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Validation, "{input}");
        assert_eq!(refused.message, said, "{input}");
    }
}

/// Harbour Bank with its balances, and a card with a bill of its own.
fn accounts() -> World {
    let w = World::new();
    let bank = section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        "2026-11-01",
        "2026-11-30",
        &[
            ("2026-11-03", "POS 412345/ZORBA TRADERS", -500, "1"),
            ("2026-11-10", "POS 412345/QUILL PAPER", -300, "2"),
        ],
    );
    w.first(
        "bank.pdf",
        &answer(vec![printed(bank, Some(10_000), None, &[9500, 9200])]),
    );
    let card = section(
        "Harbour Card",
        "credit_card",
        "XXXX5310",
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-05", "MARLIN BOOKS", -250, "3")],
    );
    w.first(
        "card.pdf",
        &answer(vec![printed(card, Some(100), Some(350), &[])]),
    );
    w
}

fn account(w: &World, name: &str) -> Value {
    w.overview()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap()["id"]
        .clone()
}

fn balances(list: &Value) -> Vec<Value> {
    list["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["balance"].clone())
        .collect()
}

fn balance(amount: i64, owed: bool, worked_out: bool) -> Value {
    json!({"amount": amount, "owed": owed, "workedOut": worked_out})
}

#[test]
fn a_day_of_one_account_shows_its_closing_balance() {
    let w = accounts();
    let bank = account(&w, "Harbour Bank");
    let list = w.list(json!({"account": bank}));
    assert_eq!(
        balances(&list),
        [
            balance(920_000, false, false),
            balance(950_000, false, false)
        ]
    );
    let list = w.list(json!({"account": bank, "month": "2026-11", "search": "  "}));
    assert_eq!(balances(&list)[0], balance(920_000, false, false));
    let card = account(&w, "Harbour Card");
    let list = w.list(json!({"account": card, "from": "2026-11-01"}));
    assert_eq!(balances(&list), [balance(35_000, true, true)]);
    // Hidden where rows may be missing from the day, or of more than one account.
    for input in [
        json!({"account": bank, "direction": "out"}),
        json!({"account": bank, "search": "zorba"}),
        json!({"account": bank, "category": "unsorted"}),
        json!({"account": bank, "payee": w.row("ZORBA")["face"]["id"]}),
        json!({}),
    ] {
        let list = w.list(input.clone());
        assert!(balances(&list).iter().all(Value::is_null), "{input}");
    }
}

#[test]
fn a_card_that_shares_its_bill_has_no_balance_of_its_own() {
    let w = World::new();
    let card = |mask: &str, reference: &str| {
        let lines: &[Line] = &[("2026-11-05", "MARLIN BOOKS", -250, reference)];
        let section = section(
            "Harbour Card",
            "credit_card",
            mask,
            "2026-11-01",
            "2026-11-30",
            lines,
        );
        printed(section, Some(0), Some(500), &[])
    };
    w.first(
        "cards.pdf",
        &answer(vec![card("XXXX5310", "1"), card("XXXX6628", "2")]),
    );
    let id = account(&w, "Harbour Card 5310");
    let list = w.list(json!({"account": id}));
    assert_eq!(balances(&list), [Value::Null]);
}

#[test]
fn a_payment_says_the_balance_printed_after_it() {
    let w = accounts();
    let after = |name: &str| {
        let id = w.row(name)["id"].clone();
        w.query("transaction", json!({ "id": id }))["after"].clone()
    };
    assert_eq!(after("ZORBA"), balance(950_000, false, false));
    assert_eq!(after("MARLIN"), Value::Null, "a card prints none");
    let loan = section(
        "Northway",
        "loan",
        "XXXXXXXX9082",
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-05", "EMI RECEIVED", 4000, "4")],
    );
    w.first(
        "loan.pdf",
        &answer(vec![printed(loan, None, None, &[-86_000])]),
    );
    assert_eq!(after("Northway Loan"), balance(8_600_000, true, false));
}
