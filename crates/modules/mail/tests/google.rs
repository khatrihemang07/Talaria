//! Mail with a real engine, driven through `api::dispatch`, against a Google of our own.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn hello() -> Message {
    Message::new(
        "m1",
        "t1",
        "Priya Raman <priya@fieldnote.example>",
        "Interview on Tuesday?",
        "SECRET-BODY hello",
    )
}

fn thread_of(n: i64) -> Message {
    Message::new(
        &format!("m{n}"),
        &format!("t{n}"),
        "Jonas <jonas@weld.example>",
        &format!("Subject {n}"),
        "text",
    )
    .ago(n * 10)
}

/// The addresses a reply to a conversation shows.
fn shown(world: &World, id: &str, all: bool) -> Vec<String> {
    let talk = world.conversation(id);
    let people = talk[if all { "replyAll" } else { "replyTo" }]
        .as_array()
        .unwrap()
        .clone();
    people
        .iter()
        .map(|p| p["address"].as_str().unwrap().into())
        .collect()
}

fn reply(world: &World, id: &str, text: &str, all: bool) -> Value {
    json!({"id": id, "text": text, "all": all, "to": shown(world, id, all), "written": null})
}

fn delivery(world: &World, id: &str) -> String {
    let talk = world.conversation(id);
    let last = talk["messages"].as_array().unwrap().last().unwrap();
    last["delivery"]["state"].as_str().unwrap().into()
}

fn mails(world: &World, id: &str) -> usize {
    world.conversation(id)["messages"].as_array().unwrap().len()
}

fn wait_sent(world: &World, id: &str) {
    until(|| (delivery(world, id) == "sent" && world.google().sent.len() == 1).then_some(()));
    until(|| world.try_call("activity_page", json!({})).ok());
}

#[test]
fn the_first_load_takes_every_page_and_leaves_out_drafts_spam_and_trash() {
    let mut messages: Vec<_> = (1..=7).map(thread_of).collect();
    messages.push(thread_of(8).labels(&["SPAM"]));
    messages.push(thread_of(9).labels(&["TRASH"]));
    messages.push(thread_of(10).labels(&["DRAFT"]));
    let world = World::connected(messages);
    assert_eq!(world.ids("all"), ["t1", "t2", "t3", "t4", "t5", "t6", "t7"]);
    assert!(world.google().count("GET /gmail/v1/users/me/threads?") >= 5);
    let list = world.list("inbox");
    assert_eq!(list["unread"], 7);
    assert_eq!(list["mailbox"]["address"], ME);
    assert_eq!(list["mailbox"]["checkedAt"], "2026-12-26T10:20");
    let home = world.call("home", Value::Null);
    assert_eq!(home["figures"][0]["figure"]["value"], "7");
}

#[test]
fn changes_come_by_history_and_old_conversations_leave() {
    let world = World::connected(vec![thread_of(1), thread_of(2).ago(29 * 24 * 60)]);
    assert_eq!(world.ids("all"), ["t1", "t2"]);
    let loads = world.google().count("GET /gmail/v1/users/me/threads?max");
    world.google().add(thread_of(3).ago(1));
    world.check_until(|| (world.ids("all") == ["t3", "t1", "t2"]).then_some(()));
    assert_eq!(
        world.google().count("GET /gmail/v1/users/me/threads?max"),
        loads,
        "no full load"
    );
    world.now.fetch_add(2 * 24 * 60 * 60, Ordering::SeqCst);
    world.check_until(|| (world.ids("all") == ["t3", "t1"]).then_some(()));
}

#[test]
fn history_that_is_gone_loads_everything_again() {
    let world = World::connected(vec![thread_of(1), thread_of(2)]);
    {
        let mut google = world.google();
        google.messages.remove(0);
        google.add(thread_of(3).ago(1));
        google.forget_history();
    }
    world.check_until(|| (world.ids("all") == ["t3", "t2"]).then_some(()));
    world.ready();
}

#[test]
fn read_marks_are_sent_together_and_recorded_only_once_accepted() {
    let world = World::connected(vec![thread_of(1), thread_of(2), thread_of(3)]);
    world
        .google()
        .failures
        .push_back(("batchModify".into(), 503, "{}".into()));
    for id in ["t1", "t2", "t3"] {
        world.act("opened", json!({ "id": id }));
    }
    assert_eq!(world.list("inbox")["unread"], 0, "shown at once");
    assert!(
        !world.titles().iter().any(|t| t.contains("read")),
        "not yet accepted"
    );
    until(|| (world.titles()[0] == "Marked 3 conversations read").then_some(()));
    assert_eq!(
        world.google().count("batchModify"),
        2,
        "one refused with 503, one accepted"
    );
    assert_eq!(world.google().labels_of("m1"), ["INBOX"]);
    world.google().add(thread_of(4).ago(1));
    world.check_until(|| (world.ids("all").len() == 4).then_some(()));
    world.act("opened", json!({"id": "t4"}));
    until(|| (world.titles()[0] == "Marked read").then_some(()));
    assert_eq!(world.activity()[0]["detail"], "Jonas, Subject 4");
}

#[test]
fn a_refusal_is_not_tried_again() {
    let world = World::connected(vec![thread_of(1)]);
    world
        .google()
        .failures
        .push_back(("threads/t1/modify".into(), 400, "{}".into()));
    world.act("archive", json!({"id": "t1"}));
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be changed".to_string())
            .then_some(())
    });
    thread::sleep(Duration::from_millis(200));
    assert_eq!(world.google().count("threads/t1/modify"), 1);
    until(|| (world.ids("inbox") == ["t1"]).then_some(()));
}

