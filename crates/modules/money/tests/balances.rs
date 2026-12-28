//! What was held and owed on a day.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, printed, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn bank(issuer: &str, mask: &str, from: &str, to: &str, lines: &[Line]) -> Value {
    section(issuer, "savings", mask, from, to, lines)
}

fn harbour(from: &str, to: &str, lines: &[Line]) -> Value {
    bank("Harbour Bank", "XXXXXXXX7788", from, to, lines)
}

fn northway(from: &str, to: &str, lines: &[Line]) -> Value {
    bank("Northway Bank", "XXXXXXXX2041", from, to, lines)
}

fn on(w: &World, day: &str) -> Value {
    w.query("balances", json!({ "day": day }))
}

/// The amount and date it is of, of the one line of a group.
fn one(balances: &Value, group: &str) -> (i64, Value) {
    let lines = balances[group].as_array().unwrap();
    assert_eq!(lines.len(), 1, "{group}: {balances}");
    let amount = lines[0]["balance"]["amount"].as_i64().unwrap();
    (amount, lines[0]["asOf"].clone())
}

fn names(balances: &Value, group: &str) -> Vec<String> {
    let name = |a: &Value| a["name"].as_str().unwrap().to_string();
    balances[group]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            let accounts = line["accounts"].as_array().unwrap();
            accounts.iter().map(name).collect::<Vec<_>>().join(" + ")
        })
        .collect()
}

/// November, with two days of two rows each: one printed in order, one newest first.
fn november(opening: Option<i64>) -> String {
    let lines: &[Line] = &[
        ("2026-11-03", "POS 412345/ZORBA TRADERS", -500, "1"),
        ("2026-11-10", "NEFT-AB00001-LUMEN SYSTEMS PAY", 2000, "2"),
        ("2026-11-10", "POS 412345/QUILL PAPER", -300, "3"),
        ("2026-11-20", "NEFT-AB00001-LUMEN SYSTEMS PAY", 50, "4"),
        ("2026-11-20", "POS 412345/ZORBA TRADERS", -1000, "5"),
    ];
    let section = harbour("2026-11-01", "2026-11-30", lines);
    let after = [9500, 11_500, 11_200, 10_250, 10_200];
    answer(vec![printed(section, opening, None, &after)])
}

#[test]
fn a_banks_day_closes_however_its_rows_are_ordered() {
    let w = World::new();
    w.first("nov.pdf", &november(Some(10_000)));
    for (day, amount) in [
        ("2026-11-01", 1_000_000),
        ("2026-11-05", 950_000),
        ("2026-11-10", 1_120_000),
        ("2026-11-20", 1_025_000),
        ("2026-11-30", 1_025_000),
    ] {
        let b = on(&w, day);
        assert_eq!(one(&b, "bank"), (amount, Value::Null), "{day}");
        assert_eq!(b["net"], amount);
        assert_eq!(b["held"], amount);
        assert_eq!(b["owed"], 0);
        assert_eq!(
            b["bank"][0]["balance"],
            json!({"amount": amount, "owed": false, "workedOut": false})
        );
        assert_eq!(b["bank"][0]["accounts"][0]["name"], "Harbour Bank");
        assert_eq!(b["bank"][0]["endings"], json!(["7788"]));
    }
}

#[test]
fn a_missing_opening_is_worked_back_from_the_printed_balances() {
    let w = World::new();
    w.first("nov.pdf", &november(None));
    let b = on(&w, "2026-11-01");
    assert_eq!(one(&b, "bank").0, 1_000_000);
    assert_eq!(b["bank"][0]["balance"]["workedOut"], true);
    assert_eq!(one(&on(&w, "2026-11-10"), "bank").0, 1_120_000);
    assert_eq!(one(&on(&w, "2026-11-20"), "bank").0, 1_025_000);
}

#[test]
fn a_gap_shows_the_last_known_amount_and_its_date() {
    let w = World::new();
    let sep = harbour("2026-09-01", "2026-09-30", &[]);
    let nov = harbour("2026-11-01", "2026-11-30", &[]);
    w.first(
        "sep.pdf",
        &answer(vec![printed(sep, Some(5000), Some(5000), &[])]),
    );
    w.add(
        "nov.pdf",
        &answer(vec![printed(nov, Some(7000), Some(7000), &[])]),
    );
    let b = on(&w, "2026-10-15");
    assert_eq!(one(&b, "bank"), (500_000, json!("2026-09-30")));
    assert_eq!(b["behind"], json!(["Harbour Bank"]));
    assert_eq!(b["net"], 500_000);
    assert_eq!(one(&on(&w, "2026-11-02"), "bank"), (700_000, Value::Null));
    let after = on(&w, "2026-12-20");
    assert_eq!(one(&after, "bank"), (700_000, json!("2026-11-30")));
}

