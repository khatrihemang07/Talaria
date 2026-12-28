//! What changes over months: in, out and left over, balances, categories and payees.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, harbour, printed, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

/// June to November of Harbour Bank, each closing ₹20,000 higher but November, which has a
/// large purchase and closes ₹5,000 higher.
fn half_a_year() -> World {
    let w = World::new();
    let months = [
        ("2026-06", "30"),
        ("2026-07", "31"),
        ("2026-08", "31"),
        ("2026-09", "30"),
        ("2026-10", "31"),
        ("2026-11", "30"),
    ];
    let mut opening = 100_000;
    for (n, (month, end)) in months.iter().enumerate() {
        let day = |d: &str| format!("{month}-{d}");
        let dates = [
            day("01"),
            day("03"),
            day("10"),
            day("15"),
            day("18"),
            day("21"),
        ];
        let reference = |k: usize| format!("9000000{n}{k:04}");
        let refs: Vec<String> = (0..6).map(reference).collect();
        let mut lines: Vec<Line> = vec![
            (
                &dates[0],
                "NEFT-AB00001-LUMEN SYSTEMS PAY",
                50_000,
                &refs[0],
            ),
            (&dates[1], "POS 412345/ZORBA LANDLORD", -20_000, &refs[1]),
            (&dates[2], "POS 412345/QUILL GROCERS", -2_000, &refs[2]),
            (&dates[3], "ACH D- SUMMIT INDEX FUND SIP", -5_000, &refs[3]),
            (&dates[4], "POS 412345/MARLIN LENDERS", -3_000, &refs[4]),
        ];
        let mut closing = opening + 20_000;
        if n == 5 {
            lines.push((&dates[5], "POS 412345/BRIGHT GADGETS", -15_000, &refs[5]));
            closing -= 15_000;
        }
        let (first, last) = (day("01"), day(end));
        let section = section(
            "Harbour Bank",
            "savings",
            "XXXXXXXX7788",
            &first,
            &last,
            &lines,
        );
        let content = common::answer(vec![printed(section, Some(opening), Some(closing), &[])]);
        if n == 0 {
            w.first("jun.pdf", &content);
        } else {
            w.add(&format!("{month}.pdf"), &content);
        }
        opening = closing;
    }
    for (name, category) in [
        ("landlord", "home"),
        ("grocers", "groceries"),
        ("gadgets", "shopping"),
        ("summit", "investments"),
        ("marlin", "loans"),
    ] {
        let id = w.row(name)["face"]["id"].clone();
        w.act("place", json!({"id": id, "category": category}));
    }
    w
}

fn analysis(w: &World, input: Value) -> Value {
    w.query("analysis", input)
}

fn span(from: &str, to: &str) -> Value {
    json!({"from": from, "to": to})
}

fn flow(of: &Value) -> (i64, i64, i64, i64, i64, i64) {
    let n = |field: &str| of[field].as_i64().unwrap();
    (
        n("moneyIn"),
        n("spent"),
        n("beside"),
        n("left"),
        n("aside"),
        n("stayed"),
    )
}