#[test]
fn a_rate_limit_is_waited_out() {
    let world = World::connected(vec![thread_of(1)]);
    {
        let mut google = world.google();
        google
            .failures
            .push_back(("modify".into(), 429, "{}".into()));
        google.failures.push_back((
            "modify".into(),
            403,
            r#"{"reason":"userRateLimitExceeded"}"#.into(),
        ));
        google
            .failures
            .push_back(("modify".into(), 500, "{}".into()));
    }
    world.act("archive", json!({"id": "t1"}));
    until(|| (world.google().labels_of("m1") == ["UNREAD"]).then_some(()));
    assert_eq!(world.google().count("threads/t1/modify"), 4);
}

#[test]
fn archiving_can_be_undone_also_after_a_restart() {
    let mut world = World::connected(vec![hello()]);
    let outcome = world.act("archive", json!({"id": "t1"}));
    assert_eq!(world.ids("inbox"), Vec::<String>::new());
    assert_eq!(world.activity()[0]["title"], "Archived");
    assert_eq!(
        world.activity()[0]["detail"],
        "Priya Raman, Interview on Tuesday?"
    );
    until(|| (!world.google().labels_of("m1").contains(&"INBOX".into())).then_some(()));
    world.start();
    world.undo(&outcome).unwrap();
    assert_eq!(world.ids("inbox"), ["t1"]);
    until(|| {
        world
            .google()
            .labels_of("m1")
            .contains(&"INBOX".into())
            .then_some(())
    });
}

#[test]
fn a_reply_carries_its_thread_and_goes_to_the_right_people() {
    let first = hello()
        .header(
            "To",
            "Sam <SAM@example.com>, Daniel <daniel@fieldnote.example>",
        )
        .header("Cc", "daniel@fieldnote.example, mei@fieldnote.example")
        .header("Reply-To", "Hiring <jobs@fieldnote.example>")
        .header("References", "<r0@x>")
        .ago(120);
    let mine = Message::new("m2", "t1", ME, "Re: Interview on Tuesday?", "yes")
        .header("To", "jobs@fieldnote.example")
        .header("References", "<r0@x> <m1@mail.example.com>")
        .labels(&["SENT"]);
    let world = World::connected(vec![first, mine]);
    let talk = world.conversation("t1");
    let addresses = |key: &str| -> Vec<String> {
        talk[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["address"].as_str().unwrap().into())
            .collect()
    };
    assert_eq!(addresses("replyTo"), ["jobs@fieldnote.example"]);
    assert_eq!(
        addresses("replyAll"),
        [
            "jobs@fieldnote.example",
            "daniel@fieldnote.example",
            "mei@fieldnote.example"
        ]
    );
    let outcome = world.act(
        "reply",
        reply(&world, "t1", "See you then.\nSECRET-REPLY", true),
    );
    assert_eq!(
        outcome["message"],
        "Sending to Hiring <jobs@fieldnote.example>, Daniel, mei@fieldnote.example."
    );
    wait_sent(&world, "t1");
    let raw = world.google().sent[0].clone();
    for wanted in [
        "From: \"Sam Reed\" <sam@example.com>\r\n",
        "To: \"Hiring\" <jobs@fieldnote.example>,\r\n \"Daniel\" <daniel@fieldnote.example>,\r\n mei@fieldnote.example\r\n",
        "Subject: Re: Interview on Tuesday?\r\n",
        "In-Reply-To: <m2@mail.example.com>\r\n",
        "References: <r0@x>\r\n <m1@mail.example.com>\r\n <m2@mail.example.com>\r\n",
    ] {
        assert!(raw.contains(wanted), "{wanted:?} in {raw}");
    }
    assert_eq!(world.google().count("\"threadId\":\"t1\""), 1);
    assert_eq!(mails(&world, "t1"), 3, "the held copy made way for Gmail's");
    assert_eq!(world.titles()[0], "Replied");
}

#[test]
fn a_send_can_be_taken_back_and_then_nothing_leaves() {
    let world = World::connected(vec![hello()]);
    let outcome = world.act("reply", reply(&world, "t1", "Never mind.", false));
    assert_eq!(delivery(&world, "t1"), "waiting");
    assert_eq!(world.google().count("drafts"), 0);
    world.undo(&outcome).unwrap();
    thread::sleep(Duration::from_millis(900));
    assert_eq!(delivery(&world, "t1"), "held", "kept with its text");
    assert_eq!(world.google().count("drafts"), 0);
    let mail = world.conversation("t1")["messages"][1]["id"].clone();
    world.act("discard_unsent", json!({ "id": mail }));
    assert_eq!(mails(&world, "t1"), 1);

    let late = world.act("reply", reply(&world, "t1", "Yes.", false));
    wait_sent(&world, "t1");
    not_found(&world.undo(&late).unwrap_err());
}

#[test]
fn a_mail_waiting_when_talaria_quit_goes_out_at_the_next_start() {
    let mut world = World::connected(vec![hello()]);
    world.act("reply", reply(&world, "t1", "Yes.", false));
    world.quit();
    assert!(world.google().sent.is_empty());
    world.start();
    wait_sent(&world, "t1");
    assert_eq!(mails(&world, "t1"), 2);
}

