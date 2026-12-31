//! What a last review of the engine found.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiRequest};

const APP: &str = "Paylane <reminders@paylane.example>";

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(100 - n))
}

fn saying(said: Value) -> Script {
    Box::new(move |request: &AiRequest, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                let mut one = json!({"n": n, "place": "reading", "headline": "A note",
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

/// Sorting on, with AI connected and not yet let start.
fn with_ai(messages: Vec<Message>, said: Value) -> World {
    let mut world = World::new(messages);
    *world.ai.script.lock().unwrap() = Some(saying(said));
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    world
}

fn read(messages: Vec<Message>, said: Value) -> World {
    let world = with_ai(messages, said);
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

fn needs(world: &World) -> Vec<String> {
    world.query("inbox", Value::Null)["needs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().into())
        .collect()
}

/// A bill of one sender, then a receipt of another; whether the bill still asks, however the
/// two are read.
fn still_owed(bill: (&str, &str), receipt: (&str, &str)) -> [bool; 2] {
    let due =
        |card: &str| format!("Your card bill{card}. Amount due: Rs 999. Due date: 05/01/2027.");
    let paid = |card: &str| format!("We have received your payment of Rs 999 for your bill{card}.");
    let owed = |world: &World| {
        until(|| (!record(world, "t1")["place"].is_null()).then_some(()));
        !needs(world).is_empty()
    };
    // Together, so that the receipt, the newer, is read first.
    let together = ruled(vec![
        mail(1, bill.0, "Statement", &due(bill.1)),
        mail(2, receipt.0, "Receipt", &paid(receipt.1)),
    ]);
    // Both, or the bill may be asked about before its receipt is read.
    until(|| (!record(&together, "t2")["place"].is_null()).then_some(()));
    let first = owed(&together);
    // The receipt comes after the bill was read.
    let later = ruled(vec![mail(1, bill.0, "Statement", &due(bill.1))]);
    assert!(owed(&later));
    later
        .google()
        .add(mail(2, receipt.0, "Receipt", &paid(receipt.1)).ago(0));
    later.check_until(|| {
        let shown = later.try_call(
            "module_query",
            json!({"module": "mail", "name": "conversation", "input": {"id": "t2"}}),
        );
        (!shown.ok()?["record"]["place"].is_null()).then_some(())
    });
    [first, !needs(&later).is_empty()]
}

#[test]
fn a_receipt_of_the_same_amount_closes_only_the_bill_of_its_own_sender() {
    let alpha = "Alpha <bills@alpha.example>";
    let beta = "Beta <bills@beta.example>";
    assert_eq!(
        still_owed((alpha, ""), (beta, "")),
        [true, true],
        "another company"
    );
    let quill = "Quill <a@alerts.quill.bank.in>";
    let other = "Quill <b@mail.quill.bank.in>";
    assert_eq!(
        still_owed((quill, ""), (other, "")),
        [false, false],
        "the same bank"
    );
    let harbour = "Harbour <a@harbour.bank.in>";
    assert_eq!(
        still_owed((quill, ""), (harbour, "")),
        [true, true],
        "another bank"
    );
    let cards = (" for card ending 1111", " for card ending 2222");
    assert_eq!(
        still_owed((alpha, cards.0), (alpha, cards.1)),
        [true, true],
        "another card"
    );
}

#[test]
fn a_parcels_pin_that_ends_in_a_hash_is_no_meetings() {
    let world = read(
        vec![mail(1, APP, "Parcel", "Collect your parcel with PIN 4821#")],
        json!({}),
    );
    let asked = world.ai.asked.lock().unwrap();
    assert!(asked.iter().all(|r| !r.prompt.contains("4821")));
}

/// A number to ring or words of joining near by make no meeting of a parcel's PIN.
#[test]
fn a_parcels_pin_beside_a_number_or_an_invitation_to_join_is_held() {
    let world = read(
        vec![
            mail(
                1,
                APP,
                "Parcel",
                "Collect your parcel with PIN 4821#\nQuestions? Call +91 80 5550 0100",
            ),
            mail(
                2,
                APP,
                "Locker",
                "Join our members' club\nCollect your parcel with PIN 7392#",
            ),
            mail(
                3,
                APP,
                "Box",
                "Collect your parcel with PIN 6153# or call +91 80 5550 0100",
            ),
        ],
        json!({}),
    );
    let asked = world.ai.asked.lock().unwrap();
    for pin in ["4821", "7392", "6153"] {
        assert!(asked.iter().all(|r| !r.prompt.contains(pin)), "{pin}");
    }
}

#[test]
fn a_trashed_warning_does_not_stand_for_the_older_one() {
    let world = ruled(vec![
        mail(1, APP, "Check access 1", "Hello."),
        mail(2, APP, "Check access 2", "Hello."),
    ]);
    for id in ["t1", "t2"] {
        let reading = json!({"section": "people",
            "need": {"why": "person", "say": "Check", "by": null}});
        world.act("test_place", json!({"id": id, "reading": reading}));
    }
    assert_eq!(needs(&world), ["t2"]);
    world.act("trash", json!({"ids": ["t2"]}));
    assert_eq!(needs(&world), ["t1"]);
}

#[test]
fn a_bill_done_or_dropped_is_not_called_past_its_day() {
    let world = ruled(vec![
        mail(1, APP, "One", "Hello."),
        mail(2, APP, "Two", "Hello."),
    ]);
    for id in ["t1", "t2"] {
        // Not yet past, so that it can be answered first.
        let reading = json!({"section": "banking/to-pay", "state": "due",
            "need": {"why": "money", "say": "Pay", "by": "2026-12-24"}});
        world.act("test_place", json!({"id": id, "reading": reading}));
    }
    world.act("done", json!({"ids": ["t1"]}));
    world.act("drop", json!({"ids": ["t2"], "reason": "No."}));
    world
        .now
        .fetch_add(10 * 24 * 3600, std::sync::atomic::Ordering::SeqCst);
    world.query("overview", Value::Null);
    for id in ["t1", "t2"] {
        let shown = record(&world, id);
        assert_eq!(shown["place"], "banking/to-pay", "{shown}");
        assert_eq!(shown["state"], "due", "{shown}");
    }
}

#[test]
fn a_folder_is_not_previewed_by_ai_before_reading_is_started() {
    let world = with_ai(vec![mail(1, APP, "Seeds", "Seeds are in.")], json!({}));
    world.act(
        "test_place",
        json!({"id": "t1", "reading": {"section": "reading", "headline": "Seeds are in"}}),
    );
    let shown = world.query(
        "folder_preview",
        json!({"name": "Garden", "about": "seeds"}),
    );
    assert_eq!(shown["noAi"], true, "{shown}");
    assert_eq!(shown["ready"], true);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(world.ai.asked.lock().unwrap().is_empty());
}

#[test]
fn a_minimum_is_never_taken_for_the_amount_owed() {
    let text = "Minimum amount due ₹200. Total due ₹4,000. Also ₹300 and ₹500. ₹250 minimum.";
    for (summary, amount) in [
        (
            "Minimum amount due ₹200, total due ₹4,000.",
            json!("₹4,000"),
        ),
        ("Pay at least the minimum of ₹200.", Value::Null),
        ("₹250 minimum, or all of ₹4,000.", json!("₹4,000")),
        ("It speaks of ₹300 and ₹500.", Value::Null),
    ] {
        let world = read(
            vec![mail(1, APP, "Bill", text)],
            json!({"place": "banking/to-pay", "summary": summary,
                "need": {"why": "money", "say": "Pay", "by": ""}}),
        );
        let facts = record(&world, "t1")["facts"].clone();
        let found = facts
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f[0] == "Amount")
            .map_or(Value::Null, |f| f[1].clone());
        assert_eq!(found, amount, "{summary}");
    }
}

#[test]
fn words_that_open_as_a_question_decide_nothing() {
    let world = read(vec![mail(1, APP, "Hello", "Hello.")], json!({}));
    *world.ai.script.lock().unwrap() = Some(Box::new(|_, _| {
        Ok(AiAnswer {
            value: Some(json!({"outcome": "done", "text": "Yes."})),
            ..AiAnswer::default()
        })
    }));
    for (n, words) in ["did they send it", "What's left here", "can I ignore this"]
        .iter()
        .enumerate()
    {
        world.act("say", json!({"id": "t1", "text": words}));
        until(|| {
            let shown = record(&world, "t1");
            (shown["said"].as_array()?.len() == 2 * (n + 1) && shown["asking"]["state"] == "idle")
                .then_some(())
        });
        let shown = record(&world, "t1");
        assert_eq!(shown["done"], false, "{words}");
        assert_eq!(shown["dropped"], false, "{words}");
    }
    // Said, not asked.
    world.act("say", json!({"id": "t1", "text": "Did it."}));
    assert_eq!(record(&world, "t1")["done"], true);
}
