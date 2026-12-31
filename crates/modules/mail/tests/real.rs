//! The shapes a trial over a real mailbox found the rules poor at, with invented names.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiRequest};

const BANK: &str = "Quill Bank <alerts@quillbank.example>";
const SHOP: &str = "Nordlys Store <orders@nordlys.example>";
const APP: &str = "Paylane <reminders@paylane.example>";

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(100 - n))
}

/// Connected and sorting, with no AI: codes and rules only.
fn ruled(messages: Vec<Message>) -> World {
    let world = World::connected(messages);
    world.act("sorting_on", Value::Null);
    world
}

fn saying(said: Value) -> Script {
    Box::new(move |request: &AiRequest, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                let mut one = json!({"n": n, "place": "unsure", "headline": "A note",
                    "detail": "Read by AI", "summary": "", "who": "", "facts": [],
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

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

/// Waits for what was to be placed to be placed.
fn placed(world: &World, id: &str) -> Value {
    until(|| Some(record(world, id)).filter(|r| !r["place"].is_null()))
}

fn needs(world: &World) -> Vec<Value> {
    world.query("inbox", Value::Null)["needs"]
        .as_array()
        .unwrap()
        .clone()
}

fn rows(world: &World, folder: &str) -> Vec<(String, Value)> {
    let view = world.query("folder", json!({ "id": folder }));
    let mut out = Vec::new();
    for section in view["sections"].as_array().unwrap() {
        for item in section["items"].as_array().unwrap() {
            out.push((section["id"].as_str().unwrap().into(), item.clone()));
        }
    }
    out
}

const CARD: &str = "Dear Customer,\nYour Quill Bank Credit Card XX6001 has been used for a \
    transaction of INR 100.00 on Dec 26, 2026 at 08:05:27. Info: UPI-700345921554-SHRIPAL. The \
    Available Credit Limit on your card is INR 99,269.02 and the total limit is INR 1,00,000.";
const SPENT: &str = "Rs.12,743.00 spent on your Quill Card ending 2834 at PAYGUIDINGLIGHTEDUC on \
    25/12/26.";

#[test]
fn a_card_alert_says_who_was_paid_and_how_much() {
    let world = ruled(vec![
        mail(1, BANK, "Transaction alert", CARD),
        mail(2, BANK, "Alert", SPENT),
    ]);
    for (id, who, amount, card) in [
        ("t1", "Shripal", "₹100", "6001"),
        ("t2", "Payguidinglighteduc", "₹12,743", "2834"),
    ] {
        let shown = placed(&world, id);
        assert_eq!(shown["headline"], who, "{shown}");
        assert_eq!(shown["detail"], "", "{shown}");
        assert_eq!(shown["facts"][0], json!(["Amount", amount]), "{shown}");
        assert!(shown["facts"].to_string().contains(card), "{shown}");
    }
    let found = rows(&world, "banking");
    assert!(
        found.iter().all(|(_, i)| i["direction"] == "out"),
        "{found:?}"
    );
}

#[test]
fn an_order_is_one_thing_named_by_what_was_bought() {
    let body = |state: &str| {
        format!(
            "Your Orders Your Account Buy Again\nYour package {state}.\nOrder # \
                 \u{202b}403-3048131-1237141Track package\nTotal INR 2,480.00"
        )
    };
    let world = ruled(vec![
        mail(
            1,
            SHOP,
            "Ordered: \"Nordlys Glass Jars...\"",
            &body("was ordered"),
        ),
        mail(
            2,
            SHOP,
            "Shipped: \u{201c}Nordlys Glass Jars...\u{201d}",
            &body("was shipped"),
        ),
        mail(
            3,
            SHOP,
            "Delivered: \"Nordlys Glass Jars...\"",
            &body("was delivered"),
        ),
    ]);
    placed(&world, "t1");
    let shown = until(|| {
        let found = rows(&world, "shopping");
        (found.len() == 1 && found[0].1["count"] == 3).then(|| found[0].clone())
    });
    assert_eq!(shown.0, "shopping/delivered", "{shown:?}");
    assert_eq!(shown.1["headline"], "Nordlys Glass Jars delivered");
    assert_eq!(shown.1["detail"], "");
    assert_eq!(shown.1["amount"], "₹2,480");
    assert!(
        shown.1["facts"]
            .to_string()
            .contains("403-3048131-1237141\""),
        "{shown:?}"
    );
    assert!(needs(&world).is_empty());
}

#[test]
fn what_a_rule_cannot_say_whole_goes_to_ai_and_keeps_what_the_rule_is_sure_of() {
    let text = "Rs 500.00 was debited from account XX1234.";
    let world = read(
        vec![mail(1, BANK, "Alert", text)],
        json!({"place": "banking/offers", "headline": "Water bill paid",
            "facts": [{"name": "Amount", "value": "Rs 500.00"}]}),
    );
    let asked = world.ai.asked.lock().unwrap().len();
    assert_eq!(asked, 1);
    let shown = record(&world, "t1");
    assert_eq!(shown["headline"], "Water bill paid", "{shown}");
    assert_eq!(shown["place"], "banking/payments", "the rule's");
    assert_eq!(shown["facts"][0], json!(["Amount", "₹500"]), "{shown}");

    let bare = ruled(vec![mail(1, BANK, "Alert", text)]);
    let shown = placed(&bare, "t1");
    assert_eq!(shown["headline"], "₹500 debited");
    assert_eq!(rows(&bare, "banking")[0].1["detail"], "");
}

#[test]
fn a_need_never_says_the_subject_and_an_order_placed_is_none() {
    let world = read(
        vec![mail(1, APP, "Action needed on your file", "Please look.")],
        json!({"place": "people", "headline": "", "detail": "",
            "need": {"why": "person", "say": "", "by": ""}}),
    );
    assert_eq!(needs(&world)[0]["need"]["say"], "Reply");
    let order = read(
        vec![mail(1, SHOP, "Thank you", "We have your order.")],
        json!({"place": "shopping/arriving", "state": "ordered",
            "need": {"why": "news", "say": "Order placed", "by": ""}}),
    );
    assert!(needs(&order).is_empty());
}

#[test]
fn a_sender_with_no_name_is_called_by_its_domain() {
    let world = ruled(vec![mail(
        1,
        "credit_cards@quill.bank.example.in",
        "Note",
        "Hello.",
    )]);
    world.act(
        "test_place",
        json!({"id": "t1", "reading": {"section": "reading"}}),
    );
    let other = ruled(vec![mail(
        1,
        "credit_cards@quill.bank.in",
        "Note",
        "Hello.",
    )]);
    other.act(
        "test_place",
        json!({"id": "t1", "reading": {"section": "reading"}}),
    );
    assert_eq!(rows(&other, "reading")[0].1["who"], "QUILL Bank");
}

#[test]
fn one_bill_from_two_senders_is_one_need_which_its_payment_closes() {
    let statement = "Your credit card XX6001 statement. Total amount due: Rs 8,400.00. Due date: \
                     05/01/2027.";
    let reminder = "Your card bill. Amount due: INR 8,400. Due date: 05/01/2027.";
    let paid = "We have received your payment of Rs 8,400 towards your credit card ending 6001.";
    let world = ruled(vec![
        mail(1, BANK, "Card statement", statement),
        mail(2, APP, "Bill reminder", reminder),
    ]);
    until(|| (needs(&world).len() == 1 && needs(&world)[0]["count"] == 2).then_some(()));
    world
        .google()
        .add(mail(3, APP, "Payment received", paid).ago(0));
    world.check_until(|| needs(&world).is_empty().then_some(()));
    // The payment read first.
    let before = ruled(vec![
        mail(1, BANK, "Card statement", statement),
        mail(2, APP, "Payment received", paid),
    ]);
    placed(&before, "t1");
    placed(&before, "t2");
    assert!(needs(&before).is_empty(), "{:?}", needs(&before));
}

#[test]
fn old_bills_old_warnings_and_read_news_stop_needing() {
    let day = 24 * 60;
    let world = ruled(vec![
        mail(1, BANK, "Check access 1", "Hello.").ago(3 * day),
        mail(2, BANK, "Check access 2", "Hello.").ago(2 * day),
        mail(3, BANK, "Check access 3", "Hello.").ago(day),
        mail(4, APP, "Late", "Hello.").ago(20 * day),
        mail(5, APP, "Later", "Hello.").ago(day),
        mail(6, SHOP, "Sorry", "Hello.").ago(day),
    ]);
    let place = |id: &str, reading: Value| {
        world.act("test_place", json!({"id": id, "reading": reading}));
    };
    for id in ["t1", "t2", "t3"] {
        place(
            id,
            json!({"section": "accounts/signins",
            "need": {"why": "news", "say": "Check access", "by": null}}),
        );
    }
    // Due more than 7 days ago; and one that a newer mail calls overdue.
    place(
        "t4",
        json!({"section": "banking/to-pay",
        "need": {"why": "money", "say": "Pay", "by": "2026-12-10"}}),
    );
    place(
        "t5",
        json!({"section": "banking/to-pay", "headline": "Card payment overdue",
        "need": {"why": "money", "say": "Overdue", "by": "2026-12-10"}}),
    );
    place(
        "t6",
        json!({"section": "jobs/applications",
        "need": {"why": "news", "say": "Rejected", "by": null}}),
    );
    let ids = || {
        let mut ids: Vec<String> = needs(&world)
            .iter()
            .map(|i| i["id"].as_str().unwrap().into())
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(), ["t3", "t5", "t6"]);
    world.act("opened", json!({"id": "t6"}));
    assert_eq!(ids(), ["t3", "t5"]);
}

#[test]
fn what_is_not_read_yet_is_not_unsure() {
    let day = 24 * 60;
    let world = ruled(vec![
        mail(1, APP, "Old", "Hello.").ago(5 * day),
        mail(2, APP, "New", "Hello."),
        mail(3, APP, "Doubt", "Hello."),
    ]);
    world.act("test_place", json!({"id": "t3", "reading": {}}));
    let inbox = world.query("inbox", Value::Null);
    let ids = |key: &str| -> Vec<Value> {
        inbox[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].clone())
            .collect()
    };
    assert_eq!(ids("unsure"), [json!("t3")]);
    // With no AI they are unsorted, however old.
    assert_eq!(ids("unsortedYet"), [json!("t2"), json!("t1")]);
    assert_eq!(
        (&inbox["unsorted"], &inbox["waiting"]),
        (&json!(2), &json!(0))
    );
}

#[test]
fn an_invitations_phone_pin_is_no_code() {
    let text = "You are invited to an interview on Monday at 11:00.\nJoin by phone\n(US) \
                +1 475-555-0100 PIN: 635190039#\nOr call +1 475-555-0101, PIN is 6351900#";
    let world = read(vec![mail(1, APP, "Interview invitation", text)], json!({}));
    let asked = world.ai.asked.lock().unwrap().len();
    assert_eq!(asked, 1);
}

#[test]
fn a_folders_line_counts_and_adds() {
    let world = ruled(vec![
        mail(1, BANK, "Alert", SPENT),
        mail(2, BANK, "Alert", CARD),
    ]);
    placed(&world, "t1");
    placed(&world, "t2");
    let overview = world.query("overview", Value::Null);
    let banking = overview["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "banking")
        .unwrap()
        .clone();
    assert_eq!(banking["line"], "2 payments, ₹12,843");
}