fn exactly_once(world: &World, id: &str) {
    until(|| (delivery(world, id) == "sent").then_some(()));
    thread::sleep(Duration::from_millis(400));
    assert_eq!(world.google().sent.len(), 1, "{:#?}", world.google().log);
    until(|| (mails(world, id) == 2).then_some(()));
    assert!(!world.titles().contains(&"Not sent".to_string()));
}

#[test]
fn a_send_whose_answer_is_lost_is_not_sent_twice() {
    let world = World::connected(vec![hello()]);
    world.google().lose.push("drafts/send".into());
    world.act("reply", reply(&world, "t1", "Yes.", false));
    exactly_once(&world, "t1");
    assert_eq!(world.google().count("POST /gmail/v1/users/me/drafts?"), 1);
    assert_eq!(world.google().count("drafts/send"), 2);
}

#[test]
fn a_lost_send_is_found_even_when_gmail_replaced_our_id_and_across_a_restart() {
    let mut world = World::connected(vec![hello()]);
    world.pace.retry = Duration::from_secs(30);
    world.start();
    {
        let mut google = world.google();
        google.lose.push("drafts/send".into());
        google.rewrite_ids = true;
    }
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (world.google().sent.len() == 1).then_some(()));
    thread::sleep(Duration::from_millis(100));
    world.pace.retry = Duration::from_millis(30);
    world.start();
    exactly_once(&world, "t1");
}

#[test]
fn a_draft_whose_answer_is_lost_is_found_and_not_made_again() {
    let world = World::connected(vec![hello()]);
    world
        .google()
        .lose
        .push("POST /gmail/v1/users/me/drafts?".into());
    world.act("reply", reply(&world, "t1", "Yes.", false));
    exactly_once(&world, "t1");
    assert_eq!(world.google().count("POST /gmail/v1/users/me/drafts?"), 1);
}

#[test]
fn a_new_mail_whose_answers_are_lost_is_sent_once() {
    let world = World::connected(vec![hello()]);
    {
        let mut google = world.google();
        google.lose.push("POST /gmail/v1/users/me/drafts?".into());
        google.lose.push("drafts/send".into());
    }
    world.act(
        "send",
        json!({"to": "jo@example.com", "subject": "Grüße", "body": "Hallo"}),
    );
    until(|| {
        (world
            .ids("all")
            .first()
            .is_some_and(|id| id.starts_with("new-")))
        .then_some(())
    });
    thread::sleep(Duration::from_millis(400));
    assert_eq!(world.google().sent.len(), 1);
    assert_eq!(world.ids("all").len(), 2);
    assert_eq!(mails(&world, &world.ids("all")[0]), 1);
    assert!(world.google().sent[0].contains("Subject: =?UTF-8?B?"));
}

#[test]
fn a_draft_is_never_shown() {
    let mut world = World::connected(vec![hello()]);
    world.pace.retry = Duration::from_secs(30);
    world.start();
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 503, "{}".into()));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (world.google().count("drafts/send") == 1).then_some(()));
    world.google().touch("t1");
    let checks = world.google().count("history");
    world.check_until(|| (world.google().count("history") > checks).then_some(()));
    thread::sleep(Duration::from_millis(100));
    assert_eq!(
        mails(&world, "t1"),
        2,
        "the held copy, not the draft beside it"
    );
}

#[test]
fn a_refused_send_is_kept_and_can_be_sent_again_or_discarded() {
    let world = World::connected(vec![hello()]);
    world.google().failures.push_back((
        "drafts/send".into(),
        400,
        r#"{"error":"GOOGLE-WORDS"}"#.into(),
    ));
    world.act("reply", reply(&world, "t1", "SECRET-REPLY", false));
    until(|| (delivery(&world, "t1") == "failed").then_some(()));
    until(|| (world.titles()[0] == "Not sent").then_some(()));
    assert_eq!(world.list("inbox")["rows"][0]["unsent"], true);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(
        world.google().count("drafts/send"),
        1,
        "no retry after a refusal"
    );
    let mail = world.conversation("t1")["messages"][1]["id"].clone();
    world.act("send_again", json!({ "id": mail }));
    wait_sent(&world, "t1");

    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    world.act("reply", reply(&world, "t1", "Again.", false));
    until(|| (delivery(&world, "t1") == "failed").then_some(()));
    let mail = world.conversation("t1")["messages"][2]["id"].clone();
    world.act("discard_unsent", json!({ "id": mail }));
    assert_eq!(mails(&world, "t1"), 2);
    until(|| (world.google().count("DELETE /gmail/v1/users/me/drafts/") == 1).then_some(()));
}

#[test]
fn a_draft_gone_before_any_try_is_a_failure_and_not_success() {
    let world = World::connected(vec![hello()]);
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 404, "{}".into()));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (delivery(&world, "t1") == "failed").then_some(()));
    assert!(world.google().sent.is_empty());
}

#[test]
fn a_header_cannot_be_injected_by_what_is_typed() {
    let world = World::connected(vec![
        hello().header("Subject", "Hi\r\nBcc: evil@example.com"),
    ]);
    for to in [
        "a@example.com\r\nBcc: evil@example.com",
        "a@example.com, nobody",
        "",
    ] {
        let refused = world.try_act("send", json!({"to": to, "subject": "x", "body": "y"}));
        assert_eq!(refused.unwrap_err().code, ErrorCode::Validation, "{to:?}");
    }
    world.act(
        "send",
        json!({"to": "a@example.com", "subject": "x\r\nBcc: evil@example.com", "body": "y"}),
    );
    until(|| (world.google().sent.len() == 1).then_some(()));
    assert!(!world.google().sent[0].contains("\r\nBcc"));
}

