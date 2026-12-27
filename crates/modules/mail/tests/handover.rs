//! What Mail hands to a module that the user allowed to get sign-up codes, against a Google of
//! our own. Every name and number here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode};

const FROM: &str = "Globex Careers <no-reply@globex.example>";

/// A mail with a code, five minutes old.
fn code(id: &str) -> Message {
    Message::new(
        id,
        &format!("t-{id}"),
        FROM,
        "Your verification code",
        "Your verification code is 482913.",
    )
    .ago(5)
}

/// Mail connected, with a module beside it that the user has allowed to get codes.
fn allowed(messages: Vec<Message>) -> World {
    let mut world = World::new(messages);
    world.asker = Some(Arc::default());
    world.start();
    world.connect();
    world.ready();
    allow(&world);
    world
}

fn allow(world: &World) {
    world.call(
        "module_setting_set",
        json!({"id": "apply", "key": "mail_codes", "value": true}),
    );
}

fn ask(world: &World, input: Value) -> Result<Value, AppError> {
    let ctx = world
        .asker
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .clone()
        .unwrap();
    let (done, answered) = mpsc::channel();
    ctx.offers().ask(
        "mail",
        "recent_mails",
        input,
        Duration::from_secs(20),
        move |result| done.send(result).unwrap(),
    )?;
    answered.recv_timeout(Duration::from_secs(25)).unwrap()
}

/// What arrived in the last half hour.
fn list(world: &World) -> Result<Vec<Value>, AppError> {
    let answer = ask(world, json!({"since": NOW - 30 * 60}))?;
    Ok(answer["mails"].as_array().unwrap().clone())
}

fn ids(mails: &[Value]) -> Vec<&str> {
    mails.iter().map(|m| m["id"].as_str().unwrap()).collect()
}

fn handed(world: &World) -> Vec<String> {
    world
        .activity()
        .iter()
        .filter(|e| e["title"] == "Handed a mail to Auto Apply")
        .map(|e| e["detail"].as_str().unwrap().into())
        .collect()
}

#[test]
fn the_list_gives_who_and_what_about_and_records_nothing() {
    let world = allowed(vec![code("c1")]);
    let before = world.google().log.len();
    assert_eq!(
        list(&world).unwrap(),
        [json!({
            "id": "c1",
            "sender": "Globex Careers <no-reply@globex.example>",
            "subject": "Your verification code",
            "at": NOW - 5 * 60,
        })]
    );
    assert!(handed(&world).is_empty());
    // Only the headers were asked for.
    let asked: Vec<_> = world.google().log[before..].to_vec();
    assert!(
        asked.iter().all(|line| !line.contains("format=full")),
        "{asked:?}"
    );
}

#[test]
fn whoever_it_is_from_it_is_listed() {
    let world = allowed(vec![
        code("a").header("From", "a@evil.example"),
        code("g").header("From", "no-reply@google.com").ago(6),
    ]);
    assert_eq!(ids(&list(&world).unwrap()), ["a", "g"]);
}

#[test]
fn a_mail_in_spam_counts_and_the_users_own_drafts_and_trash_do_not() {
    let world = allowed(vec![
        code("spam").labels(&["SPAM"]),
        code("trash").labels(&["TRASH"]),
        code("draft").labels(&["DRAFT"]),
        code("sent").labels(&["SENT"]),
    ]);
    assert_eq!(ids(&list(&world).unwrap()), ["spam"]);
}

#[test]
fn only_mail_that_arrived_since_then_is_listed() {
    let world = allowed(vec![code("old").ago(31), code("new").ago(29)]);
    assert_eq!(ids(&list(&world).unwrap()), ["new"]);
}

#[test]
fn at_most_five_newest_first_and_no_more_is_fetched() {
    let world = allowed((1..=7).map(|n| code(&format!("m{n}")).ago(n)).collect());
    let before = world.google().count("format=metadata");
    assert_eq!(ids(&list(&world).unwrap()), ["m1", "m2", "m3", "m4", "m5"]);
    assert_eq!(world.google().count("format=metadata") - before, 5);
}

