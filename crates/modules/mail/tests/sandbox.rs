//! The Sandbox's invented mailbox shows folders, needs and things.
#![cfg(feature = "invented")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};

#[test]
fn the_invented_mailbox_is_sorted() {
    let mut world = World::new(Vec::new());
    world.invented = true;
    world.start();
    let overview = world.query("overview", Value::Null);
    assert_eq!(overview["sorting"]["on"], true);
    let folders = overview["folders"].as_array().unwrap();
    assert!(
        folders.iter().all(|f| f["count"].as_u64() > Some(0)),
        "{folders:?}"
    );
    let inbox = world.query("inbox", Value::Null);
    assert!(inbox["needs"].as_array().unwrap().len() >= 4);
    assert!(
        inbox["unsure"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["id"] == "t-unsure")
    );
    let shopping = world.query("folder", json!({"id": "shopping"}));
    assert_eq!(shopping["sections"][0]["items"][0]["count"], 2);
    assert_eq!(shopping["sections"][1]["items"][0]["state"], "delivered");
    let accounts = world.query("folder", json!({"id": "accounts"}));
    assert_eq!(accounts["sections"][1]["items"][0]["code"], "482913");
}