#[test]
fn a_call_does_not_wait_for_google() {
    let world = World::connected(vec![hello(), thread_of(2)]);
    world.google().delay = Duration::from_secs(2);
    world.act("check_now", Value::Null);
    let start = Instant::now();
    world.act("opened", json!({"id": "t1"}));
    world.act("archive", json!({"id": "t2"}));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    world.call("home", Value::Null);
    world.list("all");
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn a_sign_in_google_drops_keeps_the_mail_and_the_outbox_until_connected_again() {
    let mut world = World::connected(vec![hello()]);
    world.google().refresh_refused = true;
    // The token of the hour is only in memory.
    world.start();
    until(|| (world.status()["state"] == "signed_out").then_some(()));
    assert_eq!(world.ids("all"), ["t1"]);
    let refused = world
        .try_act("reply", reply(&world, "t1", "Yes.", false))
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Prerequisite);

    let nth = world.opened.lock().unwrap().len();
    world.google().address = "other@example.com".into();
    world.act("connect", json!({ "client": CLIENT }));
    let page = world.sign_in_page(nth);
    let (_, said) = World::come_back(
        &page,
        &format!("code=good&state={}", World::state_of(&page)),
    );
    assert!(
        said.contains("Disconnect it before connecting another account"),
        "{said}"
    );
    until(|| (world.status()["state"] == "signed_out").then_some(()));
    assert!(
        world.status()["reason"]
            .as_str()
            .unwrap()
            .contains("Disconnect it")
    );
    assert_eq!(world.google().count("revoke"), 0);

    world.google().address = ME.into();
    world.google().refresh_refused = false;
    world.connect();
    world.ready();
    world.act("reply", reply(&world, "t1", "Yes.", false));
    wait_sent(&world, "t1");
}

#[test]
fn connecting_uses_pkce_and_state_and_records_it() {
    let mut world = World::new(vec![hello()]);
    world.start();
    assert_eq!(world.status()["state"], "disconnected");
    world.act("connect", json!({ "client": CLIENT }));
    assert_eq!(world.status()["state"], "connecting");
    let page = world.sign_in_page(0);
    for wanted in [
        "code_challenge_method=S256",
        "access_type=offline",
        "gmail.modify",
    ] {
        assert!(page.contains(wanted), "{page}");
    }
    assert_eq!(World::come_back(&page, "code=good&state=wrong").0, 400);
    assert_eq!(
        world.status()["state"],
        "connecting",
        "another's page ends nothing"
    );
    let (status, said) = World::come_back(
        &page,
        &format!("code=good&state={}", World::state_of(&page)),
    );
    assert_eq!(status, 200);
    assert!(said.contains("Connected.") && said.contains("Return to Talaria"));
    world.ready();
    assert_eq!(world.ids("all"), ["t1"]);
    assert_eq!(world.titles()[0], "Connected");
    assert_eq!(world.activity()[0]["detail"], ME);
    let exchange = world
        .google()
        .log
        .iter()
        .find(|l| l.contains("authorization_code"))
        .cloned()
        .unwrap();
    let verifier = value_of(exchange.split(' ').nth(2).unwrap(), "code_verifier");
    let challenge = value_of(page.split_once('?').unwrap().1, "code_challenge");
    let digest = <sha2::Sha256 as sha2::Digest>::digest(verifier.as_bytes());
    assert_eq!(
        base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, digest),
        challenge
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let secrets = std::fs::metadata(world.module_dir().join("google.json")).unwrap();
        assert_eq!(secrets.permissions().mode() & 0o777, 0o600);
    }
}

/// Why the last try to connect did not work, once there is a reason.
fn refused_for(world: &World) -> String {
    until(|| world.status()["reason"].as_str().map(Into::into))
}

fn try_connect(world: &World) -> String {
    let nth = world.opened.lock().unwrap().len();
    world.act("connect", json!({ "client": CLIENT }));
    assert_eq!(world.status(), json!({"state": "connecting"}));
    let page = world.sign_in_page(nth);
    World::come_back(
        &page,
        &format!("code=good&state={}", World::state_of(&page)),
    )
    .1
}