#[test]
fn an_account_long_silent_is_listed_apart_and_left_out_of_net() {
    let w = World::new();
    let july = northway("2026-07-01", "2026-07-31", &[]);
    let since = harbour("2026-07-01", "2026-11-30", &[]);
    w.first(
        "old.pdf",
        &answer(vec![printed(july, Some(900), Some(900), &[])]),
    );
    w.first(
        "nov.pdf",
        &answer(vec![printed(since, Some(5000), Some(5000), &[])]),
    );
    // Sixty days on, it is still behind.
    let b = on(&w, "2026-09-29");
    assert_eq!(b["net"], 590_000);
    assert_eq!(b["behind"], json!(["Northway Bank"]));
    let b = on(&w, "2026-09-30");
    assert_eq!(b["net"], 500_000);
    assert_eq!(one(&b, "old"), (90_000, json!("2026-07-31")));
    assert_eq!(names(&b, "bank"), ["Harbour Bank"]);
    // Against the newest statement, not a day far ahead of it.
    let b = on(&w, "2027-06-30");
    assert_eq!(b["net"], 500_000);
    assert_eq!(b["behind"], json!(["Harbour Bank"]));
}

#[test]
fn before_its_first_statement_an_account_is_unknown_unless_it_opened_empty() {
    let w = World::new();
    let older = harbour("2026-09-01", "2026-11-30", &[]);
    let newer = northway("2026-11-01", "2026-11-30", &[]);
    w.first(
        "harbour.pdf",
        &answer(vec![printed(older, Some(5000), Some(5000), &[])]),
    );
    w.first(
        "northway.pdf",
        &answer(vec![printed(newer, Some(800), Some(800), &[])]),
    );
    let b = on(&w, "2026-10-31");
    assert_eq!(b["unknown"], json!(["Northway Bank"]));
    assert_eq!(b["net"], 500_000);
    let empty = bank(
        "Cedar Bank",
        "XXXXXXXX3309",
        "2026-11-01",
        "2026-11-30",
        &[],
    );
    w.first(
        "cedar.pdf",
        &answer(vec![printed(empty, Some(0), Some(0), &[])]),
    );
    let b = on(&w, "2026-10-31");
    assert_eq!(b["unknown"], json!(["Northway Bank"]));
    let b = on(&w, "2026-08-31");
    assert_eq!(b["net"], Value::Null);
    assert_eq!(b["unknown"], json!(["Harbour Bank", "Northway Bank"]));
    assert_eq!(b["held"], 0);
}

#[test]
fn a_loan_is_owed_and_never_in_net() {
    let w = World::new();
    let loan = section(
        "Northway",
        "loan",
        "XXXXXXXX9082",
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-05", "EMI RECEIVED", 4000, "1")],
    );
    let savings = harbour("2026-11-01", "2026-11-30", &[]);
    // Printed below zero, as some lenders do.
    w.first(
        "loan.pdf",
        &answer(vec![printed(loan, Some(-90_000), None, &[-86_000])]),
    );
    w.first(
        "nov.pdf",
        &answer(vec![printed(savings, Some(5000), Some(5000), &[])]),
    );
    let b = on(&w, "2026-11-30");
    assert_eq!(
        b["loans"][0]["balance"],
        json!({"amount": 8_600_000, "owed": true, "workedOut": false})
    );
    assert_eq!(one(&on(&w, "2026-11-04"), "loans").0, 9_000_000);
    assert_eq!(b["net"], 500_000);
    assert_eq!(b["owed"], 0);
}

#[test]
fn a_statement_counted_anyway_is_worked_out_and_an_overdrawn_account_is_below_zero() {
    let w = World::new();
    w.first(
        "oct.pdf",
        &answer(vec![harbour("2026-10-01", "2026-10-31", &[])]),
    );
    let mut section = printed(
        harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", "POS 412345/ZORBA TRADERS", -500, "1")],
        ),
        Some(300),
        None,
        &[-200],
    );
    section["checks"] = json!([{"name": "balance_chain", "outcome": "failed"}]);
    w.add("nov.pdf", &answer(vec![section]));
    w.act("count_anyway", json!({"id": w.stops()[0]["id"]}));
    let b = on(&w, "2026-11-30");
    assert_eq!(
        b["bank"][0]["balance"],
        json!({"amount": -20_000, "owed": false, "workedOut": true})
    );
    assert_eq!(b["net"], -20_000);
}

