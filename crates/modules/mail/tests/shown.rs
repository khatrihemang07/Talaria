//! What the interface is given beside a row: the moment, the questions, the large fact, the facts
//! of things, which way money went, who is a person, and whether AI reads.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiRequest, AppError, ErrorCode};

/// Answers each mail of a request by the first of `by` whose words it holds.
fn say_of(by: Vec<(&'static str, Value)>) -> Script {
    Box::new(move |request: &AiRequest, _| {
        let mails: Vec<Value> = request
            .prompt
            .split("<mail n=\"")
            .skip(1)
            .map(|part| {
                let (n, block) = part.split_once("\">").unwrap();
                let mut one = json!({"n": n.parse::<u32>().unwrap(), "place": "reading",
                    "headline": "A note", "detail": "About it", "summary": "", "who": "",
                    "facts": [], "need": {"why": "none", "say": "", "by": ""}, "state": "",
                    "number": "", "company": "", "title": "", "proof": "", "moment": "",
                    "questions": []});
                if let Some((_, more)) = by.iter().find(|(words, _)| block.contains(words)) {
                    for (key, value) in more.as_object().unwrap() {
                        one[key] = value.clone();
                    }
                }
                one
            })
            .collect();
        let value = json!({ "mails": mails });
        Ok(AiAnswer {
            text: value.to_string(),
            value: Some(value),
            ..AiAnswer::default()
        })
    })
}

fn connect_ai(world: &World) {
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
}

fn read(messages: Vec<Message>, script: Script) -> World {
    let mut world = World::new(messages);
    *world.ai.script.lock().unwrap() = Some(script);
    world.start();
    connect_ai(&world);
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    world.act("sorting_start", Value::Null);
    until(|| (world.query("overview", Value::Null)["sorting"]["left"] == 0).then_some(()));
    world
}

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(n))
}

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

/// The row of a conversation in the folders.
fn row(world: &World, folder: &str, id: &str) -> Value {
    let view = world.query("folder", json!({ "id": folder }));
    let sections = view["sections"].as_array().unwrap();
    let mut items = sections.iter().flat_map(|s| s["items"].as_array().unwrap());
    let found = items.find(|i| i["id"] == id || i["thing"] == id);
    found.unwrap_or_else(|| panic!("{id} in {view}")).clone()
}

const HR: &str = "Lumenfold Labs <jobs@lumenfold.example>";

#[test]
fn a_moment_is_kept_as_the_mail_has_it_and_shown_large() {
    let need = |say: &str, by: &str| json!({"why": "job", "say": say, "by": by});
    let world = read(
        vec![
            mail(
                1,
                HR,
                "Interview",
                "Could you do Wednesday 30 December at 11:00?",
            ),
            mail(2, HR, "Test", "The link works until 29 December at 6 pm."),
            mail(3, HR, "Other", "Come some day."),
        ],
        say_of(vec![
            (
                "Could you do",
                json!({"place": "jobs/to-do", "headline": "Confirm your interview",
                "need": need("Confirm", "2026-12-28"), "moment": "2026-12-30 11:00",
                "questions": ["Who will be there?", "How long is it?", "Is it by video?",
                    "A fourth one?", "See https://evil.example"]}),
            ),
            (
                "The link works",
                json!({"place": "jobs/to-do", "headline": "Take the test",
                "need": need("Due", "2026-12-29"), "moment": "2026-12-29 18:00",
                "questions": ["What will it cover?"]}),
            ),
            (
                "Come some day",
                json!({"place": "jobs/to-do", "moment": "2027-02-02 09:00",
                "need": need("Come", ""), "questions": []}),
            ),
        ]),
    );
    let first = row(&world, "jobs", "t1");
    assert_eq!(first["big"]["over"], "Interview", "{first}");
    assert_eq!(first["big"]["big"], "Wed 30 Dec, 11:00");
    assert_eq!(first["big"]["under"], "About it");
    assert_eq!(
        record(&world, "t1")["questions"],
        json!(["Who will be there?", "How long is it?", "Is it by video?"])
    );
    let second = row(&world, "jobs", "t2");
    assert_eq!(second["big"]["over"], "Due in 3 days", "{second}");
    assert_eq!(second["big"]["big"], "Tue 29 Dec, 18:00");
    // A day the mail does not hold is not shown.
    assert_eq!(row(&world, "jobs", "t3")["big"], Value::Null);

    world.act(
        "keep_from_ai",
        json!({"address": "jobs@lumenfold.example", "on": true}),
    );
    assert_eq!(record(&world, "t1")["questions"], json!([]));
}

#[test]
fn questions_are_only_asked_where_something_is_needed() {
    let world = read(
        vec![mail(1, HR, "News", "Nothing to do.")],
        say_of(vec![("Nothing", json!({"questions": ["What is this?"]}))]),
    );
    assert_eq!(record(&world, "t1")["questions"], json!([]));
}

