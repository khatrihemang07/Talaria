//! Card statements for the tests of bills and of what pays them.

use serde_json::{Value, json};

use super::{Line, World, answer, harbour, printed, section};

pub fn card(mask: &str, from: &str, to: &str, lines: &[Line]) -> Value {
    section("Harbour Card", "credit_card", mask, from, to, lines)
}

/// A card's section with the bill's opening and closing, in rupees.
pub fn billed(mask: &str, (from, to): (&str, &str), owed: (i64, i64), lines: &[Line]) -> Value {
    printed(card(mask, from, to, lines), Some(owed.0), Some(owed.1), &[])
}

pub const MAIN: &str = "XXXX5310";
pub const SECOND: &str = "XXXX6628";
pub const OCT: (&str, &str) = ("2026-10-01", "2026-10-31");
pub const NOV: (&str, &str) = ("2026-11-01", "2026-11-30");

pub fn on(w: &World, day: &str) -> Value {
    w.query("balances", json!({ "day": day }))
}

/// The amounts of every row of one kind, in the order of their names.
pub fn lines(balances: &Value, kind: &str) -> Vec<Value> {
    let rows = balances[kind].as_array().unwrap();
    let mut all: Vec<Value> = rows
        .iter()
        .flat_map(|r| r["lines"].as_array().unwrap().clone())
        .collect();
    all.sort_by_key(|l| l["accounts"][0]["name"].as_str().unwrap().to_string());
    all
}

/// Each card line as its names, what is owed, the date it is of and whether it was worked out.
pub fn cards(w: &World, day: &str) -> Vec<(String, i64, Value, bool)> {
    lines(&on(w, day), "cards")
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

pub fn line(
    name: &str,
    amount: i64,
    as_of: Option<&str>,
    worked_out: bool,
) -> (String, i64, Value, bool) {
    (name.into(), amount, json!(as_of), worked_out)
}

/// A bank account, and a card bill of ₹4,000 dated 31 October.
pub fn unpaid(payments: &[Line]) -> World {
    let w = World::new();
    w.first("oct.pdf", &answer(vec![billed(MAIN, OCT, (0, 4000), &[])]));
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
    w.add("pay.pdf", &harbour("2026-10-01", "2026-12-20", payments));
    w
}

pub fn owed_on(w: &World, day: &str) -> i64 {
    let lines = cards(w, day);
    assert_eq!(lines.len(), 1, "{lines:?}");
    lines[0].1
}
