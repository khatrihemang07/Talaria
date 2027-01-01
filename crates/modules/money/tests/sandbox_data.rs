//! The invented statements of the Sandbox read as a person's would.

#![cfg(feature = "invented")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::api::dispatch;
use talaria_core::{Caller, Device, Engine, Now, Platform};
use talaria_money::{Clock, Money, Setup};

/// The Sandbox's engine, and Transactions asked through it.
fn sandbox() -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[money]\nenabled = true\n",
    )
    .unwrap();
    let clock = Clock {
        now: Arc::new(|| 1_798_280_400),
        local: Arc::new(|_| "2026-12-26T10:20".into()),
    };
    let device = Device {
        version: "9".into(),
        sandbox: true,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let money = Money::new(Setup::invented(clock));
    let engine = Engine::new(dir.path(), vec![Box::new(money)], device).unwrap();
    (dir, engine)
}

fn ask(engine: &Engine, name: &str, input: Value) -> Value {
    let params = json!({"module": "money", "name": name, "input": input});
    dispatch(engine, &Caller::here(engine), "module_query", params).unwrap()
}

#[test]
fn shops_and_people_are_named_in_full_but_for_a_few() {
    let (_dir, engine) = sandbox();
    let query = |name: &str, input: Value| ask(&engine, name, input);
    let mut names = BTreeSet::new();
    let mut after = Value::Null;
    loop {
        let input = if after.is_null() {
            json!({})
        } else {
            json!({ "after": after })
        };
        let page = query("transactions", input);
        for day in page["days"].as_array().unwrap() {
            for row in day["rows"].as_array().unwrap() {
                names.insert(row["face"]["name"].as_str().unwrap().to_lowercase());
            }
        }
        after = page["next"].clone();
        if after.is_null() {
            break;
        }
    }
    let has = |name: &str| names.contains(&name.to_lowercase());
    for name in &names {
        assert!(!name.contains("pos ") && !name.contains("xxxx "), "{name}");
        assert!(!name.ends_with(" refund"), "{name}");
    }
    for full in [
        "Voltgrid Electricity",
        "Greenbasket Mart",
        "Loomhouse",
        "Rohan Bhandiwad",
        "Priya Nambissan",
        "Sandeep Harolikar",
    ] {
        assert!(has(full), "{full} in {names:?}");
    }
    // A few stay as the bank cut them.
    assert!(has("Karthik Or"), "{names:?}");
    let holdings = query("holdings", Value::Null);
    let statements = holdings["statements"].as_array().unwrap();
    assert!(statements.iter().any(|s| s["about"] == "PhonePe payments"));
}

#[test]
fn balances_show_a_shared_bill_a_loan_an_old_card_and_a_gap() {
    let (_dir, engine) = sandbox();
    let on = |day: &str| ask(&engine, "balances", json!({ "day": day }));
    let names = |line: &Value| -> Vec<String> {
        let accounts = line["accounts"].as_array().unwrap();
        accounts
            .iter()
            .map(|a| a["name"].as_str().unwrap().to_string())
            .collect()
    };
    let b = on("2026-11-30");
    assert_eq!(b["unknown"], json!([]));
    assert_eq!(b["behind"], json!([]));
    assert_eq!(b["cards"].as_array().unwrap().len(), 1);
    let cards = &b["cards"][0];
    let members = |key: &str| -> Vec<&str> {
        let all = cards[key].as_array().unwrap().iter();
        all.map(|a| a["name"].as_str().unwrap()).collect()
    };
    assert_eq!(cards["name"], "Harbour Credit Cards");
    assert_eq!(
        members("accounts"),
        [
            "Harbour Card",
            "Harbour Rewards Card",
            "Harbour Travel Card"
        ]
    );
    assert_eq!(members("older"), ["Harbour Platinum Card"]);
    for account in cards["accounts"].as_array().unwrap() {
        assert_eq!(account["gap"], Value::Null, "{account}");
    }
    assert_eq!(cards["lines"].as_array().unwrap().len(), 2);
    assert_eq!(
        names(&cards["lines"][0]),
        ["Harbour Card", "Harbour Travel Card"]
    );
    // November's own rows: ₹1,800 and ₹450.
    assert_eq!(cards["lines"][1]["balance"]["amount"], 225_000);
    let shared = cards["lines"][0]["balance"]["amount"].as_i64().unwrap();
    assert_eq!(cards["balance"]["amount"], shared + 225_000);
    assert_eq!(b["old"][0]["name"], "Cedar Card");
    assert_eq!(b["old"][0]["balance"]["amount"], 64_000);
    assert_eq!(b["loans"][0]["name"], "Northway Loan");
    assert_eq!(b["loans"][0]["balance"]["amount"], 133_415_000);
    for day in (1..=11).map(|m| format!("2026-{m:02}-28")) {
        for line in on(&day)["bank"].as_array().unwrap() {
            assert!(
                line["balance"]["amount"].as_i64().unwrap() > 0,
                "{day}: {line}"
            );
        }
    }
    assert_eq!(on("2026-08-20")["loans"][0]["asOf"], "2026-07-31");
}

