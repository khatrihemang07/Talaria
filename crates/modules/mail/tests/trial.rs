//! What a second trial over a real mailbox found, with invented names.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiRequest};

const BANK: &str = "Quill Bank <statements@quillbank.example>";
const APP: &str = "Paylane <reminders@paylane.example>";

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(100 - n))
}

fn saying(said: Value) -> Script {
    Box::new(move |request: &AiRequest, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                let mut one = json!({"n": n, "place": "unsure", "headline": "A note",
                    "detail": "", "summary": "", "who": "", "facts": [],
                    "need": {"why": "none", "say": "", "by": ""}, "state": "", "number": "",
                    "company": "", "title": "", "proof": "", "moment": "", "questions": []});
                for (key, value) in said.as_object().unwrap() {
                    one[key] = value.clone();
                }
                one
            })
            .collect();
        Ok(AiAnswer {
            value: Some(json!({ "mails": mails })),
            ..AiAnswer::default()
        })
    })
}

fn read(messages: Vec<Message>, said: Value) -> World {
    let mut world = World::new(messages);
    *world.ai.script.lock().unwrap() = Some(saying(said));
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    world.act("sorting_start", Value::Null);
    until(|| (world.query("overview", Value::Null)["sorting"]["left"] == 0).then_some(()));
    world
}

fn ruled(messages: Vec<Message>) -> World {
    let world = World::connected(messages);
    world.act("sorting_on", Value::Null);
    world
}

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

fn needs(world: &World) -> Vec<Value> {
    world.query("inbox", Value::Null)["needs"]
        .as_array()
        .unwrap()
        .clone()
}

fn prompts(world: &World) -> String {
    let asked = world.ai.asked.lock().unwrap();
    asked.iter().map(|r| r.prompt.clone()).collect()
}

#[test]
fn a_bill_ai_read_gives_its_amount_and_day_and_is_one_with_its_reminder() {
    let statement = "Your statement is ready. Total of ₹461.56 is payable by 14 January.";
    let reminder = "Your card bill. Amount due: INR 461.56. Due date: 14/01/2027.";
    let world = read(
        vec![
            mail(1, BANK, "Statement", statement),
            mail(2, APP, "Bill reminder", reminder),
        ],
        json!({"place": "banking/to-pay", "headline": "Pay ₹461.56 by 14 January",
            "need": {"why": "money", "say": "Pay", "by": ""}}),
    );
    let found = needs(&world);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["count"], 2);
    assert_eq!(found[0]["amount"], "₹461.56");
    let shown = record(&world, "t1");
    assert_eq!(shown["need"]["by"], "2027-01-14", "{shown}");
}

#[test]
fn a_short_name_of_a_bank_is_written_in_capitals() {
    let world = ruled(vec![
        mail(1, "credit_cards@quill.bank.in", "One", "Hello."),
        mail(2, "Kestrel Bank <a@kestrel.bank.in>", "Two", "Hello."),
        mail(3, "a@harbour.bank.in", "Three", "Hello."),
    ]);
    let who: Vec<Value> = ["t1", "t2", "t3"]
        .iter()
        .map(|id| {
            world.act(
                "test_place",
                json!({"id": id, "reading": {"section": "reading"}}),
            );
            let view = world.query("folder", json!({"id": "reading"}));
            let items = view["sections"][0]["items"].as_array().unwrap().clone();
            items.iter().find(|i| i["id"] == *id).unwrap()["who"].clone()
        })
        .collect();
    assert_eq!(
        who,
        [
            json!("QUILL Bank"),
            json!("Kestrel Bank"),
            json!("Harbour Bank")
        ]
    );
}

#[test]
fn a_bill_past_its_day_leaves_to_pay_for_statements() {
    let world = ruled(vec![
        mail(1, BANK, "One", "Hello."),
        mail(2, BANK, "Two", "Hello."),
    ]);
    let place = |id: &str, by: &str| {
        let reading = json!({"section": "banking/to-pay", "state": "due",
            "need": {"why": "money", "say": "Pay", "by": by}});
        world.act("test_place", json!({"id": id, "reading": reading}));
    };
    place("t1", "2026-12-10");
    place("t2", "2026-12-24");
    let view = world.query("folder", json!({"id": "banking"}));
    let section = |id: &str| {
        let sections = view["sections"].as_array().unwrap();
        sections.iter().find(|s| s["id"] == id).unwrap()["items"].clone()
    };
    assert_eq!(section("banking/to-pay")[0]["id"], "t2", "{view}");
    assert_eq!(section("banking/to-pay").as_array().unwrap().len(), 1);
    assert_eq!(section("banking/statements")[0]["id"], "t1");
    assert_eq!(section("banking/statements")[0]["state"], "due date passed");
}

#[test]
fn what_is_held_in_doubt_is_read_after_a_day_with_its_numbers_taken_out() {
    let doubt = "Your OTP is 482913 or 771204. Reference AB12CD. Ring 98765 43210, pay $1.34.";
    let code = "Your verification code is 135790.";
    let day = 24 * 60;
    let world = read(
        vec![
            mail(1, APP, "Sign in", doubt).ago(2 * day),
            mail(2, APP, "Sign in", doubt).ago(60),
            mail(3, APP, "Code", code).ago(2 * day),
        ],
        json!({"place": "reading"}),
    );
    let asked = prompts(&world);
    assert_eq!(asked.matches("<mail n=").count(), 1, "{asked}");
    for secret in ["482913", "771204", "AB12CD", "98765", "43210", "135790"] {
        assert!(!asked.contains(secret), "{secret}: {asked}");
    }
    assert!(
        asked.contains("[number]") && asked.contains("$1.34"),
        "{asked}"
    );
    assert_eq!(record(&world, "t1")["place"], "reading");
    assert_eq!(record(&world, "t2")["place"], Value::Null);
    // A day later the newer one is read too.
    world
        .now
        .fetch_add(24 * 3600, std::sync::atomic::Ordering::SeqCst);
    until(|| (record(&world, "t2")["place"] == "reading").then_some(()));
    assert!(!prompts(&world).contains("482913"));
}

#[test]
fn a_section_can_be_paged_to_its_end() {
    let messages = (1..=120)
        .map(|n| {
            Message::new(
                &format!("m{n}"),
                &format!("t{n}"),
                APP,
                &format!("N {n}"),
                "Hi.",
            )
            .ago(i64::from(n))
        })
        .collect();
    let mut world = World::new(messages);
    world.google().page = 100;
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    for n in 1..=120 {
        let reading = json!({"section": "reading"});
        world.act(
            "test_place",
            json!({"id": format!("t{n}"), "reading": reading}),
        );
    }
    let mut seen = Vec::new();
    let mut input = json!({"id": "reading"});
    loop {
        let view = world.query("folder", input.clone());
        let section = view["sections"][0].clone();
        seen.extend(
            section["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].clone()),
        );
        if section["next"].is_null() {
            break;
        }
        input = json!({"id": "reading", "section": "reading", "before": section["next"]});
    }
    assert_eq!(seen.len(), 120);
    seen.sort_by_key(Value::to_string);
    seen.dedup();
    assert_eq!(seen.len(), 120);
}
