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

fn days(analysis: &Value) -> Vec<String> {
    analysis["balance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["day"].as_str().unwrap().to_string())
        .collect()
}

/// The amount of the balance's point of a day.
fn at(analysis: &Value, day: &str) -> Value {
    let points = analysis["balance"].as_array().unwrap();
    points.iter().find(|p| p["day"] == day).unwrap()["amount"].clone()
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
            {"category": "home", "amount": 6_000_000, "payments": 3, "change": 0,
             "months": [2_000_000, 2_000_000, 2_000_000]},
            {"category": "shopping", "amount": 1_500_000, "payments": 1, "change": 1_500_000,
             "months": [0, 0, 1_500_000]},
            {"category": "groceries", "amount": 600_000, "payments": 3, "change": 0,
             "months": [200_000, 200_000, 200_000]},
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
    // Three months or less: every day, from the close of the day before.
    assert_eq!(days(&a).len(), 92);
    assert_eq!(days(&a)[0], "2026-08-31");
    // So the last less the first is what the span itself did.
    assert_eq!(at(&a, "2026-08-31"), 16_000_000);
    assert_eq!(a["total"]["stayed"], 20_500_000 - 16_000_000);
    assert_eq!(at(&a, "2026-09-30"), 18_000_000);
    assert_eq!(at(&a, "2026-10-31"), 20_000_000);
    assert_eq!(at(&a, "2026-11-30"), 20_500_000);
    assert_eq!(a["balance"][91]["incomplete"], false);
    // What came before, added up as the total is.
    assert_eq!(a["before"]["month"], Value::Null);
    assert_eq!(a["before"]["state"], "open");
    assert_eq!(
        flow(&a["before"]),
        (
            15_000_000, 6_600_000, 900_000, 7_500_000, 1_500_000, 6_000_000
        )
    );
}

#[test]
fn a_long_period_has_a_point_a_week_and_at_each_month_end() {
    let w = half_a_year();
    let asked = span("2026-08-25", "2026-11-30");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    assert_eq!(
        days(&a),
        [
            "2026-08-24",
            "2026-08-25",
            "2026-08-31",
            "2026-09-07",
            "2026-09-14",
            "2026-09-21",
            "2026-09-28",
            "2026-09-30",
            "2026-10-05",
            "2026-10-12",
            "2026-10-19",
            "2026-10-26",
            "2026-10-31",
            "2026-11-02",
            "2026-11-09",
            "2026-11-16",
            "2026-11-23",
            "2026-11-30",
        ]
    );
}

#[test]
fn the_balance_stays_within_what_statements_cover() {
    let w = half_a_year();
    let of = |from: &str, to: &str, account: &Value| {
        let mut input = json!({"kind": "custom", "span": span(from, to)});
        if !account.is_null() {
            input["account"] = account.clone();
        }
        analysis(&w, input)
    };
    let a = of("2026-05-25", "2026-06-03", &Value::Null);
    assert_eq!(days(&a), ["2026-06-01", "2026-06-02", "2026-06-03"]);
    let a = of("2026-11-29", "2026-12-10", &Value::Null);
    assert_eq!(days(&a), ["2026-11-28", "2026-11-29", "2026-11-30"]);
    assert_eq!(days(&of("2027-01-01", "2027-02-01", &Value::Null)).len(), 0);
    // With nothing known the day before, it starts with the first day known.
    let a = of("2026-06-01", "2026-06-02", &Value::Null);
    assert_eq!(days(&a), ["2026-06-01", "2026-06-02"]);
    // A card's statement goes further than the bank's.
    let card = section(
        "Harbour Card",
        "credit_card",
        "XXXX5310",
        "2026-11-01",
        "2026-12-02",
        &[],
    );
    w.first(
        "card.pdf",
        &common::answer(vec![printed(card, Some(0), Some(0), &[])]),
    );
    // Net is of bank accounts alone, so a card's later bill does not take it further.
    let a = of("2026-11-29", "2026-12-10", &Value::Null);
    assert_eq!(days(&a).last().unwrap(), "2026-11-30");
    let bank = a["choices"][0]["id"].clone();
    let a = of("2026-11-29", "2026-12-10", &bank);
    assert_eq!(days(&a).last().unwrap(), "2026-11-30");
}

#[test]
fn six_months_by_default_and_nothing_to_compare_with() {
    let w = half_a_year();
    let a = analysis(&w, json!({}));
    assert_eq!(a["kind"], "six");
    assert_eq!(a["span"], span("2026-06-01", "2026-11-30"));
    assert_eq!(a["compared"], Value::Null);
    assert_eq!(a["before"], Value::Null);
    assert_eq!(a["categories"][0]["change"], Value::Null);
    assert_eq!(a["earlier"], Value::Null);
    let id = a["choices"][0]["id"].clone();
    assert_eq!(a["choices"][0]["name"], "Harbour Bank");
    assert_eq!(a["choices"][0]["kind"], "bank");
    let one = analysis(&w, json!({"account": id}));
    assert_eq!(at(&one, "2026-06-30"), 12_000_000);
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
    // The next would reach a month with nothing in it: as long, ending with the last.
    assert_eq!(a["later"], span("2026-10-26", "2026-11-30"));
    assert_eq!(a["compared"], span("2026-08-30", "2026-10-04"));
    assert_eq!(a["categories"][0]["category"], "home");
    assert_eq!(a["categories"][0]["change"], -2_000_000);
    assert_eq!(days(&a).len(), 37);
    assert_eq!(at(&a, "2026-10-04"), 21_000_000);
    assert_eq!(at(&a, "2026-10-31"), 20_000_000);
    assert_eq!(at(&a, "2026-11-09"), 23_000_000);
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
    assert_eq!(a["balance"], json!([]));
    assert_eq!(a["before"], Value::Null);
    for empty in ["choices", "categories", "payees"] {
        assert_eq!(a[empty], json!([]), "{empty}");
    }
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &[]));
    // A statement with no balance printed: still nothing to draw.
    assert_eq!(analysis(&w, json!({}))["balance"], json!([]));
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