#[test]
fn a_delivery_says_when_it_arrives_between_two_hours() {
    let world = read(
        vec![mail(
            1,
            "Swift <track@swift.example>",
            "Your parcel",
            "It reaches you tomorrow between 10:00 and 14:00.",
        )],
        say_of(vec![(
            "reaches",
            json!({"place": "shopping/arriving",
            "moment": "2026-12-27 10:00"}),
        )]),
    );
    let shown = row(&world, "shopping", "t1");
    assert_eq!(shown["big"]["over"], "Arrives", "{shown}");
    assert_eq!(shown["big"]["big"], "Tomorrow, 10:00 to 14:00");
}

#[test]
fn a_thing_carries_its_facts_and_the_days_its_steps_were_reached() {
    let shop = "Cobalt Street <orders@cobalt.example>";
    let day = 24 * 60;
    let world = World::connected(vec![
        Message::new(
            "m1",
            "t1",
            shop,
            "Order 884213 placed",
            "Your order 884213 has been placed. You paid Rs 6,499.",
        )
        .ago(3 * day),
        Message::new(
            "m2",
            "t2",
            shop,
            "Order 884213 has shipped",
            "Your order 884213 has shipped.",
        )
        .ago(day),
    ]);
    world.act("sorting_on", Value::Null);
    until(|| {
        let folder = world.query("folder", json!({"id": "shopping"}));
        (folder["sections"][0]["items"][0]["count"] == 2).then_some(())
    });
    let folder = world.query("folder", json!({"id": "shopping"}));
    let shown = folder["sections"][0]["items"][0].clone();
    assert_eq!(shown["steps"][0]["at"], "2026-12-23", "{shown}");
    assert_eq!(shown["steps"][1]["at"], "2026-12-25", "{shown}");
    assert_eq!(shown["steps"][2]["at"], "", "{shown}");
    let facts = shown["facts"].to_string();
    assert!(
        facts.contains("884213") && facts.contains("6,499"),
        "{facts}"
    );
}

#[test]
fn a_payment_says_which_way_the_money_went_or_nothing() {
    let bank = "Copperleaf Bank <alerts@copperleaf.example>";
    let paid =
        json!({"place": "banking/payments", "facts": [{"name": "Amount", "value": "Rs 90"}]});
    let world = read(
        vec![
            mail(1, bank, "Alert", "Rs 500 spent on your card XX1234."),
            mail(2, bank, "Alert", "Rs 700 credited to your account XX1234."),
            mail(3, bank, "Moved", "About Rs 90, for you to see."),
            mail(4, bank, "Receipt", "You paid Rs 90 to the library."),
        ],
        say_of(vec![("About Rs 90", paid.clone()), ("You paid", paid)]),
    );
    for (id, way) in [
        ("t1", json!("out")),
        ("t2", json!("in")),
        ("t3", Value::Null),
        ("t4", json!("out")),
    ] {
        assert_eq!(row(&world, "banking", id)["direction"], way, "{id}");
    }
}

#[test]
fn a_person_is_told_from_a_company() {
    let world = read(
        vec![
            mail(
                1,
                "Priya Nair <priya.nair@example.org>",
                "Saturday",
                "Are you free?",
            ),
            mail(
                2,
                "Copperleaf Bank <alerts@copperleaf.example>",
                "Notice",
                "A change.",
            ),
            mail(3, "Sam Reed <sam.r@gmail.com>", "Hello", "Hello."),
            mail(4, "Weekly <news@weekly.example>", "Issue 4", "Read on.")
                .header("List-Unsubscribe", "<mailto:x@weekly.example>"),
        ],
        say_of(Vec::new()),
    );
    let persons: Vec<Value> = ["t1", "t2", "t3", "t4"]
        .iter()
        .map(|id| row(&world, "reading", id)["person"].clone())
        .collect();
    assert_eq!(
        persons,
        [json!(true), json!(false), json!(true), json!(false)]
    );
}

#[test]
fn the_overview_says_whether_ai_reads_and_if_not_why() {
    let mut world = World::new(Vec::new());
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_start", Value::Null);
    let reading = |world: &World| world.query("overview", Value::Null)["reading"].clone();
    assert_eq!(reading(&world)["state"], "no_connection");
    let preview = json!({"name": "Garden", "about": "seeds"});
    assert_eq!(world.query("folder_preview", preview)["noAi"], true);
    *world.ai.script.lock().unwrap() = Some(Box::new(|_, _| {
        Err(AppError::new(ErrorCode::Ai, "The service is down."))
    }));
    connect_ai(&world);
    assert_eq!(reading(&world)["state"], "on");
    world.google().add(mail(1, HR, "Hello", "Hello."));
    world.check_until(|| (reading(&world)["state"] == "failing").then_some(()));
    assert_eq!(reading(&world)["reason"], "The service is down.");
    let off = json!({"id": "mail", "key": "reading", "value": false});
    world.call("module_setting_set", off);
    assert_eq!(reading(&world)["state"], "off");
}
