//! Nothing in Gmail's inbox is ever out of sight.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;

use common::*;
use serde_json::{Value, json};

const FROM: &str = "Quill Bank <alerts@quillbank.example>";

/// Numbers from a seed, the same on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) % n
    }
}

fn ids(items: &Value) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().into())
        .collect()
}

/// Every page of a list by place.
fn listed(world: &World, place: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut before = Value::Null;
    loop {
        let page = world.query("list", json!({"place": place, "before": before}));
        out.extend(ids(&page["items"]));
        before = page["next"].clone();
        if before.is_null() {
            return out;
        }
    }
}

/// What can be reached from the inbox, by conversation or thing.
fn reached(world: &World) -> BTreeSet<String> {
    let inbox = world.query("inbox", Value::Null);
    let mut out: BTreeSet<String> = ids(&inbox["needs"]).into_iter().collect();
    for place in ["waiting", "unsorted", "unsure"] {
        out.extend(listed(world, place));
    }
    out.extend(ids(&inbox["unsure"]));
    let overview = world.query("overview", Value::Null);
    let mut hidden = 0;
    for folder in overview["folders"].as_array().unwrap() {
        let view = world.query("folder", json!({"id": folder["id"]}));
        for section in view["sections"].as_array().unwrap() {
            out.extend(ids(&section["items"]));
        }
        let sections = folder["sections"].as_array().unwrap();
        hidden += u64::from(folder["hidden"] == true && folder["count"] != 0);
        hidden += sections
            .iter()
            .filter(|s| s["hidden"] == true && s["count"] != 0)
            .count() as u64;
    }
    assert_eq!(inbox["hidden"], hidden);
    out
}

fn check(world: &World, total: u32, seed: u64, step: &str) {
    let out = reached(world);
    for n in 1..=total {
        let id = format!("t{n}");
        let talk = world.try_call(
            "module_query",
            json!({"module": "mail", "name": "conversation", "input": {"id": id}}),
        );
        let in_inbox = world
            .google()
            .labels_of(&format!("m{n}"))
            .contains(&"INBOX".into());
        let Ok(talk) = talk else {
            continue;
        };
        let thing = talk["thing"]["id"].as_str().unwrap_or_default().to_string();
        assert!(
            !in_inbox || out.contains(&id) || out.contains(&thing),
            "seed {seed}, after {step}: {id} is out of sight: {}",
            talk["record"]
        );
    }
}

/// Places, archives, hides and turns things on and off at random.
#[test]
fn every_conversation_in_gmails_inbox_can_be_reached() {
    const TOTAL: u32 = 30;
    for seed in 0..6 {
        let mut random = Random(seed + 1);
        let messages = (1..=TOTAL)
            .map(|n| {
                Message::new(
                    &format!("m{n}"),
                    &format!("t{n}"),
                    FROM,
                    &format!("Note {n}"),
                    "Hi.",
                )
                .ago(i64::from(n) * 600)
            })
            .collect();
        let world = World::connected(messages);
        check(&world, TOTAL, seed, "connecting");
        world.act("sorting_on", Value::Null);
        for turn in 0..40 {
            let id = format!("t{}", 1 + random.below(u64::from(TOTAL)));
            let section = [
                "people",
                "reading",
                "banking/to-pay",
                "banking/payments",
                "shopping/arriving",
                "jobs/alerts",
                "accounts/notices",
            ][usize::try_from(random.below(7)).unwrap()];
            let folder = [
                "people",
                "reading",
                "banking/to-pay",
                "jobs/alerts",
                "banking",
            ][usize::try_from(random.below(5)).unwrap()];
            let (name, input) = match random.below(10) {
                0 | 1 => (
                    "test_place",
                    json!({"id": id, "reading": {"section": section}}),
                ),
                2 => ("test_place", json!({"id": id, "reading": {}})),
                3 => (
                    "test_place",
                    json!({"id": id, "reading": {"section": section, "need":
                        {"why": "job", "say": "Do it", "by": "2026-12-30"},
                        "thing": {"kind": "order", "key": format!("K{}", random.below(3)),
                            "title": "One"}}}),
                ),
                4 => ("archive", json!({"ids": [id]})),
                5 => ("to_inbox", json!({"ids": [id]})),
                6 => ("done", json!({"ids": [id]})),
                7 => (
                    "folder_hide",
                    json!({"id": folder, "on": random.below(2) == 0}),
                ),
                8 => ("sorting_start", Value::Null),
                _ => (
                    "move",
                    json!({"ids": [id], "section": section, "only": true}),
                ),
            };
            // Some are refused, such as what is not there.
            let _ = world.try_act(name, input);
            if turn % 10 == 9 {
                check(&world, TOTAL, seed, name);
            }
        }
        check(&world, TOTAL, seed, "everything");
    }
}

#[test]
fn what_waits_is_listed_whole_however_old_it_is() {
    let messages = (1..=120)
        .map(|n| {
            Message::new(
                &format!("m{n}"),
                &format!("t{n}"),
                FROM,
                &format!("Note {n}"),
                "Hi.",
            )
            .ago(i64::from(n) * 300)
        })
        .collect();
    let mut world = World::new(messages);
    world.google().page = 100;
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    let count = |world: &World, key: &str, list: &str| {
        let inbox = world.query("inbox", Value::Null);
        (inbox[key].as_u64().unwrap(), ids(&inbox[list]).len())
    };
    // No AI: unsorted.
    assert_eq!(count(&world, "unsorted", "unsortedYet"), (120, 20));
    assert_eq!(count(&world, "waiting", "unreadYet"), (0, 0));
    assert_eq!(listed(&world, "unsorted").len(), 120);
    // Reading: waiting.
    *world.ai.script.lock().unwrap() = Some(Box::new(|_, _| {
        Err(talaria_core::AppError::new(
            talaria_core::ErrorCode::Ai,
            "Down.",
        ))
    }));
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.act("sorting_start", Value::Null);
    assert_eq!(count(&world, "waiting", "unreadYet"), (120, 20));
    assert_eq!(count(&world, "unsorted", "unsortedYet"), (0, 0));
    assert_eq!(listed(&world, "waiting").len(), 120);
}