#[test]
fn the_arrows_stop_at_the_last_month_with_anything() {
    let w = half_a_year();
    let later = |kind: &str, from: &str, to: &str| {
        analysis(&w, json!({"kind": kind, "span": span(from, to)}))["later"].clone()
    };
    assert_eq!(
        later("three", "2026-06-01", "2026-08-31"),
        span("2026-09-01", "2026-11-30")
    );
    assert_eq!(
        later("three", "2026-08-01", "2026-10-31"),
        span("2026-09-01", "2026-11-30")
    );
    assert_eq!(later("three", "2026-09-01", "2026-11-30"), Value::Null);
    assert_eq!(later("year", "2026-04-01", "2026-11-30"), Value::Null);
    // December is partly in.
    let card = section(
        "Harbour Card",
        "credit_card",
        "XXXX5310",
        "2026-12-01",
        "2026-12-12",
        &[("2026-12-05", "MARLIN BOOKS", -250, "1")],
    );
    w.first("card.pdf", &common::answer(vec![card]));
    assert_eq!(
        later("three", "2026-09-01", "2026-11-30"),
        span("2026-10-01", "2026-12-31")
    );
    assert_eq!(
        later("year", "2026-04-01", "2026-11-30"),
        span("2026-04-01", "2026-12-31")
    );
    assert_eq!(
        later("year", "2025-04-01", "2026-03-31"),
        span("2026-04-01", "2026-12-31")
    );
    assert_eq!(later("year", "2026-04-01", "2026-12-31"), Value::Null);
}

