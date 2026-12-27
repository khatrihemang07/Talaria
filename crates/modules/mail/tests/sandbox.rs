//! The Sandbox's invented mailbox shows what the approved prototype shows.
#![cfg(feature = "invented")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::{BTreeSet, HashMap};

use common::*;
use serde_json::{Value, json};

fn world() -> World {
    let mut world = World::new(Vec::new());
    world.invented = true;
    world.start();
    world
}

/// Every row of every folder, with its section.
fn rows(world: &World) -> Vec<(String, Value)> {
    let overview = world.query("overview", Value::Null);
    let mut out = Vec::new();
    for folder in overview["folders"].as_array().unwrap() {
        let view = world.query("folder", json!({"id": folder["id"]}));
        for section in view["sections"].as_array().unwrap() {
            for item in section["items"].as_array().unwrap() {
                out.push((section["id"].as_str().unwrap().to_string(), item.clone()));
            }
        }
    }
    out
}

fn of<'a>(rows: &'a [(String, Value)], section: &str) -> Vec<&'a Value> {
    rows.iter()
        .filter(|(s, _)| s == section)
        .map(|(_, i)| i)
        .collect()
}

#[test]
fn the_invented_mailbox_is_sorted() {
    let world = world();
    let overview = world.query("overview", Value::Null);
    assert_eq!(overview["sorting"]["on"], true);
    assert_eq!(overview["sorting"]["left"], 0, "every mail has its record");
    let folders = overview["folders"].as_array().unwrap();
    assert!(
        folders.iter().all(|f| f["count"].as_u64() > Some(0)),
        "{folders:?}"
    );
    let inbox = world.query("inbox", Value::Null);
    assert!(inbox["needs"].as_array().unwrap().len() >= 8);
    let unsure = inbox["unsure"].as_array().unwrap();
    assert!(unsure.iter().any(|i| i["id"] == "t-unsure"), "{unsure:?}");
    assert!(unsure.len() <= 3, "{unsure:?}");

    let rows = rows(&world);
    let order = of(&rows, "shopping/arriving")[0];
    assert_eq!(order["count"], 4);
    assert_eq!(order["big"]["over"], "Arrives", "{order}");
    assert_eq!(order["big"]["big"], "Tomorrow, 10:00 to 14:00");
    assert!(order["facts"].to_string().contains("5521"), "{order}");
    assert_eq!(of(&rows, "shopping/delivered")[0]["state"], "delivered");
    assert!(!of(&rows, "shopping/returns").is_empty());

    let states: BTreeSet<&str> = of(&rows, "jobs/applications")
        .iter()
        .chain(&of(&rows, "jobs/to-do"))
        .filter(|i| i["thing"].is_string())
        .map(|i| i["state"].as_str().unwrap())
        .collect();
    assert!(states.len() >= 5, "{states:?}");

    let payments = of(&rows, "banking/payments");
    assert!(payments.len() >= 5);
    for payment in payments {
        assert!(payment["amount"].is_string(), "{payment}");
        assert_eq!(payment["direction"], "out", "{payment}");
    }
    let codes = of(&rows, "accounts/codes");
    let good: Vec<&Value> = codes
        .iter()
        .filter(|c| c["code"].is_string())
        .copied()
        .collect();
    assert_eq!(good.len(), 1, "one code is fresh: {codes:?}");
    assert_eq!(good[0]["code"], "482913");
    for section in [
        "banking/to-pay",
        "banking/offers",
        "jobs/junk",
        "travel/coming",
    ] {
        assert!(!of(&rows, section).is_empty(), "{section}");
    }
    assert!(
        of(&rows, "people")
            .iter()
            .any(|i| i["count"] == 6 && i["person"] == true)
    );
}

#[test]
fn what_is_shown_has_its_summary_questions_and_icons() {
    let world = world();
    let talk = world.conversation("t-kg-test")["record"].clone();
    assert_eq!(talk["questions"].as_array().unwrap().len(), 3, "{talk}");
    assert!(talk["summary"].as_str().unwrap().len() > 20);
    let needs = world.query("inbox", Value::Null)["needs"].clone();
    for item in needs.as_array().unwrap() {
        if item["domain"] == "kestrelgrid.example" {
            assert_eq!(item["big"]["big"], "Tue 29 Dec, 18:00", "{item}");
        }
    }
    let icon = world.query("icon", json!({"domain": "kestrelgrid.example"}));
    assert!(
        icon["picture"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    assert_eq!(
        world.query("sorting", Value::Null)["kept"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn the_mailbox_is_as_full_as_a_real_one_and_repeats_no_line() {
    let world = world();
    let mut before = Value::Null;
    let (mut all, mut today) = (Vec::new(), 0);
    loop {
        let page = world.query("list", json!({"filter": "all", "before": before}));
        all.extend(page["rows"].as_array().unwrap().clone());
        before = page["next"].clone();
        if before.is_null() {
            break;
        }
    }
    let mut lines: HashMap<String, usize> = HashMap::new();
    for row in &all {
        today += usize::from(row["at"].as_str().unwrap().starts_with("2026-12-26"));
        for key in ["subject", "snippet"] {
            *lines.entry(row[key].to_string()).or_default() += 1;
        }
    }
    assert!((140..=175).contains(&all.len()), "{}", all.len());
    assert!((35..=55).contains(&today), "{today}");
    let often: Vec<_> = lines.iter().filter(|(_, n)| **n >= 20).collect();
    assert_eq!(often, Vec::new());
}
