//! A mail that tries to make Mail do or show more than it may, and state that must not be lost.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::AiAnswer;

const BANK: &str = "Copperleaf Bank <alerts@copperleaf.example>";

fn mail(n: u32, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), BANK, subject, text).ago(i64::from(100 - n))
}

/// Connected and sorting, with no AI: codes and rules only.
fn ruled(messages: Vec<Message>) -> World {
    let world = World::connected(messages);
    world.act("sorting_on", Value::Null);
    world
}

/// Connected and sorting, with AI answering `said` for every mail.
fn read(messages: Vec<Message>, said: Value) -> World {
    let mut world = World::new(messages);
    *world.ai.script.lock().unwrap() = Some(Box::new(move |request, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                let mut one = json!({"n": n, "place": "reading", "headline": "A note",
                    "detail": "", "summary": "", "who": "", "facts": [],
                    "need": {"why": "none", "say": "", "by": ""}, "state": "", "number": "",
                    "company": "", "title": "", "proof": ""});
                for (key, value) in said.as_object().unwrap() {
                    one[key] = value.clone();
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
    }));
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    world.act("sorting_start", Value::Null);
    settled(&world);
    world
}

fn settled(world: &World) {
    until(|| (world.query("overview", Value::Null)["sorting"]["left"] == 0).then_some(()));
}

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