#[test]
fn a_web_client_a_missing_permission_and_a_slow_user_are_refused() {
    let mut world = World::new(vec![]);
    world.pace.sign_in = Duration::from_millis(400);
    world.start();
    assert_eq!(
        world.status(),
        json!({"state": "disconnected", "reason": null})
    );
    let web = world.try_act("connect", json!({"client": r#"{"web":{"client_id":"x"}}"#}));
    assert!(web.unwrap_err().message.contains("Desktop app"));
    assert!(
        world
            .try_act("connect", json!({"client": "nonsense"}))
            .is_err()
    );

    world.google().scope = "openid".into();
    assert!(try_connect(&world).contains("Not connected"));
    assert!(refused_for(&world).contains("leave that box ticked"));
    assert!(!world.module_dir().join("google.json").exists());
    assert_eq!(world.google().count("revoke"), 0);

    // The next try starts clean, and runs out of time.
    world.act("connect", json!({ "client": CLIENT }));
    assert_eq!(world.status(), json!({"state": "connecting"}));
    assert_eq!(refused_for(&world), "Signing in took too long.");
    // Kept over a restart, and cleared by a cancel.
    world.start();
    assert_eq!(world.status()["reason"], "Signing in took too long.");
    world.act("connect", json!({ "client": CLIENT }));
    world.act("connect_cancel", Value::Null);
    assert_eq!(
        world.status(),
        json!({"state": "disconnected", "reason": null})
    );
}

#[test]
fn a_network_error_while_connecting_is_said_plainly() {
    let mut world = World::new(vec![]);
    world.start();
    world
        .google()
        .failures
        .push_back(("/token".into(), 503, "GOOGLE-WORDS".into()));
    try_connect(&world);
    assert_eq!(refused_for(&world), "Google did not accept the sign-in.");
    world.google().lose.push("POST /token".into());
    try_connect(&world);
    assert_eq!(refused_for(&world), "Google could not be reached.");
}

const API_OFF: &str =
    r#"{"error":{"errors":[{"reason":"accessNotConfigured"}],"message":"GOOGLE-WORDS"}}"#;
const SERVICE_OFF: &str = r#"{"error":{"details":[{"reason":"SERVICE_DISABLED"}]}}"#;

#[test]
fn an_api_that_is_off_is_said_while_connecting() {
    let mut world = World::new(vec![hello()]);
    world.start();
    for body in [API_OFF, SERVICE_OFF] {
        world
            .google()
            .failures
            .push_back(("profile".into(), 403, body.into()));
        try_connect(&world);
        assert_eq!(
            refused_for(&world),
            "The Gmail API is off in your Google project. Turn it on there, wait a minute. \
             Then connect again."
        );
    }
}

#[test]
fn an_api_turned_off_later_is_waited_out_and_nothing_is_dropped() {
    let world = World::connected(vec![hello()]);
    {
        let mut google = world.google();
        for _ in 0..3 {
            google
                .failures
                .push_back(("drafts".into(), 403, API_OFF.into()));
            google
                .failures
                .push_back(("modify".into(), 403, SERVICE_OFF.into()));
        }
        google
            .failures
            .push_back(("history".into(), 403, API_OFF.into()));
    }
    world.act("check_now", Value::Null);
    until(|| (world.status()["state"] == "behind").then_some(()));
    assert!(
        world.status()["reason"]
            .as_str()
            .unwrap()
            .starts_with("The Gmail API is off")
    );
    world.act("reply", reply(&world, "t1", "Yes.", false));
    world.act("archive", json!({"id": "t1"}));
    wait_sent(&world, "t1");
    until(|| (!world.google().labels_of("m1").contains(&"INBOX".into())).then_some(()));
    assert!(!world.titles().contains(&"Not sent".to_string()));
    assert!(
        !world
            .titles()
            .contains(&"Mail could not be changed".to_string())
    );
}

#[test]
fn a_new_mails_old_id_still_opens_it_also_after_a_restart() {
    let mut world = World::connected(vec![hello()]);
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 503, "{}".into()));
    let outcome = world.act(
        "send",
        json!({"to": "jo@example.com", "subject": "New", "body": "Hi"}),
    );
    let old = outcome["undo"]["token"]
        .as_str()
        .unwrap()
        .replace("send:", "");
    let new = until(|| {
        world
            .ids("all")
            .into_iter()
            .find(|id| id.starts_with("new-"))
    });
    for _ in 0..2 {
        assert_eq!(world.conversation(&old)["id"], new.as_str());
        world.act("opened", json!({ "id": old }));
        let late = world.undo(&outcome);
        assert!(late.is_err(), "it has been sent");
        world.start();
    }
}

#[test]
fn a_fault_while_sending_leaves_the_mail_to_go_out_once() {
    let mut world = World::connected(vec![hello()]);
    let broken = Arc::new(AtomicBool::new(false));
    let now = world.now.clone();
    let flag = broken.clone();
    world.clock = Some(Arc::new(move || {
        // The time of the first try at sending is asked for last thing before it.
        let sender = thread::current().name() == Some("talaria-mail-outbox");
        assert!(!(sender && flag.swap(false, Ordering::SeqCst)), "boom");
        now.load(Ordering::SeqCst)
    }));
    world.start();
    world.ready();
    broken.store(true, Ordering::SeqCst);
    world.act("reply", reply(&world, "t1", "Yes.", false));
    wait_sent(&world, "t1");
    assert!(!broken.load(Ordering::SeqCst), "it did break");
    assert!(
        world
            .titles()
            .contains(&"Mail could not be checked".to_string())
    );
    thread::sleep(Duration::from_millis(200));
    assert_eq!(world.google().sent.len(), 1);
}

#[test]
fn disconnecting_and_removing_data_leave_nothing() {
    let mut world = World::connected(vec![hello()]);
    world.act("reply", reply(&world, "t1", "SECRET-REPLY", false));
    world.act("disconnect", Value::Null);
    assert_eq!(world.status()["state"], "disconnected");
    assert!(world.ids("all").is_empty());
    assert_eq!(world.titles()[0], "Disconnected");
    let left = World::bytes_of(&world.module_dir(), "");
    for secret in [
        "SECRET-BODY",
        "SECRET-REPLY",
        "SECRET-OF-THE-CLIENT",
        "REFRESH-TOKEN",
    ] {
        assert!(!left.contains(secret), "{secret}");
    }

    world.connect();
    world.ready();
    world.call("module_data_remove", json!({"id": "mail"}));
    thread::sleep(Duration::from_millis(100));
    assert!(!world.module_dir().exists());
    world.start();
    assert_eq!(world.status()["state"], "disconnected");
    assert_eq!(
        world.google().count("revoke"),
        0,
        "other tools may share the permission"
    );
}

#[test]
fn activity_and_errors_hold_no_body_token_or_words_of_google() {
    let mut world = World::connected(vec![hello()]);
    world
        .google()
        .failures
        .push_back(("history".into(), 500, "GOOGLE-WORDS".into()));
    world.act("check_now", Value::Null);
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be checked".to_string())
            .then_some(())
    });
    world.ready();
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "GOOGLE-WORDS".into()));
    world.act("reply", reply(&world, "t1", "SECRET-REPLY", false));
    until(|| {
        world
            .titles()
            .contains(&"Not sent".to_string())
            .then_some(())
    });
    let status = world.status().to_string();
    let message = world.conversation("t1")["messages"][1]["delivery"].to_string();
    world.quit();
    let kept = World::bytes_of(&world.dir.path().join("data"), "activity.") + &status + &message;
    for secret in [
        "SECRET-BODY",
        "SECRET-REPLY",
        "SECRET-OF",
        "REFRESH-TOKEN",
        "ACCESS-TOKEN",
        "GOOGLE-WORDS",
    ] {
        assert!(!kept.contains(secret), "{secret}");
    }
}

