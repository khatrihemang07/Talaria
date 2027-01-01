//! One account or group: money in and out of it alone, what repeats, its lowest balances and
//! its bills.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::cards::{MAIN, SECOND, billed};
use common::{Line, World, answer, printed, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

const THIRD: &str = "XXXX9001";

fn page(w: &World, input: Value) -> Value {
    w.query("account", input)
}

fn span(from: &str, to: &str) -> Value {
    json!({"from": from, "to": to})
}

/// The id of the account or group of this name.
fn id(w: &World, name: &str) -> Value {
    let overview = w.overview();
    ["accounts", "groups"]
        .iter()
        .flat_map(|list| overview[list].as_array().unwrap().clone())
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {overview}"))["id"]
        .clone()
}

fn amount(of: &Value) -> i64 {
    of.as_i64().unwrap()
}

/// In, out, own in and own out of a month.
fn month(page: &Value, month: &str) -> (i64, i64, i64, i64) {
    let months = page["months"].as_array().unwrap();
    let one = months.iter().find(|m| m["month"] == month);
    let one = one.unwrap_or_else(|| panic!("no month {month}: {months:?}"));
    (
        amount(&one["moneyIn"]),
        amount(&one["moneyOut"]),
        amount(&one["ownIn"]),
        amount(&one["ownOut"]),
    )
}

const TO_SAVINGS: &str = "IMPS/500000000001/TO OWN ACCOUNT";
const CARD_BILL: &str = "BILLPAY DR-HARBOUR CREDIT CARD";

/// Harbour savings 7788 from June to November, with a salary and a rent each month, ₹10,000
/// moved to Harbour savings 2041 in November and a card bill of ₹3,000 paid then.
fn bank() -> World {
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
        let (first, fifth, last) = (day("01"), day("03"), day(end));
        let (pay, rent) = (format!("71000000{n}001"), format!("71000000{n}002"));
        let (moved, bill) = (day("12"), day("20"));
        let mut lines: Vec<Line> = vec![
            (&first, "NEFT-AB00001-LUMEN SYSTEMS PAY", 50_000, &pay),
            (&fifth, "POS 412345/ZORBA LANDLORD", -20_000, &rent),
        ];
        let mut closing = opening + 30_000;
        if n == 5 {
            lines.push((&moved, TO_SAVINGS, -10_000, "500000000001"));
            lines.push((&bill, CARD_BILL, -3000, "88"));
            closing -= 13_000;
        }
        let main = section(
            "Harbour Bank",
            "savings",
            "XXXXXXXX7788",
            &first,
            &last,
            &lines,
        );
        let mut sections = vec![printed(main, Some(opening), Some(closing), &[])];
        if n == 5 {
            let received = [(moved.as_str(), TO_SAVINGS, 10_000, "500000000001")];
            let other = section(
                "Harbour Bank",
                "savings",
                "XXXXXXXX2041",
                &first,
                &last,
                &received,
            );
            sections.push(printed(other, Some(5000), Some(15_000), &[]));
        }
        if n == 0 || n == 5 {
            w.first(&format!("{month}.pdf"), &answer(sections));
        } else {
            w.add(&format!("{month}.pdf"), &answer(sections));
        }
        opening = closing;
    }
    let receipt = [("2026-11-20", "PAYMENT RECEIVED - THANK YOU", 3000, "")];
    let days = ("2026-11-01", "2026-11-30");
    w.first(
        "card.pdf",
        &answer(vec![billed(MAIN, days, (3000, 0), &receipt)]),
    );
    w
}

fn names(w: &World, kind: &str) -> Vec<String> {
    w.overview()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == kind)
        .map(|a| a["name"].as_str().unwrap().to_string())
        .collect()
}

fn savings(w: &World, ending: &str) -> Value {
    let name = names(w, "bank").into_iter().find(|n| n.ends_with(ending));
    id(w, &name.unwrap_or_else(|| "Harbour Bank".into()))
}