#[test]
fn cards_chosen_together_add_up_each_bill_once() {
    let w = World::new();
    let card = |mask: &str, days: (&str, &str), closing: i64| {
        let section = section("Harbour Card", "credit_card", mask, days.0, days.1, &[]);
        printed(section, Some(0), Some(closing), &[])
    };
    let nov = ("2026-11-01", "2026-11-30");
    w.first(
        "nov.pdf",
        &common::answer(vec![card("XXXX5310", nov, 700), card("XXXX6628", nov, 700)]),
    );
    let dec = ("2026-12-01", "2026-12-20");
    w.add("dec.pdf", &common::answer(vec![card("XXXX5310", dec, 450)]));
    let asked = span("2026-11-30", "2026-12-24");
    let choice = analysis(&w, json!({}))["choices"][0]["id"].clone();
    let input = json!({"kind": "custom", "span": asked, "account": choice});
    let point = |a: &Value, day: &str| {
        let points = a["balance"].as_array().unwrap();
        points.iter().find(|p| p["day"] == day).unwrap()["incomplete"].clone()
    };
    let a = analysis(&w, input.clone());
    assert_eq!(at(&a, "2026-11-30"), 70_000);
    // Not listed is not gone: the bill still covers it.
    assert_eq!(at(&a, "2026-12-20"), 45_000);
    assert_eq!(point(&a, "2026-12-20"), false);
    // A bill of its own beside that one says it has left, and what it owes is not known.
    let own = ("2026-12-05", "2026-12-24");
    w.add("own.pdf", &common::answer(vec![card("XXXX6628", own, 80)]));
    let a = analysis(&w, input);
    assert_eq!(at(&a, "2026-12-20"), 45_000);
    assert_eq!(point(&a, "2026-12-20"), true);
    assert_eq!(at(&a, "2026-12-24"), 53_000);
}

/// Harbour Bank from September to November, Northway Bank for October alone, two Harbour Cards
/// on one November bill and a loan.
fn several() -> World {
    let w = World::new();
    let file = |name: &str, section: Value| {
        w.first(name, &common::answer(vec![section]));
    };
    let harbour = section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        "2026-09-01",
        "2026-11-30",
        &[
            ("2026-09-10", "POS 412345/ZORBA TRADERS", -1000, "1"),
            ("2026-11-10", "NEFT-AB00001-LUMEN SYSTEMS PAY", 500, "2"),
        ],
    );
    file(
        "harbour.pdf",
        printed(harbour, Some(10_000), None, &[9000, 9500]),
    );
    let northway = section(
        "Northway Bank",
        "savings",
        "XXXXXXXX2041",
        "2026-10-01",
        "2026-10-31",
        &[("2026-10-15", "POS 412345/QUILL PAPER", -2000, "3")],
    );
    file(
        "northway.pdf",
        printed(northway, Some(50_000), None, &[48_000]),
    );
    let card = |mask: &str| {
        let days = ("2026-11-01", "2026-11-30");
        let section = section("Harbour Card", "credit_card", mask, days.0, days.1, &[]);
        printed(section, Some(100), Some(700), &[])
    };
    w.first(
        "cards.pdf",
        &common::answer(vec![card("XXXX5310"), card("XXXX6628")]),
    );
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
        &common::answer(vec![printed(loan, None, None, &[-86_000])]),
    );
    w
}

/// September to November, a point a day.
fn autumn(w: &World) -> Value {
    let asked = span("2026-09-01", "2026-11-30");
    analysis(w, json!({"kind": "custom", "span": asked}))
}

fn shared_days(a: &Value) -> Vec<String> {
    a["net"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["day"].as_str().unwrap().to_string())
        .collect()
}

fn accounts(a: &Value) -> &Vec<Value> {
    a["accounts"].as_array().unwrap()
}

fn listed(a: &Value) -> Vec<&str> {
    accounts(a)
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect()
}

fn course<'a>(a: &'a Value, name: &str) -> &'a Value {
    accounts(a)
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no course of {name}"))
}

fn held(a: &Value, name: &str, day: &str) -> Value {
    let n = shared_days(a).iter().position(|d| d == day).unwrap();
    course(a, name)["amounts"][n].clone()
}

