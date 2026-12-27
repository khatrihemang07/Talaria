//! What a test in the browser found, and what a run over a real mailbox asked for.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiRequest, ErrorCode};

const BANK: &str = "Copperleaf Bank <alerts@copperleaf.example>";
const HR: &str = "Lumenfold Labs <jobs@lumenfold.example>";

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(100 - n))
}

/// Answers every mail of a reading with nothing in particular.
fn answered(request: &AiRequest) -> AiAnswer {
    let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
        .map(|n| {
            json!({"n": n, "place": "reading", "headline": "A note", "detail": "", "summary": "",
                "who": "", "facts": [], "need": {"why": "none", "say": "", "by": ""},
                "state": "", "number": "", "company": "", "title": "", "proof": "",
                "moment": "", "questions": []})
        })
        .collect();
    AiAnswer {
        value: Some(json!({ "mails": mails })),
        ..AiAnswer::default()
    }
}

fn connect_ai(world: &World) {
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
}

fn sorted(messages: Vec<Message>) -> World {
    let world = World::connected(messages);
    world.act("sorting_on", Value::Null);
    world
}

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

fn place(world: &World, id: &str, reading: Value) {
    world.act("test_place", json!({"id": id, "reading": reading}));
}

fn need(say: &str) -> Value {
    json!({"why": "job", "say": say, "by": "2026-12-30"})
}

fn needs(world: &World) -> Vec<String> {
    world.query("inbox", Value::Null)["needs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().into())
        .collect()
}

fn section(world: &World, folder: &str, id: &str, archived: bool) -> (Vec<String>, u64) {
    let mut input = json!({ "id": folder });
    if archived {
        input["archived"] = json!(id);
    }
    let view = world.query("folder", input);
    let sections = view["sections"].as_array().unwrap();
    let found = sections.iter().find(|s| s["id"] == id).unwrap();
    let ids = found["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().into())
        .collect();
    (ids, found["archived"].as_u64().unwrap())
}

/// Takes the bulk mark from every held mail, as one held before it was kept has none.
fn unmark(world: &mut World) {
    world.quit();
    let db = rusqlite::Connection::open(world.module_dir().join("mail.db")).unwrap();
    db.execute_batch(
        "UPDATE mail SET head = replace(replace(replace(replace(head,
         ',\"bulk\":true', ''), '\"bulk\":true,', ''), ',\"bulk\":false', ''), '\"bulk\":false,', '')",
    )
    .unwrap();
}

fn unmarked(messages: Vec<Message>) -> World {
    let mut world = World::new(messages);
    world.start();
    world.connect();
    world.ready();
    unmark(&mut world);
    world
}

#[test]
fn reading_says_it_waits_for_gmail_and_does_not_wait_for_ever() {
    let mut world = unmarked(vec![mail(1, BANK, "Hello", "Hello.")]);
    for _ in 0..1000 {
        world
            .google()
            .failures
            .push_back(("format=metadata".into(), 503, String::new()));
    }
    *world.ai.script.lock().unwrap() = Some(Box::new(|r, _| Ok(answered(r))));
    world.start();
    connect_ai(&world);
    world.act("sorting_start", Value::Null);
    let state = |name: &str| {
        let view = world.query(name, Value::Null);
        view["reading"]["state"].clone()
    };
    until(|| (state("overview") == "waiting_for_gmail").then_some(()));
    assert_eq!(state("sorting"), "waiting_for_gmail");
    let sorting = world.query("sorting", Value::Null);
    assert_eq!(
        (&sorting["checked"], &sorting["total"]),
        (&json!(0), &json!(1))
    );
    assert!(world.ai.asked.lock().unwrap().is_empty());
    world.now.fetch_add(601, Ordering::SeqCst);
    until(|| (!world.ai.asked.lock().unwrap().is_empty()).then_some(()));
}