/// Money out less refunds, of the rows `transactions` lists for an account in a month.
fn listed_out(w: &World, account: &Value, from: &str, to: &str) -> i64 {
    let list = w.list(json!({"account": account, "from": from, "to": to}));
    let days = list["days"].as_array().unwrap();
    days.iter()
        .flat_map(|d| d["rows"].as_array().unwrap())
        .filter(|r| r["way"] == "out")
        .map(|r| amount(&r["amount"]))
        .sum()
}

#[test]
fn money_in_and_out_of_one_account() {
    let w = bank();
    let main = savings(&w, "7788");
    let a = page(&w, json!({ "id": main }));
    assert_eq!(a["kind"], "twelve");
    assert_eq!(a["span"], span("2025-12-01", "2026-12-26"));
    assert_eq!(a["today"], "2026-12-26");
    assert_eq!(a["holding"]["group"], false);
    assert_eq!(a["within"]["accounts"].as_array().unwrap().len(), 2);
    assert_eq!(a["sharedWith"], json!([]));
    // June is the first with anything; December is not in.
    let months = a["months"].as_array().unwrap();
    assert_eq!(months[0]["month"], "2026-06");
    assert_eq!(months.len(), 7);
    assert_eq!(months[6]["part"], true);
    assert_eq!(month(&a, "2026-10"), (5_000_000, 2_000_000, 0, 0));
    // What goes to another of the user's accounts, the card bill too, is no money out.
    assert_eq!(month(&a, "2026-11"), (5_000_000, 2_000_000, 0, 1_300_000));
    for (m, from, to) in [
        ("2026-10", "2026-10-01", "2026-10-31"),
        ("2026-11", "2026-11-01", "2026-11-30"),
    ] {
        assert_eq!(month(&a, m).1, listed_out(&w, &main, from, to), "{m}");
    }
    assert_eq!(
        a["average"],
        json!({"moneyIn": 5_000_000, "moneyOut": 2_000_000, "ownIn": 0, "ownOut": 216_667})
    );
    assert_eq!(a["categories"].as_array().unwrap().len(), 1);
    assert_eq!(a["categories"][0]["amount"], 12_000_000);
    assert_eq!(a["payees"][0]["amount"], 12_000_000);
    assert_eq!(a["bills"], json!([]));
}

#[test]
fn a_transfer_inside_a_group_is_nothing() {
    let w = bank();
    let group = id(&w, "Harbour Accounts");
    let a = page(&w, json!({ "id": group }));
    assert_eq!(a["holding"]["group"], true);
    assert_eq!(a["within"], Value::Null);
    // The card bill alone leaves the group.
    assert_eq!(month(&a, "2026-11"), (5_000_000, 2_000_000, 0, 300_000));
    let other = savings(&w, "2041");
    let a = page(&w, json!({ "id": other }));
    assert_eq!(month(&a, "2026-11"), (0, 0, 1_000_000, 0));
}