fn amounts(analysis: &Value) -> Vec<Value> {
    analysis["balance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["amount"].clone())
        .collect()
}

#[test]
fn three_months_against_the_three_before() {
    let w = half_a_year();
    let a = analysis(&w, json!({"kind": "three"}));
    assert_eq!(a["kind"], "three");
    assert_eq!(a["span"], span("2026-09-01", "2026-11-30"));
    assert_eq!(a["compared"], span("2026-06-01", "2026-08-31"));
    assert_eq!(a["earlier"], span("2026-06-01", "2026-08-31"));
    assert_eq!(a["later"], Value::Null);
    let months = a["months"].as_array().unwrap();
    assert_eq!(months.len(), 3);
    assert_eq!(months[0]["month"], "2026-09");
    assert_eq!(months[0]["state"], "open");
    assert_eq!(
        flow(&months[0]),
        (5_000_000, 2_200_000, 300_000, 2_500_000, 500_000, 2_000_000)
    );
    assert_eq!(
        flow(&months[2]),
        (5_000_000, 3_700_000, 300_000, 1_000_000, 500_000, 500_000)
    );
    assert_eq!(a["total"]["month"], Value::Null);
    assert_eq!(a["total"]["state"], "open");
    assert_eq!(
        flow(&a["total"]),
        (
            15_000_000, 8_100_000, 900_000, 6_000_000, 1_500_000, 4_500_000
        )
    );
    assert_eq!(months[2]["spent"], w.month("2026-11")["spent"]);
    assert_eq!(
        a["categories"],
        json!([
            {"category": "home", "amount": 6_000_000, "payments": 3, "change": 0},
            {"category": "shopping", "amount": 1_500_000, "payments": 1, "change": 1_500_000},
            {"category": "groceries", "amount": 600_000, "payments": 3, "change": 0},
        ])
    );
    let payees: Vec<(Value, Value)> = a["payees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["amount"].clone(), p["payments"].clone()))
        .collect();
    assert_eq!(
        payees,
        [
            (json!(6_000_000), json!(3)),
            (json!(1_500_000), json!(1)),
            (json!(600_000), json!(3))
        ]
    );
    // The payee opens in the list as it was added up.
    let list = w.list(json!({
        "payee": a["payees"][0]["face"]["id"], "from": "2026-09-01", "to": "2026-11-30",
    }));
    assert_eq!(list["out"], 6_000_000);
    assert_eq!(
        amounts(&a),
        [json!(18_000_000), json!(20_000_000), json!(20_500_000)]
    );
    assert_eq!(a["balance"][2]["day"], "2026-11-30");
    assert_eq!(a["balance"][2]["incomplete"], false);
}

#[test]
fn six_months_by_default_and_nothing_to_compare_with() {
    let w = half_a_year();
    let a = analysis(&w, json!({}));
    assert_eq!(a["kind"], "six");
    assert_eq!(a["span"], span("2026-06-01", "2026-11-30"));
    assert_eq!(a["compared"], Value::Null);
    assert_eq!(a["categories"][0]["change"], Value::Null);
    assert_eq!(a["earlier"], Value::Null);
    let id = a["choices"][0]["id"].clone();
    assert_eq!(a["choices"][0]["name"], "Harbour Bank");
    assert_eq!(a["choices"][0]["kind"], "bank");
    let one = analysis(&w, json!({"account": id}));
    assert_eq!(amounts(&one)[0], 12_000_000);
}

#[test]
fn a_financial_year_ends_with_the_latest_open_month() {
    let w = half_a_year();
    let a = analysis(&w, json!({"kind": "year"}));
    assert_eq!(a["span"], span("2026-04-01", "2026-11-30"));
    assert_eq!(a["months"].as_array().unwrap().len(), 8);
    assert_eq!(a["months"][0]["state"], "none");
    assert_eq!(a["total"]["state"], "partly");
    assert_eq!(a["compared"], Value::Null);
    assert_eq!(a["earlier"], Value::Null);
    let a = analysis(&w, json!({"kind": "twelve"}));
    assert_eq!(a["span"], span("2025-12-01", "2026-11-30"));
}

#[test]
fn a_span_may_begin_and_end_within_a_month() {
    let w = half_a_year();
    let asked = span("2026-10-05", "2026-11-09");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    assert_eq!(a["span"], asked);
    let months = a["months"].as_array().unwrap();
    assert_eq!(
        flow(&months[0]),
        (0, 200_000, 300_000, -500_000, 500_000, -1_000_000)
    );
    assert_eq!(
        flow(&months[1]),
        (5_000_000, 2_000_000, 0, 3_000_000, 0, 3_000_000)
    );
    assert_eq!(a["earlier"], span("2026-08-30", "2026-10-04"));
    assert_eq!(a["later"], span("2026-11-10", "2026-12-15"));
    assert_eq!(a["compared"], span("2026-08-30", "2026-10-04"));
    assert_eq!(a["categories"][0]["category"], "home");
    assert_eq!(a["categories"][0]["change"], -2_000_000);
    assert_eq!(a["balance"][0]["day"], "2026-10-31");
    assert_eq!(a["balance"][1]["day"], "2026-11-09");
    assert_eq!(amounts(&a), [json!(20_000_000), json!(23_000_000)]);
}

#[test]
fn an_empty_module_has_an_empty_analysis() {
    let w = World::new();
    let a = analysis(&w, json!({}));
    assert_eq!(a["span"], span("2026-07-01", "2026-12-31"));
    assert_eq!(a["earlier"], Value::Null);
    assert_eq!(a["later"], Value::Null);
    assert_eq!(a["compared"], Value::Null);
    assert_eq!(a["total"]["state"], "none");
    assert_eq!(amounts(&a), vec![Value::Null; 6]);
    for empty in ["choices", "categories", "payees"] {
        assert_eq!(a[empty], json!([]), "{empty}");
    }
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &[]));
    assert_eq!(analysis(&w, json!({}))["balance"][5]["amount"], Value::Null);
}

#[test]
fn a_period_that_cannot_be_is_refused() {
    let w = World::new();
    for (input, said) in [
        (json!({"kind": "custom"}), "Choose the first and last day."),
        (
            json!({"span": span("2026-11-02", "2026-11-01")}),
            "The first day is after the last.",
        ),
        (
            json!({"span": span("2026-11-31", "2026-12-01")}),
            "That is not a date.",
        ),
        (
            json!({"span": span("2015-01-01", "2026-12-01")}),
            "Choose ten years or less.",
        ),
        (json!({"account": "a99"}), "That account is not here."),
    ] {
        let refused = w
            .call(
                "module_query",
                json!({"module": "money", "name": "analysis", "input": input}),
            )
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Validation, "{input}");
        assert_eq!(refused.message, said, "{input}");
    }
}