#[test]
fn every_account_has_its_amount_on_each_day_of_net_balance() {
    let w = several();
    let a = autumn(&w);
    // Every choice, banks, cards and then loans, the cards on one bill as one.
    let ids: Vec<&Value> = accounts(&a).iter().map(|c| &c["id"]).collect();
    let choices = a["choices"].as_array().unwrap();
    assert_eq!(ids, choices.iter().map(|c| &c["id"]).collect::<Vec<_>>());
    let card = "Harbour Card 5310 and Harbour Card 6628";
    assert_eq!(
        listed(&a),
        ["Harbour Bank", "Northway Bank", card, "Northway Loan"]
    );
    assert_eq!(course(&a, card)["kind"], "card");
    assert_eq!(course(&a, card)["endings"], json!(["5310", "6628"]));
    assert_eq!(course(&a, "Harbour Bank")["endings"], json!(["7788"]));
    assert_eq!(shared_days(&a).len(), 91);
    for c in accounts(&a) {
        assert_eq!(c["amounts"].as_array().unwrap().len(), 91, "{c}");
    }
    for (name, day, amount) in [
        ("Harbour Bank", "2026-09-01", json!(1_000_000)),
        ("Harbour Bank", "2026-09-10", json!(900_000)),
        ("Harbour Bank", "2026-11-30", json!(950_000)),
        // It starts midway.
        ("Northway Bank", "2026-09-29", Value::Null),
        ("Northway Bank", "2026-10-15", json!(4_800_000)),
        ("Northway Bank", "2026-11-30", json!(4_800_000)),
        (card, "2026-09-29", Value::Null),
        (card, "2026-11-30", json!(70_000)),
        ("Northway Loan", "2026-11-05", json!(8_600_000)),
    ] {
        assert_eq!(held(&a, name, day), amount, "{name} {day}");
    }
}

#[test]
fn the_banks_add_up_to_net_balance() {
    let w = several();
    let a = autumn(&w);
    let mut known = 0;
    for (n, point) in a["net"].as_array().unwrap().iter().enumerate() {
        let banks = ["Harbour Bank", "Northway Bank"].map(|b| course(&a, b)["amounts"][n].as_i64());
        if let [Some(one), Some(other)] = banks {
            assert_eq!(point["amount"], one + other, "{point}");
            known += 1;
        }
    }
    assert_eq!(known, 61);
    let at = |day: &str| {
        let points = a["net"].as_array().unwrap();
        points.iter().find(|p| p["day"] == day).unwrap().clone()
    };
    // Northway Bank is unknown before its statement, and behind after it.
    assert_eq!(at("2026-09-10")["incomplete"], true);
    assert_eq!(at("2026-10-15")["incomplete"], false);
    assert_eq!(at("2026-11-30")["incomplete"], true);
    // The same course as Net balance's own, and whatever account is asked for.
    assert_eq!(a["net"], a["balance"]);
    let asked = span("2026-09-01", "2026-11-30");
    let id = course(&a, "Northway Bank")["id"].clone();
    let one = analysis(&w, json!({"kind": "custom", "span": asked, "account": id}));
    assert_eq!(one["net"], a["net"]);
    assert_eq!(one["accounts"], a["accounts"]);
}

#[test]
fn an_amount_older_than_the_last_day_says_of_which_day_it_is() {
    let w = several();
    let a = autumn(&w);
    assert_eq!(course(&a, "Harbour Bank")["asOf"], Value::Null);
    assert_eq!(course(&a, "Northway Bank")["asOf"], "2026-10-31");
    // A card's later statement takes the days further than the banks'.
    let later = section(
        "Harbour Card",
        "credit_card",
        "XXXX5310",
        "2026-12-01",
        "2026-12-10",
        &[],
    );
    w.add(
        "dec.pdf",
        &common::answer(vec![printed(later, Some(700), Some(450), &[])]),
    );
    let asked = span("2026-09-01", "2026-12-10");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    assert_eq!(shared_days(&a).last().unwrap(), "2026-12-10");
    assert_eq!(course(&a, "Harbour Bank")["asOf"], "2026-11-30");
}

#[test]
fn an_account_with_nothing_known_in_the_period_is_left_out() {
    let w = several();
    let asked = span("2026-09-01", "2026-09-29");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    assert_eq!(listed(&a), ["Harbour Bank"]);
    let asked = span("2027-01-01", "2027-02-01");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    assert_eq!(a["net"], json!([]));
    assert_eq!(a["accounts"], json!([]));
}