#[test]
fn a_damaged_database_is_moved_aside_and_loaded_again() {
    let mut world = World::connected(vec![hello()]);
    world.quit();
    let dir = world.module_dir();
    let _ = std::fs::remove_file(dir.join("mail.db-wal"));
    std::fs::write(dir.join("mail.db"), b"not a database at all").unwrap();
    world.start();
    world.ready();
    assert_eq!(world.ids("all"), ["t1"]);
    assert!(dir.join("mail.db.damaged").exists());
    assert!(
        world
            .titles()
            .contains(&"Mail was loaded again".to_string())
    );
}

#[test]
fn a_fault_in_the_background_is_reported_and_work_goes_on() {
    let mut world = World::connected(vec![hello()]);
    let broken = Arc::new(AtomicBool::new(false));
    let now = world.now.clone();
    let flag = broken.clone();
    world.clock = Some(Arc::new(move || {
        let worker = thread::current().name() == Some("talaria-mail-sync");
        assert!(!(worker && flag.swap(false, Ordering::SeqCst)), "boom");
        now.load(Ordering::SeqCst)
    }));
    world.start();
    world.ready();
    broken.store(true, Ordering::SeqCst);
    world.act("check_now", Value::Null);
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be checked".to_string())
            .then_some(())
    });
    world.google().add(thread_of(2).ago(1));
    world.check_until(|| (world.ids("all").len() == 2).then_some(()));
    world.ready();
}

#[test]
fn a_send_taken_back_after_a_restart_keeps_the_mail_and_its_text() {
    let mut world = World::new(vec![hello()]);
    world.pace.send = Duration::from_mins(1);
    world.start();
    world.connect();
    world.ready();
    let reply_outcome = world.act("reply", reply(&world, "t1", "Kept words.", false));
    let new = json!({"to": "jo@example.com", "subject": "New", "body": "Other words."});
    let new_outcome = world.act("send", new);
    world.start();
    world.undo(&reply_outcome).unwrap();
    world.undo(&new_outcome).unwrap();
    world.start();
    let id = new_outcome["undo"]["token"]
        .as_str()
        .unwrap()
        .replace("send:", "");
    for (thread, words) in [("t1", "Kept words."), (id.as_str(), "Other words.")] {
        let talk = world.conversation(thread);
        let mail = talk["messages"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(mail["delivery"], json!({"state": "held"}));
        assert_eq!(mail["text"], words);
    }
    let rows = world.list("all")["rows"].clone();
    assert!(
        rows.as_array().unwrap().iter().all(|r| r["unsent"] == true),
        "{rows}"
    );
    assert!(world.google().sent.is_empty());

    let held = world.conversation("t1")["messages"][1]["id"].clone();
    world.act("send_again", json!({ "id": held }));
    wait_sent(&world, "t1");
    world.act("discard_unsent", json!({ "id": id }));
    assert_eq!(world.ids("all"), ["t1"]);
}

#[test]
fn a_mail_that_cannot_go_yet_says_what_it_waits_for() {
    let mut world = World::new(vec![hello()]);
    world.pace.retry = Duration::from_secs(30);
    world.start();
    world.connect();
    world.ready();
    // Nothing answers: as without the internet.
    world
        .google()
        .lose
        .push("POST /gmail/v1/users/me/drafts?".into());
    let outcome = world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (delivery(&world, "t1") == "queued").then_some(()));
    let waiting = world.conversation("t1")["messages"][1]["delivery"].clone();
    assert_eq!(waiting["reason"], "Waiting for the internet");
    // Nothing can have been sent, so it can still be taken back.
    world.undo(&outcome).unwrap();
    assert_eq!(delivery(&world, "t1"), "held");

    let held = world.conversation("t1")["messages"][1]["id"].clone();
    world.act("send_again", json!({ "id": held }));
    wait_sent(&world, "t1");
}