#[test]
fn without_an_account_or_a_network_it_says_why() {
    let mut world = World::new(vec![code("c")]);
    world.asker = Some(Arc::default());
    world.start();
    allow(&world);
    let error = list(&world).unwrap_err();
    assert_eq!(error.code, ErrorCode::Prerequisite);
    assert_eq!(error.message, "No Google account is connected in Mail.");
    let link = |world: &World| world.call("modules_list", Value::Null)[1]["links"][0].clone();
    assert_eq!(link(&world)["unavailable"], error.message);

    world.connect();
    world.ready();
    assert_eq!(link(&world)["unavailable"], Value::Null);
    world.google().failures.push_back((
        "GET /gmail/v1/users/me/messages?".into(),
        503,
        "GOOGLE-WORDS".into(),
    ));
    let error = list(&world).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(error.message, "Google is busy.");
    assert_eq!(list(&world).unwrap().len(), 1);
}

fn read(world: &World, id: &str) -> Value {
    ask(world, json!({"since": NOW - 30 * 60, "id": id})).unwrap()["mail"].clone()
}

#[test]
fn the_mail_picked_is_read_and_recorded_without_its_code() {
    let mail = code("c1")
        .header("Subject", "482913 is your Globex code (G-113355)")
        .html(
            "<p>Your code is <b>482913</b></p>\
             <p style=\"display:none\">HIDDEN 999999</p>\
             <table><tr><td>Code</td><td>482913</td></tr></table>\
             <p><a href=\"https://globex.example/verify?t=1&amp;u=2\">Verify your email</a></p>\
             <a href=\"mailto:help@globex.example\">Help</a>\
             <a href=\"javascript:alert(1)\">No</a>\
             <div style=\"display:none\"><a href=\"https://globex.example/hidden\">Verify</a></div>",
        );
    let world = allowed(vec![mail]);
    let before = world.google().log.len();
    assert_eq!(ids(&list(&world).unwrap()), ["c1"]);
    let mail = read(&world, "c1");
    assert_eq!(mail["id"], "c1");
    assert_eq!(mail["sender"], FROM);
    assert_eq!(mail["subject"], "482913 is your Globex code (G-113355)");
    assert_eq!(mail["at"], NOW - 5 * 60);
    let text = mail["text"].as_str().unwrap();
    assert!(text.contains("Your code is 482913"), "{text}");
    assert!(text.contains("Code 482913"), "cells are parted: {text}");
    assert!(!text.contains("999999"), "{text}");
    assert_eq!(
        mail["links"],
        json!([{"words": "Verify your email", "url": "https://globex.example/verify?t=1&u=2"}])
    );

    // Only read: nothing was marked or changed.
    let asked: Vec<_> = world.google().log[before..].to_vec();
    assert!(
        asked.iter().all(|line| line.starts_with("GET ")),
        "{asked:?}"
    );
    assert!(
        world
            .google()
            .labels_of("c1")
            .contains(&"UNREAD".to_string())
    );

    let recorded = "no-reply@globex.example: ••• is your Globex code •••";
    assert_eq!(handed(&world), [recorded]);
    let kept = World::bytes_of(&world.dir.path().join("data"), "activity.db");
    assert!(!kept.contains("482913") && !kept.contains("113355"));

    // The same mail may be read again.
    assert_eq!(read(&world, "c1")["id"], "c1");
    assert_eq!(handed(&world), [recorded, recorded]);
}

#[test]
fn there_is_no_mail_to_read_that_the_list_could_not_name() {
    let world = allowed(vec![
        code("old").ago(31),
        code("trash").labels(&["TRASH"]),
        code("draft").labels(&["DRAFT"]),
        code("sent").labels(&["SENT"]),
    ]);
    for id in ["old", "trash", "draft", "sent", "nothing", "", ".."] {
        assert_eq!(read(&world, id), Value::Null, "{id}");
    }
    assert!(handed(&world).is_empty());
}