#[test]
fn categories_have_subcategories_to_show_and_some_payees_are_unplaced() {
    let (_dir, engine) = sandbox();
    let year = json!({"kind": "custom", "span": {"from": "2026-01-01", "to": "2026-11-30"}});
    let analysis = ask(&engine, "analysis", year);
    let subs: usize = analysis["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["subcategories"].as_array().unwrap().len())
        .sum();
    assert!(subs >= 12, "{subs}");
    let who = ask(&engine, "who", Value::Null);
    assert!(who["names"].as_array().unwrap().len() > 10);
}

/// Adds a file in the Sandbox and waits until it is dealt with.
fn add(engine: &Engine, name: &str) {
    let part = json!({"module": "money", "name": "add_file", "input": {
        "upload": "u1", "name": name, "part": 0, "parts": 1,
        "data": STANDARD.encode("a file"),
    }});
    dispatch(engine, &Caller::here(engine), "module_act", part).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let reading = ask(engine, "overview", json!({}))["reading"].clone();
        if reading["now"].is_null() && reading["waiting"] == 0 {
            break;
        }
        assert!(Instant::now() < end, "still reading");
        thread::sleep(Duration::from_millis(5));
    }
}

/// ICICI's date-range layout, which prints the payee last, can be tried in the Sandbox.
#[test]
fn a_statement_with_names_at_the_end_is_counted_and_read_by_name() {
    let (_dir, engine) = sandbox();
    add(&engine, "harbour-bank-name-at-the-end.pdf");
    let list = ask(&engine, "transactions", json!({}));
    let rows: Vec<&Value> = list["days"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["rows"].as_array().unwrap())
        .collect();
    // Each by its amount, which no other row here has.
    for (rupees, name, category) in [
        (1_111, "Orla Fenwick", "people"),
        (2_222, "Tarun Velk", "people"),
        (333, "Greenbasket Mart", "food.groceries"),
        (444, "Quill Books", "unsorted"),
        (555, "Corner Bakery", "food.eating_out"),
        (666, "UPI payment", "people"),
    ] {
        let row = rows
            .iter()
            .find(|r| r["amount"] == rupees * 100)
            .unwrap_or_else(|| panic!("no row of {rupees}"));
        assert_eq!(row["face"]["name"], name);
        assert_eq!(row["category"], category, "{name}");
        assert_eq!(row["account"], "Harbour Bank", "{name}");
    }
}

#[test]
fn a_purchase_on_instalments_can_be_seen() {
    let (_dir, engine) = sandbox();
    let found = |words: &str| -> Vec<Value> {
        let list = ask(&engine, "transactions", json!({ "search": words }));
        let days = list["days"].as_array().unwrap();
        days.iter()
            .flat_map(|d| d["rows"].as_array().unwrap().clone())
            .collect()
    };
    let parts = found("instalment");
    assert_eq!(parts.len(), 3);
    for row in &parts {
        assert_eq!(row["face"]["name"], "Gadget Yard");
        assert_eq!(row["category"], "shopping");
    }
    let one = ask(&engine, "transaction", json!({"id": parts[0]["id"]}));
    assert_eq!(one["plan"]["purchase"]["amount"], 3_600_000);
}