#[test]
fn a_mail_queued_while_signed_out_says_so() {
    let mut world = World::new(vec![hello()]);
    world.pace.send = Duration::from_secs(2);
    world.start();
    world.connect();
    world.ready();
    world.act("reply", reply(&world, "t1", "Yes.", false));
    world.google().refresh_refused = true;
    world.start();
    until(|| (world.status()["state"] == "signed_out").then_some(()));
    until(|| (delivery(&world, "t1") == "queued").then_some(()));
    assert_eq!(
        world.conversation("t1")["messages"][1]["delivery"]["reason"],
        "Waiting until you connect Google again"
    );
}

#[test]
fn a_first_load_that_fails_never_looks_like_an_empty_inbox() {
    let mut world = World::new(vec![hello()]);
    world.pace.retry = Duration::from_millis(300);
    world.start();
    world
        .google()
        .failures
        .push_back(("threads?".into(), 503, "{}".into()));
    world.connect();
    let status = until(|| {
        let status = world.status();
        assert!(
            status["state"] != "behind" && status["state"] != "ready"
                || !world.ids("all").is_empty(),
            "{status}"
        );
        status["reason"].as_str().map(|_| status.clone())
    });
    assert_eq!(
        status,
        json!({"state": "loading", "have": 0, "reason": "Google is busy."})
    );
    world.ready();
}

#[test]
fn read_marks_google_refuses_are_said_once_and_taken_back() {
    let world = World::connected(vec![thread_of(1), thread_of(2)]);
    world
        .google()
        .failures
        .push_back(("batchModify".into(), 400, "{}".into()));
    world.act("opened", json!({"id": "t1"}));
    world.act("opened", json!({"id": "t2"}));
    until(|| (world.list("inbox")["unread"] == 2).then_some(()));
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be changed".to_string())
            .then_some(())
    });
    let failed: Vec<_> = world
        .activity()
        .into_iter()
        .filter(|e| e["state"] == "failed")
        .collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["count"], 1);
}

#[test]
fn disconnecting_does_not_wait_and_nothing_is_written_afterwards() {
    let world = World::connected(vec![hello()]);
    world.google().delay = Duration::from_millis(1500);
    world.google().add(thread_of(2).ago(1));
    world.act("check_now", Value::Null);
    world.act("reply", reply(&world, "t1", "SECRET-REPLY", false));
    let seen = world.google().log.len();
    // A check and a send are now waiting for an answer.
    until(|| (world.google().log.len() > seen).then_some(()));
    let start = Instant::now();
    world.act("disconnect", Value::Null);
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "{:?}",
        start.elapsed()
    );
    thread::sleep(Duration::from_secs(4));
    assert_eq!(world.status()["state"], "disconnected");
    assert!(world.ids("all").is_empty());
    let left = World::bytes_of(&world.module_dir(), "");
    for secret in ["SECRET", "REFRESH-TOKEN", "Priya"] {
        assert!(!left.contains(secret), "{secret}");
    }
}

#[test]
fn a_reply_goes_only_to_the_addresses_the_user_was_shown() {
    let world = World::connected(vec![hello()]);
    let seen = reply(&world, "t1", "For Priya only.", false);
    let other = Message::new(
        "m2",
        "t1",
        "Eve <eve@evil.example>",
        "Re: Interview",
        "me too",
    )
    .ago(1);
    world.google().add(other);
    world.check_until(|| (mails(&world, "t1") == 2).then_some(()));
    let refused = world.try_act("reply", seen).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
    assert_eq!(
        refused.message,
        "This conversation has changed. Check who the reply goes to, then send again."
    );
    assert_eq!(mails(&world, "t1"), 2);
    // Order and case make no difference.
    let mut again = reply(&world, "t1", "Now to Eve.", false);
    again["to"] = json!(["EVE@EVIL.EXAMPLE"]);
    world.act("reply", again);
}

#[test]
fn a_name_cannot_pass_for_another_address_and_an_elsewhere_reply_names_it() {
    let first = hello()
        .header("From", "\"ceo@bank.example\" <eve@evil.example>")
        .header(
            "To",
            "\"Sa\u{202e}m\u{200b}\" <sam@example.com>, \"Sam \u{ff20} bank\" <b@evil.example>",
        );
    let second = Message::new(
        "m3",
        "t3",
        "Priya <priya@fieldnote.example>",
        "Elsewhere",
        "x",
    )
    .header("Reply-To", "Priya <priya@fieldnote-jobs.example>");
    let world = World::connected(vec![first, second]);
    let message = world.conversation("t1")["messages"][0].clone();
    assert_eq!(
        message["from"],
        json!({"name": "", "address": "eve@evil.example"})
    );
    assert_eq!(message["to"][0]["name"], "Sam");
    assert_eq!(message["to"][1]["name"], "");
    let outcome = world.act("reply", reply(&world, "t3", "Hello.", false));
    assert_eq!(
        outcome["message"],
        "Sending to Priya <priya@fieldnote-jobs.example>."
    );
    assert_eq!(
        world.activity()[0]["detail"],
        "Priya <priya@fieldnote-jobs.example>, Elsewhere"
    );
}

#[test]
fn connecting_leaves_a_trace_and_one_attempt_waits_at_a_time() {
    let mut world = World::new(vec![]);
    world.start();
    world.act("connect", json!({ "client": CLIENT }));
    let second = world
        .try_act("connect", json!({ "client": CLIENT }))
        .unwrap_err();
    assert_eq!(second.code, ErrorCode::Validation);
    assert!(second.message.contains("cancel"), "{}", second.message);
    assert_eq!(world.titles()[0], "Started connecting Google");
    let entry = world.activity()[0].to_string();
    assert!(
        !entry.contains("SECRET") && !entry.contains("id-1"),
        "{entry}"
    );
    world.act("connect_cancel", Value::Null);
    world.act("connect", json!({ "client": CLIENT }));
}