#[test]
fn the_day_and_the_arrows() {
    let w = World::new();
    let empty = w.query("balances", json!({}));
    assert_eq!(empty["day"], "2026-12-26");
    assert_eq!(empty["today"], "2026-12-26");
    assert_eq!(empty["net"], Value::Null);
    for field in ["earlier", "later"] {
        assert_eq!(empty[field], Value::Null);
    }
    for group in [
        "bank",
        "cards",
        "loans",
        "old",
        "behind",
        "unknown",
        "unknownCards",
    ] {
        assert_eq!(empty[group], json!([]), "{group}");
    }
    let since = harbour("2026-09-01", "2026-11-30", &[]);
    w.first(
        "h.pdf",
        &answer(vec![printed(since, Some(5000), Some(5000), &[])]),
    );
    let b = w.query("balances", json!({}));
    assert_eq!(b["day"], "2026-11-30", "the latest open month's end");
    assert_eq!(b["earlier"], "2026-10-31");
    assert_eq!(b["later"], Value::Null);
    let b = on(&w, "2026-10-15");
    assert_eq!(b["earlier"], "2026-09-30");
    assert_eq!(b["later"], "2026-10-31");
    assert_eq!(on(&w, "2026-09-10")["earlier"], Value::Null);
}

#[test]
fn a_day_that_is_no_day_is_refused() {
    let w = World::new();
    for day in [
        "2026-02-30",
        "2026-11",
        "tomorrow",
        "",
        "0000-01-01",
        "9999-12-31",
    ] {
        let refused = w
            .call(
                "module_query",
                json!({"module": "money", "name": "balances", "input": {"day": day}}),
            )
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Validation, "{day}");
        assert_eq!(refused.message, "That is not a date.", "{day}");
    }
}

#[test]
fn the_overview_has_net_at_the_end_of_the_month_shown() {
    let w = World::new();
    assert_eq!(w.overview()["month"], Value::Null);
    let row: &[Line] = &[("2026-11-10", "POS 412345/ZORBA TRADERS", -100, "1")];
    let older = harbour("2026-09-01", "2026-11-30", row);
    let newer = northway("2026-11-01", "2026-11-30", &[]);
    w.first(
        "harbour.pdf",
        &answer(vec![printed(older, Some(5000), Some(4900), &[])]),
    );
    assert_eq!(w.month("2026-10")["net"]["incomplete"], false);
    w.first(
        "northway.pdf",
        &answer(vec![printed(newer, Some(800), Some(800), &[])]),
    );
    let net = w.month("2026-11")["net"].clone();
    assert_eq!(net["day"], "2026-11-30");
    assert_eq!(net["amount"], 570_000);
    assert_eq!(net["incomplete"], false);
    let columns = net["columns"].as_array().unwrap();
    assert_eq!(columns.len(), 12);
    let column = |n: usize| {
        (
            columns[n]["month"].as_str().unwrap().to_string(),
            columns[n]["amount"].as_i64().unwrap(),
            columns[n]["state"].as_str().unwrap().to_string(),
        )
    };
    assert_eq!(column(0), ("2026-01".into(), 0, "none".into()));
    assert_eq!(column(9), ("2026-10".into(), 500_000, "partly".into()));
    assert_eq!(column(10), ("2026-11".into(), 570_000, "open".into()));
    assert_eq!(column(11), ("2026-12".into(), 570_000, "partly".into()));
    assert_eq!(
        w.month("2026-07")["net"],
        Value::Null,
        "nothing that far back"
    );
}

#[test]
fn of_two_files_that_end_on_a_day_the_one_with_more_of_it_is_believed() {
    let early: &[Line] = &[("2026-11-30", "POS 412345/ZORBA TRADERS", -100, "1")];
    let full: &[Line] = &[
        ("2026-11-30", "POS 412345/ZORBA TRADERS", -100, "1"),
        ("2026-11-30", "POS 412345/QUILL PAPER", -200, "2"),
    ];
    let file = |lines: &[Line], closing: i64, after: &[i64]| {
        let section = harbour("2026-11-01", "2026-11-30", lines);
        answer(vec![printed(section, Some(1000), Some(closing), after)])
    };
    let early = file(early, 900, &[900]);
    let full = file(full, 700, &[900, 700]);
    for (first, second) in [(&early, &full), (&full, &early)] {
        let w = World::new();
        w.first("a.pdf", first);
        w.add("b.pdf", second);
        assert_eq!(one(&on(&w, "2026-11-30"), "bank").0, 70_000);
    }
}