#[test]
fn a_payment_apps_rows_show_after_the_statements_and_on_a_day_they_miss() {
    let (_dir, engine) = sandbox();
    let told = |words: &str| -> Vec<(String, String)> {
        let list = ask(&engine, "transactions", json!({ "search": words }));
        let days = list["days"].as_array().unwrap();
        days.iter()
            .flat_map(|d| d["rows"].as_array().unwrap().clone())
            .map(|row| {
                let one = ask(&engine, "transaction", json!({"id": row["id"]}));
                let date = row["date"].as_str().unwrap().to_string();
                (date, one["told"].as_str().unwrap().to_string())
            })
            .filter(|(date, _)| date >= &"2026-11".to_string())
            .collect()
    };
    let said = |date: &str, told: &str| (date.to_string(), told.to_string());
    assert!(told("farida flowers").contains(&said("2026-11-09", "app_alone")));
    assert!(told("chai adda").contains(&said("2026-12-22", "app_so_far")));
    assert_eq!(
        ask(&engine, "overview", json!({}))["stops"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

/// The waiting payment is not in a fresh Sandbox: a file of its own brings it.
#[test]
fn a_file_of_card_bills_brings_a_payment_waiting_for_the_cards() {
    let (_dir, engine) = sandbox();
    let waiting = || -> Vec<Value> {
        let list = ask(&engine, "transactions", json!({}));
        let days = list["days"].as_array().unwrap();
        days.iter()
            .flat_map(|d| d["rows"].as_array().unwrap().clone())
            .filter(|r| !r["waiting"].is_null())
            .collect()
    };
    let december = || ask(&engine, "analysis", json!({}));
    // The amount of the line that has this account.
    let held = |group: &str, name: &str, day: &str| -> i64 {
        let balances = ask(&engine, "balances", json!({ "day": day }));
        let rows = balances[group].as_array().unwrap().iter();
        let mut lines = rows.flat_map(|r| r["lines"].as_array().unwrap());
        let has = |line: &&Value| {
            let accounts = line["accounts"].as_array().unwrap();
            accounts.iter().any(|a| a["name"] == name)
        };
        lines.find(has).unwrap()["balance"]["amount"]
            .as_i64()
            .unwrap()
    };
    assert_eq!(waiting(), Vec::<Value>::new());
    assert_eq!(december()["cover"], "Card statements go up to 18 December");
    let spent = december()["total"]["spent"].clone();
    let owed = held("cards", "Harbour Card", "2026-12-18");
    let bank = held("bank", "Harbour Bank", "2026-11-30");

    add(&engine, "card-bills.pdf");

    let rows = waiting();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["date"], "2026-12-19");
    assert_eq!(rows[0]["face"]["name"], "Card bills, 2 cards");
    assert_eq!(rows[0]["amount"], 900_000);
    assert_eq!(rows[0]["waiting"], 400_000);
    let one = ask(&engine, "transaction", json!({"id": rows[0]["id"]}));
    let paid: Vec<(&str, &str, i64)> = one["cardsPaid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let text = |key: &str| c[key].as_str().unwrap();
            (text("card"), text("date"), c["amount"].as_i64().unwrap())
        })
        .collect();
    assert_eq!(
        paid,
        [
            ("Harbour Card", "2026-12-18", 300_000),
            ("Harbour Travel Card", "2026-12-18", 200_000),
        ]
    );
    assert_eq!(december()["total"]["spent"], spent);
    assert_eq!(held("cards", "Harbour Card", "2026-12-19"), owed - 500_000);
    // Less what the locked statement's first half of December holds, and the payment.
    let after = bank - 716_400 - 900_000;
    assert_eq!(held("bank", "Harbour Bank", "2026-12-19"), after);
}

/// A label with no digits that no statement leads to: answered as new, it is an account that
/// only the app tells of.
#[test]
fn an_apps_label_that_leads_to_no_account_asks_and_can_be_a_new_one() {
    let (_dir, engine) = sandbox();
    let stops = ask(&engine, "overview", json!({}))["stops"].clone();
    let lantern = stops
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["detail"].as_str().unwrap().starts_with("phonepe-lantern"))
        .expect("its stop");
    let stop = ask(&engine, "stop", json!({"id": lantern["id"]}));
    assert_eq!(stop["accounts"][0]["app"], "LANTERN R");
    let account = &stop["accounts"][0];
    let input = json!({"id": lantern["id"], "accounts": [
        {"id": account["id"], "name": account["name"], "kind": account["kind"]}]});
    let params = json!({"module": "money", "name": "accept_account", "input": input});
    dispatch(&engine, &Caller::here(&engine), "module_act", params).unwrap();
    let list = ask(&engine, "transactions", json!({"search": "lantern"}));
    let rows: Vec<&Value> = list["days"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["rows"].as_array().unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    let one = ask(&engine, "transaction", json!({"id": rows[0]["id"]}));
    assert_eq!(one["told"], "app_so_far");
    assert!(one["time"].is_string());
}

/// A payment at a month's end and one of the same amount at the same shop two days on are two,
/// so that each bill adds up.
#[test]
fn two_payments_across_a_months_end_are_two() {
    let (_dir, engine) = sandbox();
    let list = ask(&engine, "transactions", json!({"search": "748"}));
    let dates: Vec<&str> = list["days"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["rows"].as_array().unwrap())
        // One of June is another.
        .filter(|r| r["amount"] == 74_800 && r["date"].as_str().unwrap() > "2026-07")
        .map(|r| r["date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-09-02", "2026-08-31"]);
}