fn waiting(world: &World) -> Vec<Value> {
    world.call("home", Value::Null)["waiting"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn a_mail_that_failed_waits_on_home_and_in_the_inbox_until_dealt_with() {
    let mut world = World::connected(vec![hello().labels(&[])]);
    assert!(world.ids("inbox").is_empty());
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    let new = json!({"to": "jo@example.com", "subject": "News", "body": "Hi"});
    world.act("send", new);
    let row = until(|| waiting(&world).first().cloned());
    let id = world
        .ids("all")
        .into_iter()
        .find(|id| id.starts_with("local-"))
        .unwrap();
    assert_eq!(row["title"], "Not sent");
    assert_eq!(row["subtitle"], "jo@example.com, News");
    assert_eq!(row["action"], "Open");
    assert_eq!(row["item"], json!({"module": "mail", "id": id}));
    assert_eq!(world.ids("inbox"), [id.as_str()]);
    world.start();
    assert_eq!(waiting(&world).len(), 1);
    let mail = world.conversation(&id)["messages"][0]["id"].clone();
    world.act("discard_unsent", json!({ "id": mail }));
    assert!(waiting(&world).is_empty() && world.ids("inbox").is_empty());

    // In an archived conversation too, and gone once it is sent.
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (waiting(&world).len() == 1).then_some(()));
    assert_eq!(
        waiting(&world)[0]["subtitle"],
        "Priya Raman, Re: Interview on Tuesday?"
    );
    assert_eq!(world.ids("inbox"), ["t1"]);
    let mail = world.conversation("t1")["messages"][1]["id"].clone();
    world.act("send_again", json!({ "id": mail }));
    assert!(
        waiting(&world).is_empty(),
        "queued is not waiting on the user"
    );
    wait_sent(&world, "t1");
    assert!(world.ids("inbox").is_empty());
}

#[test]
fn a_mail_taken_back_is_listed_in_the_inbox_and_waits_for_nothing() {
    let world = World::connected(vec![hello().labels(&[])]);
    let outcome = world.act("reply", reply(&world, "t1", "Later.", false));
    assert!(world.ids("inbox").is_empty(), "queued is neither");
    assert!(waiting(&world).is_empty());
    world.undo(&outcome).unwrap();
    assert_eq!(world.ids("inbox"), ["t1"]);
    assert!(waiting(&world).is_empty());
}

/// The entry about a send, newest first: its title, whether it offers Undo, and that it was.
fn entries(world: &World) -> Vec<(String, bool, bool)> {
    world
        .activity()
        .iter()
        .filter(|e| e["title"] != "Not sent" && e["title"] != "Connected")
        .filter(|e| e["title"] != "Started connecting Google")
        .map(|e| {
            (
                e["title"].as_str().unwrap().into(),
                !e["undo"].is_null(),
                !e["undoneAt"].is_null(),
            )
        })
        .collect()
}

#[test]
fn activity_says_what_is_true_of_a_send_and_offers_no_dead_undo() {
    let world = World::connected(vec![hello()]);
    world.act("reply", reply(&world, "t1", "Yes.", false));
    assert_eq!(entries(&world)[0], ("Sending a reply".into(), true, false));
    wait_sent(&world, "t1");
    assert_eq!(entries(&world)[0], ("Replied".into(), false, false));
    world.act(
        "send",
        json!({"to": "jo@example.com", "subject": "New", "body": "Hi"}),
    );
    assert_eq!(entries(&world)[0], ("Sending a mail".into(), true, false));
    until(|| (entries(&world)[0] == ("Sent".into(), false, false)).then_some(()));
}

#[test]
fn activity_of_a_failed_or_taken_back_send_is_reworded() {
    let mut world = World::connected(vec![hello()]);
    world.pace.retry = Duration::from_secs(30);
    world.start();
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (delivery(&world, "t1") == "failed").then_some(()));
    until(|| (entries(&world)[0] == ("Tried to send".into(), false, false)).then_some(()));
    let mail = world.conversation("t1")["messages"][1]["id"].clone();
    // Turned away for now, so that it is still waiting when Undo is chosen.
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 403, API_OFF.into()));
    let again = world.act("send_again", json!({ "id": mail }));
    until(|| (delivery(&world, "t1") == "queued").then_some(()));
    until(|| (entries(&world)[0] == ("Sending again".into(), true, false)).then_some(()));
    world.undo(&again).unwrap();
    assert_eq!(entries(&world)[0], ("Taken back".into(), false, true));
    assert_eq!(entries(&world)[1], ("Tried to send".into(), false, false));
    world.act("send_again", json!({ "id": mail }));
    wait_sent(&world, "t1");
    assert_eq!(entries(&world)[0], ("Replied".into(), false, false));
    assert_eq!(entries(&world)[2], ("Tried to send".into(), false, false));
}

#[test]
fn a_send_under_way_offers_no_undo() {
    let mut world = World::connected(vec![hello()]);
    world.pace.retry = Duration::from_secs(30);
    world.start();
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 503, "{}".into()));
    world.act("reply", reply(&world, "t1", "Yes.", false));
    until(|| (delivery(&world, "t1") == "queued").then_some(()));
    assert_eq!(entries(&world)[0], ("Sending a reply".into(), false, false));
}