#[test]
fn a_long_period_has_every_day_any_course_has() {
    let w = several();
    let asked = span("2026-06-01", "2026-11-30");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    let shared = shared_days(&a);
    assert!(shared.is_sorted(), "{shared:?}");
    for c in accounts(&a) {
        let one = analysis(
            &w,
            json!({"kind": "custom", "span": asked, "account": c["id"]}),
        );
        for day in days(&one) {
            assert!(shared.contains(&day), "{} {day}", c["name"]);
        }
    }
}

#[test]
fn an_account_long_silent_keeps_its_last_amount_though_net_balance_leaves_it_out() {
    let w = several();
    let july = section(
        "Quill Bank",
        "savings",
        "XXXXXXXX3155",
        "2026-07-01",
        "2026-07-31",
        &[],
    );
    w.first(
        "july.pdf",
        &common::answer(vec![printed(july, Some(900), Some(900), &[])]),
    );
    let asked = span("2026-06-01", "2026-11-30");
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    // Out of net it has no amount, so that the banks of any day add up to Net balance.
    let quill = course(&a, "Quill Bank")["amounts"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(quill.last().unwrap(), &Value::Null);
    let last = quill.iter().rfind(|n| !n.is_null());
    assert_eq!(last, Some(&json!(90_000)));
    assert_eq!(course(&a, "Quill Bank")["asOf"], "2026-07-31");
    assert_eq!(course(&a, "Quill Bank")["old"], true);
    assert_eq!(course(&a, "Harbour Bank")["old"], false);
    // A period all of which came after it fell silent has nothing of it.
    let asked = span("2026-10-01", "2026-11-30");
    let later = analysis(&w, json!({"kind": "custom", "span": asked}));
    let names: Vec<_> = later["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["name"])
        .collect();
    assert!(!names.iter().any(|n| *n == "Quill Bank"), "{names:?}");
    // Both of the others, without it.
    assert_eq!(
        a["net"].as_array().unwrap().last().unwrap()["amount"],
        5_750_000
    );
}

#[test]
fn an_account_that_opened_after_the_period_is_not_listed_with_nothing() {
    let w = several();
    let opened = section(
        "Quill Bank",
        "savings",
        "XXXXXXXX3155",
        "2026-12-01",
        "2026-12-20",
        &[],
    );
    w.first(
        "opened.pdf",
        &common::answer(vec![printed(opened, Some(0), Some(0), &[])]),
    );
    let names: Vec<String> = accounts(&autumn(&w))
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    assert!(!names.contains(&"Quill Bank".to_string()), "{names:?}");
}

#[test]
fn cards_that_shared_a_bill_go_by_the_ones_on_the_newest() {
    let w = several();
    let december = section(
        "Harbour Card",
        "credit_card",
        "XXXX5310",
        "2026-12-01",
        "2026-12-20",
        &[],
    );
    w.add(
        "december.pdf",
        &common::answer(vec![printed(december, Some(700), Some(400), &[])]),
    );
    let a = autumn(&w);
    let card = course(&a, "Harbour Card 5310");
    assert_eq!(card["endings"], json!(["5310"]));
    let choices = a["choices"].as_array().unwrap();
    assert!(choices.iter().any(|c| c["name"] == "Harbour Card 5310"));
}

#[test]
fn an_amount_from_shortly_before_the_period_is_still_said() {
    let w = several();
    let asked = span("2026-12-10", "2026-12-20");
    let december = section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        "2026-12-01",
        "2026-12-20",
        &[],
    );
    w.add(
        "december.pdf",
        &common::answer(vec![printed(december, Some(9_500), Some(9_500), &[])]),
    );
    let a = analysis(&w, json!({"kind": "custom", "span": asked}));
    let card = course(&a, "Harbour Card 5310 and Harbour Card 6628");
    assert_eq!(card["asOf"], "2026-11-30");
    assert_eq!(card["old"], false);
}