#[test]
fn what_repeats_goes_both_ways() {
    let w = bank();
    let a = page(&w, json!({ "id": savings(&w, "7788") }));
    let repeats: Vec<(bool, i64, &str, bool)> = a["repeats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["incoming"].as_bool().unwrap(),
                amount(&r["amount"]),
                r["day"].as_str().unwrap(),
                r["seen"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        repeats,
        [
            (true, 5_000_000, "Around the 1st", false),
            (false, 2_000_000, "Around the 3rd", false),
        ]
    );
}

#[test]
fn the_lowest_close_of_each_month_newest_first() {
    let w = bank();
    let a = page(&w, json!({ "id": savings(&w, "7788") }));
    let lowest = a["lowest"].as_array().unwrap();
    assert_eq!(lowest.len(), 6);
    // November closed at ₹2,67,000 after the bill on the 20th; the 1st was ₹3,00,000.
    assert_eq!(
        lowest[0],
        json!({"month": "2026-11", "day": "2026-11-20", "amount": 26_700_000, "estimated": false})
    );
    // June opened with ₹1,00,000 and was lowest once the rent had gone.
    assert_eq!(
        lowest[5],
        json!({"month": "2026-06", "day": "2026-06-03", "amount": 13_000_000, "estimated": false})
    );
}

#[test]
fn a_page_has_its_periods_and_arrows() {
    let mut w = bank();
    let main = savings(&w, "7788");
    w.today("2027-01-01");
    let a = page(&w, json!({"id": main, "kind": "three"}));
    assert_eq!(a["span"], span("2026-10-01", "2027-01-01"));
    assert_eq!(a["earlier"], span("2026-07-01", "2026-09-30"));
    assert_eq!(a["later"], Value::Null);
    w.today("2027-01-31");
    let a = page(&w, json!({"id": main, "kind": "all"}));
    assert_eq!(a["span"], span("2026-06-01", "2027-01-31"));
    assert_eq!((&a["earlier"], &a["later"]), (&Value::Null, &Value::Null));
    assert_eq!(a["months"].as_array().unwrap().len(), 8);
}

fn card_world(files: &[(&str, Vec<Value>)]) -> World {
    let w = World::new();
    for (name, sections) in files {
        w.first(name, &answer(sections.clone()));
    }
    w
}

/// Two cards on one bill of ₹900 and a third on its own of ₹400, all of November. The first of
/// the two spent ₹600 and the other ₹300.
fn two_bills() -> World {
    let days = ("2026-11-01", "2026-11-30");
    let row = |date, shop, rupees, reference| vec![(date, shop, rupees, reference)];
    let shared = vec![
        billed(
            MAIN,
            days,
            (0, 900),
            &row("2026-11-05", "QUILL GROCERS", -600, "1"),
        ),
        billed(
            SECOND,
            days,
            (0, 900),
            &row("2026-11-06", "MARLIN BOOKS", -300, "2"),
        ),
    ];
    let own = vec![billed(
        THIRD,
        days,
        (0, 400),
        &row("2026-11-07", "ZORBA TRADERS", -400, "3"),
    )];
    card_world(&[("shared.pdf", shared), ("own.pdf", own)])
}

#[test]
fn a_group_owes_each_of_its_bills_once() {
    let w = two_bills();
    let a = page(&w, json!({ "id": id(&w, "Harbour Credit Cards") }));
    assert_eq!(a["holding"]["balance"]["amount"], 130_000);
    assert_eq!(a["holding"]["lines"].as_array().unwrap().len(), 2);
    let bills: Vec<i64> = a["bills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| amount(&b["amount"]))
        .collect();
    assert_eq!(bills.iter().sum::<i64>(), 130_000);
    assert_eq!(a["lowest"], json!([]));
    assert_eq!(month(&a, "2026-11").1, 130_000);
}

#[test]
fn a_card_on_a_shared_bill_says_the_whole_bill_and_its_own_spending() {
    let w = two_bills();
    let name = names(&w, "card")
        .into_iter()
        .find(|n| n.ends_with("5310"))
        .unwrap();
    let other = names(&w, "card")
        .into_iter()
        .find(|n| n.ends_with("6628"))
        .unwrap();
    let a = page(&w, json!({ "id": id(&w, &name) }));
    assert_eq!(a["holding"]["balance"]["amount"], 90_000);
    assert_eq!(a["sharedWith"], json!([other]));
    assert_eq!(month(&a, "2026-11"), (0, 60_000, 0, 0));
    assert_eq!(a["categories"][0]["amount"], 60_000);
    assert_eq!(a["payees"].as_array().unwrap().len(), 1);
    assert_eq!(a["bills"][0]["amount"], 90_000);
    assert_eq!(a["bills"][0]["cards"].as_array().unwrap().len(), 2);
}

#[test]
fn a_bill_paid_in_two_parts_is_paid_on_the_second_day() {
    let october = ("2026-10-01", "2026-10-31");
    let november = ("2026-11-01", "2026-11-30");
    let receipts: &[Line] = &[
        ("2026-11-05", "PAYMENT RECEIVED - THANK YOU", 1000, ""),
        ("2026-11-12", "PAYMENT RECEIVED BBPS", 3000, ""),
    ];
    let w = card_world(&[("oct.pdf", vec![billed(MAIN, october, (0, 4000), &[])])]);
    w.add(
        "nov.pdf",
        &answer(vec![billed(MAIN, november, (4000, 0), receipts)]),
    );
    let name = names(&w, "card").remove(0);
    let a = page(&w, json!({ "id": id(&w, &name) }));
    let bills = a["bills"].as_array().unwrap();
    assert_eq!(bills[1]["day"], "2026-10-31");
    assert_eq!(bills[1]["paid"], 400_000);
    assert_eq!(bills[1]["paidOn"], "2026-11-12");
    assert_eq!(month(&a, "2026-11"), (0, 0, 400_000, 0));
}

#[test]
fn an_account_that_is_not_here_is_not_found() {
    let w = World::new();
    for id in ["a99", "gnothing"] {
        let refused = w
            .call(
                "module_query",
                json!({"module": "money", "name": "account", "input": {"id": id}}),
            )
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::NotFound, "{id}");
    }
}

#[test]
fn a_year_on_1_january_keeps_all_thirteen_months() {
    let rent = |month: &str| {
        let date = format!("{month}-05");
        let line = [(date.as_str(), "POS 412345/ZORBA LANDLORD", -100, month)];
        common::harbour(&format!("{month}-01"), &format!("{month}-28"), &line)
    };
    let mut w = World::new();
    w.first("2025-11.pdf", &rent("2025-11"));
    w.add("2026-01.pdf", &rent("2026-01"));
    w.add("2026-12.pdf", &rent("2026-12"));
    w.today("2027-01-01");
    let main = id(&w, &names(&w, "bank").remove(0));
    for kind in ["twelve", "all"] {
        let a = page(&w, json!({"id": main, "kind": kind}));
        let months = a["months"].as_array().unwrap();
        assert_eq!(months.len(), 13, "{kind}");
        assert_eq!(months[0]["month"], "2026-01", "{kind}");
        assert_eq!(months[0]["moneyOut"], 10_000, "{kind}");
    }
}

#[test]
fn a_group_with_two_bills_a_month_has_a_year_of_them() {
    let month = |number: u32| {
        let from = format!("2026-{number:02}-01");
        let to = format!("2026-{number:02}-28");
        answer(vec![
            billed(MAIN, (&from, &to), (0, 100), &[]),
            billed(THIRD, (&from, &to), (0, 200), &[]),
        ])
    };
    let mut w = World::new();
    w.first("01.pdf", &month(1));
    for number in 2..=12 {
        w.add(&format!("{number:02}.pdf"), &month(number));
    }
    w.today("2027-01-01");
    let a = page(&w, json!({ "id": id(&w, "Harbour Credit Cards") }));
    assert_eq!(a["bills"].as_array().unwrap().len(), 24);
}

#[test]
fn what_does_not_count_as_spent_is_no_money_out() {
    let month_of_it = [
        ("2026-11-03", "POS 412345/ZORBA LANDLORD", -200, "1"),
        ("2026-11-18", "POS 412345/MARLIN LENDERS", -100, "2"),
    ];
    let w = World::new();
    w.first(
        "nov.pdf",
        &common::harbour("2026-11-01", "2026-11-30", &month_of_it),
    );
    let main = id(&w, &names(&w, "bank").remove(0));
    w.act(
        "category_save",
        json!({"id": "loans", "new": false, "name": "Loans", "colour": "red",
            "icon": "bank", "counts": false}),
    );
    let lender = w.row("lenders")["id"].clone();
    w.act(
        "categorise",
        json!({"ids": [lender], "category": "loans", "payee": true}),
    );
    let a = page(&w, json!({ "id": main }));
    assert_eq!(month(&a, "2026-11").1, 20_000);
    let list = w.list(json!({ "account": main }));
    assert_eq!(list["months"][0]["spent"], 20_000);
    assert_eq!(a["categories"][0]["amount"], 20_000);
}