#[test]
fn a_mail_that_says_how_to_unsubscribe_needs_no_header() {
    let text = "News of the week.\nTo unsubscribe, reply with stop.";
    let mut world = unmarked(vec![mail(1, BANK, "News", text)]);
    *world.ai.script.lock().unwrap() = Some(Box::new(|r, _| Ok(answered(r))));
    world.start();
    connect_ai(&world);
    world.act("sorting_start", Value::Null);
    until(|| (!world.ai.asked.lock().unwrap().is_empty()).then_some(()));
    let prompt = world.ai.asked.lock().unwrap()[0].prompt.clone();
    assert!(prompt.contains("Bulk: yes"), "{prompt}");
    assert_eq!(world.google().count("format=metadata"), 0);
}

#[test]
fn the_time_left_goes_by_the_requests_made() {
    let mut world = World::new((1..=24).map(|n| mail(n, BANK, "Hello", "Hello.")).collect());
    let (go, gate) = channel::<()>();
    let mut made = 0;
    *world.ai.script.lock().unwrap() = Some(Box::new(move |request, _| {
        made += 1;
        if made == 3 {
            gate.recv().unwrap();
        }
        std::thread::sleep(Duration::from_millis(50));
        Ok(answered(request))
    }));
    world.start();
    connect_ai(&world);
    world.connect();
    world.ready();
    assert_eq!(
        world.query("sorting", Value::Null)["minutesLeft"],
        Value::Null
    );
    world.act("sorting_start", Value::Null);
    until(|| (world.ai.asked.lock().unwrap().len() == 3).then_some(()));
    assert_eq!(world.query("sorting", Value::Null)["minutesLeft"], 1);
    go.send(()).unwrap();
}

#[test]
fn a_written_reply_is_used_once_and_comes_back_with_undo() {
    let mut world = World::connected(vec![mail(1, HR, "Hello", "Can you come?")]);
    connect_ai(&world);
    let ask = json!({"id": "t1", "tone": "brief", "instruction": ""});
    world.act("write_reply", ask);
    let written = |world: &World| world.conversation("t1")["written"].clone();
    let draft = until(|| Some(written(&world)).filter(|w| !w.is_null()));
    let reply = json!({"id": "t1", "text": draft["text"], "all": false,
        "to": ["jobs@lumenfold.example"], "written": draft["number"]});
    let sent = world.act("reply", reply.clone());
    assert_eq!(written(&world), Value::Null, "used up once it is queued");
    world.undo(&sent).unwrap();
    assert_eq!(written(&world)["number"], draft["number"]);
    world.act("reply", reply);
    until(|| (world.google().sent.len() == 1).then_some(()));
    assert_eq!(written(&world), Value::Null);
    world.pace.send = Duration::from_millis(1);
}

#[test]
fn archive_takes_a_conversation_and_its_need_out_of_sight() {
    let world = sorted(vec![
        mail(1, BANK, "One", "Hello."),
        mail(2, BANK, "Two", "Hello."),
    ]);
    place(
        &world,
        "t1",
        json!({"section": "people", "need": need("Reply")}),
    );
    place(&world, "t2", json!({"section": "banking/payments"}));
    let archived = world.act("archive", json!({"ids": ["t1", "t2"]}));
    assert_eq!(needs(&world), Vec::<String>::new());
    assert_eq!(record(&world, "t1")["done"], false);
    assert_eq!(section(&world, "people", "people", false), (vec![], 1));
    assert_eq!(
        section(&world, "people", "people", true),
        (vec!["t1".into()], 1)
    );
    // Payments show all there is.
    assert_eq!(
        section(&world, "banking", "banking/payments", false).0,
        ["t2"]
    );
    let folders = world.query("overview", Value::Null)["folders"].clone();
    for folder in folders.as_array().unwrap() {
        assert_eq!(folder["fresh"], 0, "{folder}");
    }
    let again = world.act("archive", json!({"ids": ["t1"]}));
    assert_eq!(again["message"], "Nothing to archive.");
    assert!(again["undo"].is_null());
    assert_eq!(
        world.act("archive", json!({"ids": []}))["message"],
        "Nothing to archive."
    );

    world.undo(&archived).unwrap();
    assert_eq!(needs(&world), ["t1"]);
    world.act("archive", json!({"id": "t1"}));
    assert_eq!(needs(&world), Vec::<String>::new());
    world.act("to_inbox", json!({"id": "t1"}));
    assert_eq!(needs(&world), ["t1"]);

    // A newer mail that asks something new raises it again.
    world.act("archive", json!({"ids": ["t1"]}));
    world
        .google()
        .add(Message::new("m3", "t1", BANK, "One", "Again.").ago(0));
    world.check_until(|| {
        (world.conversation("t1")["messages"].as_array()?.len() == 2).then_some(())
    });
    assert_eq!(needs(&world), Vec::<String>::new(), "nothing new asked yet");
    place(
        &world,
        "t1",
        json!({"section": "people", "need": need("Come on Monday")}),
    );
    assert_eq!(needs(&world), ["t1"]);
}