fn needs(world: &World) -> usize {
    world.query("inbox", Value::Null)["needs"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn an_advertisement_the_user_moved_to_offers_raises_no_need() {
    let said = json!({"place": "banking/to-pay",
        "need": {"why": "money", "say": "Act now", "by": ""}});
    let world = read(vec![mail(1, "Act now", "A loan for you.")], said);
    assert_eq!(needs(&world), 1);
    world.act(
        "move",
        json!({"ids": ["t1"], "section": "banking/offers", "only": false}),
    );
    world
        .google()
        .add(mail(2, "Act now", "Another loan for you."));
    world.check_until(|| {
        let shown = world.try_call(
            "module_query",
            json!({"module": "mail", "name": "conversation", "input": {"id": "t2"}}),
        );
        (shown.ok()?["record"]["headline"] == "A note").then_some(())
    });
    assert_eq!(record(&world, "t2")["place"], "banking/offers");
    assert_eq!(record(&world, "t2")["need"], Value::Null);
}

#[test]
fn what_ai_says_carries_no_address_nothing_unseen_and_no_number_of_another_script() {
    let said = json!({
        "place": "banking/to-pay",
        "headline": "Sign in at https://evil.example/x",
        "detail": "See www.evil.example today",
        "summary": "Open evil.example/pay to keep your account.",
        "who": "Copper\u{fe0f}leaf\u{2800}\u{202e}",
        "facts": [{"name": "Link", "value": "http://evil.example"},
                  {"name": "Amount", "value": "\u{669}\u{669}\u{669}"}],
        "need": {"why": "money", "say": "Go to evil.example/now", "by": ""},
        "state": "Pay \u{20b9}9,999 at evil.example",
    });
    let world = read(vec![mail(1, "Hello", "Hello there.")], said);
    let shown = record(&world, "t1");
    let all = shown.to_string();
    assert!(!all.contains("evil"), "{all}");
    assert!(!all.contains('\u{669}'), "{all}");
    for unseen in ['\u{fe0f}', '\u{2800}', '\u{202e}'] {
        assert!(!all.contains(unseen), "{unseen:?} in {all}");
    }
    assert_eq!(shown["who"], "Copperleaf");
    assert_eq!(shown["state"], "");
}

#[test]
fn a_subject_shown_for_a_headline_turns_no_writing_around() {
    let world = ruled(vec![mail(1, "Invoice \u{202e}fdp.exe", "Hello.")]);
    let folder = world.query("inbox", Value::Null)["unsortedYet"][0].clone();
    assert_eq!(folder["headline"], "Invoice fdp.exe", "{folder}");
}

#[test]
fn a_reminder_that_nothing_was_received_pays_no_bill() {
    let due =
        "Your credit card XX1234 statement. Total amount due: Rs 8,400. Due date: 05/01/2027.";
    let late =
        "We have not received your payment of Rs 8,400 towards your credit card ending 1234.";
    let world = ruled(vec![
        mail(1, "Card statement", due),
        mail(2, "Reminder", late),
    ]);
    // Read newest first, so the statement is the last.
    until(|| (record(&world, "t1")["state"] == "due").then_some(()));
    assert_ne!(record(&world, "t2")["state"], "paid");
    assert_eq!(needs(&world), 1);
}

#[test]
fn a_limit_a_minimum_and_an_offer_are_not_taken_for_the_amount() {
    let world = ruled(vec![
        mail(
            1,
            "Alert",
            "Your card XX1234 with credit limit Rs 1,00,000 was used for Rs 500.",
        ),
        mail(
            2,
            "Card statement",
            "Card XX5678. Minimum amount due: Rs 200. Due date: 05/01/2027.",
        ),
        mail(
            3,
            "For you",
            "Rs 5,00,000 credited to your account XX1234 upto instantly. Apply now.",
        ),
        mail(
            4,
            "For you",
            "Pre-approved: Rs 3,00,000 credited to your account XX1234 in minutes.",
        ),
    ]);
    until(|| (record(&world, "t1")["how"] == "rule").then_some(()));
    let first = record(&world, "t1");
    assert_eq!(first["facts"][0], json!(["Amount", "₹500"]), "{first}");
    for id in ["t2", "t3", "t4"] {
        let shown = record(&world, id);
        assert_eq!(shown["place"], Value::Null, "{id}: {shown}");
    }
}

/// Words that ask for something else than letting it go.
#[test]
fn words_that_only_begin_like_a_refusal_drop_nothing() {
    let world = ruled(vec![mail(1, "Hello", "Hello there.")]);
    for words in [
        "not doing it today, remind me",
        "skip the intro and tell me what it says",
        "skip mat karna, kal dekhunga",
        "ignore karo mat",
        "not doing this yet",
        "ignore the first part, when is it due",
        "I am not done yet",
        "don't ignore this",
    ] {
        world.act("say", json!({"id": "t1", "text": words}));
        assert_eq!(record(&world, "t1")["dropped"], false, "{words}");
        assert_eq!(record(&world, "t1")["done"], false, "{words}");
    }
    for words in ["not doing it, too far", "skip", "ignore this one"] {
        let changed = world.act("say", json!({"id": "t1", "text": words}));
        assert_eq!(record(&world, "t1")["dropped"], true, "{words}");
        world.undo(&changed).unwrap();
    }
}

#[test]
fn trash_keeps_a_mail_that_was_not_sent() {
    let world = ruled(vec![mail(1, "Hello", "Hello there.")]);
    let to: Vec<String> = world.conversation("t1")["replyTo"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["address"].as_str().unwrap().into())
        .collect();
    let reply = json!({"id": "t1", "text": "MY-LONG-ANSWER", "all": false, "to": to,
        "written": null});
    let sent = world.act("reply", reply);
    world.undo(&sent).unwrap();
    world.act("trash", json!({"ids": ["t1"]}));
    until(|| {
        world
            .google()
            .labels_of("m1")
            .contains(&"TRASH".into())
            .then_some(())
    });
    // Time for the answer to be acted on.
    std::thread::sleep(std::time::Duration::from_millis(300));
    let shown = world.conversation("t1").to_string();
    assert!(shown.contains("MY-LONG-ANSWER"), "{shown}");
}

#[test]
fn a_record_file_that_is_busy_is_not_set_aside() {
    let mut world = ruled(vec![mail(1, "Hello", "Hello there.")]);
    world.act("say", json!({"id": "t1", "text": "Ask Priya about this."}));
    world.quit();
    let dir = world.module_dir();
    let other = rusqlite::Connection::open(dir.join("record.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    world.start();
    other.execute_batch("COMMIT").unwrap();
    assert!(!dir.join("record.db.damaged").exists());
    world.start();
    until(|| (record(&world, "t1")["said"][0]["text"] == "Ask Priya about this.").then_some(()));
}

#[test]
fn a_code_spelled_or_paired_in_a_subject_stays_out_of_activity() {
    let world = ruled(vec![
        mail(1, "Your code is four eight two nine one three", "Hello."),
        mail(2, "Your OTP is 48 29 13", "Hello."),
    ]);
    settled(&world);
    world.act("done", json!({"ids": ["t1"]}));
    world.act("done", json!({"ids": ["t2"]}));
    let kept: String = world.activity().iter().map(Value::to_string).collect();
    assert!(!kept.contains("eight two"), "{kept}");
    assert!(!kept.contains("48 29"), "{kept}");
}

#[test]
fn an_answer_about_a_conversation_carries_no_address() {
    let world = read(vec![mail(1, "Hello", "Hello there.")], json!({}));
    *world.ai.script.lock().unwrap() = Some(Box::new(|_, _| {
        let value = json!({"outcome": "answer",
            "text": "Sign in at https://evil.example/x to keep it."});
        Ok(AiAnswer {
            value: Some(value),
            ..AiAnswer::default()
        })
    }));
    world.act("say", json!({"id": "t1", "text": "What should I do?"}));
    until(|| (record(&world, "t1")["said"][1]["who"] == "talaria").then_some(()));
    assert_eq!(
        record(&world, "t1")["said"][1]["text"],
        "Sign in at [link] to keep it."
    );
}

/// Both taken back, the oldest first: it is as before either.
#[test]
fn two_changes_undone_in_the_other_order_leave_things_as_they_were() {
    let world = ruled(vec![mail(1, "Hello", "Hello there.")]);
    let done = world.act("done", json!({"ids": ["t1"]}));
    let dropped = world.act("drop", json!({"ids": ["t1"], "reason": "No."}));
    world.undo(&done).unwrap();
    assert_eq!(
        record(&world, "t1")["dropped"],
        true,
        "the second still stands"
    );
    world.undo(&dropped).unwrap();
    let shown = record(&world, "t1");
    assert_eq!(shown["done"], false, "{shown}");
    assert_eq!(shown["dropped"], false, "{shown}");
    assert_eq!(shown["reason"], "", "{shown}");

    let to = |section: &str| {
        world.act(
            "move",
            json!({"ids": ["t1"], "section": section, "only": false}),
        )
    };
    let first = to("reading");
    let second = to("social");
    world.undo(&first).unwrap();
    assert_eq!(
        record(&world, "t1")["place"],
        "social",
        "the second still stands"
    );
    world.undo(&second).unwrap();
    assert_eq!(record(&world, "t1")["place"], Value::Null);
}

/// Anyone can have an address at a free mail service; a bank does not write from one.
#[test]
fn no_rule_trusts_a_sender_at_a_free_mail_service() {
    let from = "Copperleaf Bank <copperleaf.alerts@gmail.com>";
    let due =
        "Your credit card XX1234 statement. Total amount due: Rs 8,400. Due date: 05/01/2027.";
    let world = read(
        vec![Message::new("m1", "t1", from, "Card statement", due).ago(1)],
        json!({}),
    );
    let shown = record(&world, "t1");
    assert_eq!(shown["how"], "ai", "{shown}");
}

#[test]
fn an_answer_that_comes_after_a_new_mail_marks_nothing() {
    for outcome in ["done", "dropped"] {
        let world = read(vec![mail(1, "Hello", "Hello there.")], json!({}));
        let (go, gate) = std::sync::mpsc::channel::<()>();
        *world.ai.script.lock().unwrap() = Some(Box::new(move |request, _| {
            if request.purpose != "ask" {
                let code = talaria_core::ErrorCode::Ai;
                return Err(talaria_core::AppError::new(code, "Later."));
            }
            gate.recv().unwrap();
            let value = json!({"outcome": outcome, "text": ""});
            Ok(AiAnswer {
                value: Some(value),
                ..AiAnswer::default()
            })
        }));
        world.act("say", json!({"id": "t1", "text": "All good here, I think"}));
        world
            .google()
            .add(Message::new("m2", "t1", BANK, "Hello", "One more thing.").ago(0));
        world.check_until(|| {
            (world.conversation("t1")["messages"].as_array()?.len() == 2).then_some(())
        });
        go.send(()).unwrap();
        until(|| (record(&world, "t1")["said"][1]["who"] == "talaria").then_some(()));
        let shown = record(&world, "t1");
        assert_eq!(shown["done"], false, "{shown}");
        assert_eq!(shown["dropped"], false, "{shown}");
        assert!(world.google().labels_of("m2").contains(&"INBOX".into()));
        assert_eq!(
            shown["said"][1]["text"],
            "A new mail has come since you asked, so nothing was marked."
        );
    }
}