#[test]
fn an_id_gmail_does_not_take_is_no_mail_and_other_faults_are_said() {
    let world = allowed(vec![code("c1")]);
    let refuse = |status| {
        world.google().failures.push_back((
            "GET /gmail/v1/users/me/messages/c1".into(),
            status,
            "GOOGLE-WORDS".into(),
        ));
    };
    refuse(400);
    assert_eq!(read(&world, "c1"), Value::Null);
    refuse(429);
    let error = ask(&world, json!({"since": NOW - 30 * 60, "id": "c1"})).unwrap_err();
    assert_eq!(error.message, "Google asked Talaria to slow down.");
    assert!(handed(&world).is_empty());
}

#[test]
fn an_address_written_out_is_a_link_also_in_an_html_mail() {
    let html = "<p>Open https://globex.example/activate?x=1&amp;y=2 to begin.</p>\
                <p>Or (https://globex.example/again).</p>\
                <p>Twice: https://globex.example/activate?x=1&amp;y=2</p>\
                <a href=\"https://globex.example/help\">Help</a> https://globex.example/help\
                <p style=\"display:none\">https://globex.example/hidden</p>";
    let world = allowed(vec![code("h").html(html)]);
    let mail = read(&world, "h");
    let text = mail["text"].as_str().unwrap();
    assert!(
        text.contains("https://globex.example/activate?x=1&y=2 to begin"),
        "{text}"
    );
    assert_eq!(
        mail["links"],
        json!([
            {"words": "Help", "url": "https://globex.example/help"},
            {"words": "", "url": "https://globex.example/activate?x=1&y=2"},
            {"words": "", "url": "https://globex.example/again"},
        ])
    );
}

#[test]
fn links_of_a_plain_mail_are_those_written_in_it() {
    let mail = Message::new(
        "p",
        "t-p",
        FROM,
        "Confirm",
        "Confirm your account: <https://globex.example/confirm/abc>.\n\
         Again:https://globex.example/confirm/abc, or http://globex.example/b!\n",
    )
    .ago(5);
    let world = allowed(vec![mail]);
    assert_eq!(
        read(&world, "p")["links"],
        json!([
            {"words": "", "url": "https://globex.example/confirm/abc"},
            {"words": "", "url": "http://globex.example/b"},
        ])
    );
}

#[cfg(feature = "invented")]
#[test]
fn the_invented_mailbox_has_a_code_and_a_written_link_waiting() {
    let mut world = World::new(Vec::new());
    world.asker = Some(Arc::default());
    world.invented = true;
    world.start();
    world.ready();
    allow(&world);
    // Whenever it is waited from, the mail has just arrived.
    let since = NOW + 60;
    let answer = ask(&world, json!({"since": since})).unwrap();
    let mails = answer["mails"].as_array().unwrap();
    let about: Vec<_> = mails
        .iter()
        .map(|m| {
            (
                m["sender"].as_str().unwrap(),
                m["subject"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        about,
        [
            (
                "Globex Careers <no-reply@globex.example>",
                "Your verification code"
            ),
            (
                "Initech Careers <no-reply@initech.example>",
                "Activate your account"
            ),
        ]
    );
    let open = |id: &Value| ask(&world, json!({"since": since, "id": id})).unwrap()["mail"].clone();
    let code = open(&mails[0]["id"]);
    assert_eq!(
        code["text"],
        "Your verification code is 482913. It works for ten minutes."
    );
    let link = open(&mails[1]["id"]);
    assert_eq!(
        link["links"],
        json!([{"words": "", "url": "https://jobs.initech.example/activate?token=invented"}])
    );
    assert_eq!(handed(&world).len(), 2);
}