#[test]
fn what_was_not_sent_is_counted_wherever_needs_are() {
    let world = sorted(vec![mail(1, BANK, "One", "Hello.")]);
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    let send = json!({"to": "jonas@weld.example", "subject": "Seeds", "body": "Shall we?"});
    world.act("send", send);
    until(|| (needs(&world).len() == 1).then_some(()));
    assert_eq!(world.query("overview", Value::Null)["needs"], 1);
    let home = world.call("home", Value::Null);
    let figure = &home["figures"][0]["figure"];
    assert_eq!(figure["value"], "1", "{home}");
}

#[test]
fn words_against_a_company_offer_to_ignore_it() {
    for words in [
        "the company is not good enough",
        "bad company",
        "not for me, terrible pay there",
    ] {
        // Without AI, over an application of two mails.
        let world = sorted(vec![
            mail(1, HR, "One", "Hello."),
            mail(2, HR, "Two", "Hello."),
        ]);
        for id in ["t1", "t2"] {
            place(
                &world,
                id,
                json!({"section": "jobs/applications", "who": "Lumenfold",
                    "thing": {"kind": "application", "key": "l|e|", "title": "Engineer"}}),
            );
        }
        let thing =
            world.query("folder", json!({"id": "jobs"}))["sections"][1]["items"][0]["id"].clone();
        world.act("say", json!({"id": thing, "text": words}));
        for id in ["t1", "t2"] {
            let shown = record(&world, id);
            assert_eq!(shown["offerIgnore"], "Lumenfold", "{words}: {shown}");
        }
        assert_eq!(record(&world, "t2")["dropped"], true, "{words}");
    }
}

#[test]
fn what_was_trashed_meanwhile_is_refused_as_gone() {
    let world = sorted(vec![mail(1, BANK, "One", "Hello.")]);
    world.act("trash", json!({"ids": ["t1"]}));
    for (name, input) in [
        ("star", json!({"ids": ["t1"], "on": true})),
        ("unread", json!({"ids": ["t1"], "on": true})),
        ("done", json!({"ids": ["t1"]})),
        ("archive", json!({"ids": ["t1"]})),
        (
            "move",
            json!({"ids": ["t1"], "section": "reading", "only": true}),
        ),
        ("say", json!({"id": "t1", "text": "done"})),
    ] {
        let refused = world.try_act(name, input).map_err(|e| e.code).err();
        assert_eq!(refused, Some(ErrorCode::NotFound), "{name}");
    }
    world.act("restore", json!({"ids": ["t1"]}));
}

#[test]
fn a_reminder_that_is_asked_for_is_said_not_to_be_there() {
    let world = sorted(vec![mail(1, BANK, "One", "Hello.")]);
    let answer = world.act("say", json!({"id": "t1", "text": "Remind me on Monday"}));
    let plain = "Reminders are not there yet. Your words are kept as a note.";
    assert_eq!(answer["message"], plain);
    assert_eq!(record(&world, "t1")["said"][1]["text"], plain);
    assert_eq!(record(&world, "t1")["dropped"], false);
}
