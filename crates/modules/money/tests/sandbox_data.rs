//! The invented statements of the Sandbox read as a person's would.

#![cfg(feature = "invented")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use talaria_core::api::dispatch;
use talaria_core::{Caller, Device, Engine, Now, Platform};
use talaria_money::{Clock, Money, Setup};

#[test]
fn shops_and_people_are_named_in_full_but_for_a_few() {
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
    let query = |name: &str, input: Value| {
        let params = json!({"module": "money", "name": name, "input": input});
        dispatch(&engine, &Caller::here(&engine), "module_query", params).unwrap()
    };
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
    assert!(statements.iter().any(|s| s["about"] == "PhonePe names"));
}
