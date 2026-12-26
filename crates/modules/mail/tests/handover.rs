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

const SITE: &str = "jobs.globex.example";

/// The line Gmail writes about a mail that really is from `domain`.
fn passed(domain: &str) -> String {
    format!(
        "mx.google.com;\r\n       dkim=pass header.i=@{domain} header.s=one header.b=AbC;\r\n       \
         spf=pass (google.com: domain of no-reply@{domain} designates 192.0.2.1 as permitted \
         sender) smtp.mailfrom=no-reply@{domain};\r\n       dmarc=pass (p=REJECT sp=REJECT \
         dis=NONE) header.from={domain}"
    )
}

/// A mail with a code, from `address`, five minutes old, with what Gmail said of it.
fn code(id: &str, address: &str, auth: &str) -> Message {
    Message::new(
        id,
        &format!("t-{id}"),
        &format!("Careers <{address}>"),
        "Your verification code",
        "Your verification code is 482913.",
    )
    .ago(5)
    .header("Authentication-Results", auth)
}

fn good(id: &str) -> Message {
    code(id, "no-reply@globex.example", &passed("globex.example"))
}

/// Mail connected, with a module beside it that the user has allowed to get codes.
fn allowed(messages: Vec<Message>) -> World {
    let mut world = World::new(messages);
    world.asker = Some(Arc::default());
    world.start();
    world.connect();
    world.ready();
    world.call(
        "module_setting_set",
        json!({"id": "apply", "key": "mail_codes", "value": true}),
    );
    world
}

/// Asks for what arrived in the last half hour.
fn ask(world: &World, site: &str) -> Result<Vec<Value>, AppError> {
    let ctx = world
        .asker
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .clone()
        .unwrap();
    let (done, answered) = mpsc::channel();
    let input = json!({"site": site, "since": NOW - 30 * 60});
    ctx.offers().ask(
        "mail",
        "mails_from_site",
        input,
        Duration::from_secs(20),
        move |result| done.send(result).unwrap(),
    )?;
    let answer = answered.recv_timeout(Duration::from_secs(25)).unwrap()?;
    Ok(answer["mails"].as_array().unwrap().clone())
}

fn senders(mails: &[Value]) -> Vec<&str> {
    mails
        .iter()
        .map(|m| m["sender"].as_str().unwrap())
        .collect()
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
fn a_mail_from_the_site_is_handed_over_once_and_recorded_without_its_code() {
    let mail = good("c1")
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
    let mails = ask(&world, SITE).unwrap();
    assert_eq!(mails.len(), 1);
    let mail = &mails[0];
    assert_eq!(mail["sender"], "no-reply@globex.example");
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

    assert_eq!(
        handed(&world),
        ["no-reply@globex.example: ••• is your Globex code •••"]
    );
    let kept = World::bytes_of(&world.dir.path().join("data"), "activity.db");
    assert!(!kept.contains("482913") && !kept.contains("113355"));

    // Each mail once.
    assert!(ask(&world, SITE).unwrap().is_empty());
    assert_eq!(handed(&world).len(), 1);
}

#[test]
fn a_mail_in_spam_counts_and_the_users_own_drafts_and_trash_do_not() {
    let world = allowed(vec![
        good("spam").labels(&["SPAM"]),
        good("trash").labels(&["TRASH"]),
        good("draft").labels(&["DRAFT"]),
        good("sent").labels(&["SENT"]),
    ]);
    assert_eq!(ask(&world, SITE).unwrap().len(), 1);
}

#[test]
fn only_mail_that_arrived_after_the_job_asked_is_handed_over() {
    let world = allowed(vec![good("old").ago(31), good("new").ago(29)]);
    let mails = ask(&world, SITE).unwrap();
    assert_eq!(mails.len(), 1);
    assert_eq!(mails[0]["at"], NOW - 29 * 60);
}

#[test]
fn at_most_five_newest_first() {
    let world = allowed((1..=7).map(|n| good(&format!("m{n}")).ago(n)).collect());
    let at: Vec<i64> = ask(&world, SITE)
        .unwrap()
        .iter()
        .map(|m| m["at"].as_i64().unwrap())
        .collect();
    assert_eq!(at, [1, 2, 3, 4, 5].map(|n| NOW - n * 60));
}

#[test]
fn a_known_job_system_may_write_for_any_site() {
    let world = allowed(vec![
        code("w", "globex@myworkday.com", &passed("myworkday.com")).ago(1),
        code(
            "g",
            "no-reply@us.greenhouse-mail.io",
            &passed("greenhouse-mail.io"),
        )
        .ago(2),
        code("s", "x@successfactors.eu", &passed("successfactors.eu")).ago(3),
    ]);
    assert_eq!(ask(&world, SITE).unwrap().len(), 3);
}

#[test]
fn a_look_alike_is_not_the_site() {
    let other = |id: &str, domain: &str| code(id, &format!("a@{domain}"), &passed(domain));
    let world = allowed(vec![
        other("a", "globex-careers.example"),
        other("b", "evilglobex.example"),
        other("c", "globex.example.evil.example"),
        other("d", "notmyworkday.com"),
        other("e", "myworkday.com.evil.example"),
        // A name is not an address.
        code("f", "a@evil.example", &passed("evil.example"))
            .header("From", "no-reply@globex.example <a@evil.example>"),
        good("g").and_header("From", "a@evil.example"),
        good("h").header("From", "a@evil.example, b@globex.example"),
    ]);
    assert!(ask(&world, SITE).unwrap().is_empty());
    assert!(handed(&world).is_empty());
}

#[test]
fn a_sub_domain_of_the_site_is_the_site() {
    let world = allowed(vec![code(
        "s",
        "no-reply@mail.globex.example",
        &passed("mail.globex.example"),
    )]);
    assert_eq!(
        senders(&ask(&world, "https-is-not-a-host.globex.example").unwrap()),
        ["no-reply@mail.globex.example"]
    );
}

#[test]
fn a_two_part_ending_does_not_make_neighbours_one_site() {
    let world = allowed(vec![
        code("mine", "a@acme.co.in", &passed("acme.co.in")),
        code("theirs", "a@other.co.in", &passed("other.co.in")),
    ]);
    assert_eq!(
        senders(&ask(&world, "jobs.acme.co.in").unwrap()),
        ["a@acme.co.in"]
    );
}

#[test]
fn a_forged_sender_is_not_believed() {
    let from = "no-reply@globex.example";
    let failed = "mx.google.com; spf=fail smtp.mailfrom=x@evil.example; \
                  dmarc=fail header.from=globex.example";
    let elsewhere = "mx.google.com; dkim=pass header.i=@evil.example; \
                     spf=pass smtp.mailfrom=x@evil.example";
    let other_server = "mx.evil.example; dmarc=pass header.from=globex.example";
    // Written into the envelope's address, which Gmail repeats in its line.
    let smuggled = "mx.google.com; spf=pass smtp.mailfrom=\"; dkim=pass header.d=globex.example; \
                    \"@evil.example; dmarc=fail header.from=globex.example";
    let commented = "mx.google.com; spf=pass (google.com: domain of x); dmarc=pass \
                     header.from=globex.example; y=( designates) smtp.mailfrom=x@evil.example; \
                     dmarc=fail header.from=globex.example";
    let world = allowed(vec![
        code("a", from, failed),
        code("b", from, elsewhere),
        code("c", from, other_server),
        code("d", from, smuggled),
        code("e", from, commented),
        // No line at all.
        Message::new("f", "t-f", from, "Code", "Your code is 111222.").ago(5),
        // One planted by the sender, under Gmail's own.
        code("g", from, failed).and_header("Authentication-Results", &passed("globex.example")),
        // And one above it under another server's name.
        code("h", from, other_server)
            .and_header("Authentication-Results", &passed("globex.example")),
    ]);
    assert!(ask(&world, SITE).unwrap().is_empty());
}

#[test]
fn an_aligned_signature_is_enough() {
    let auth = "mx.google.com; dkim=pass header.d=mail.globex.example header.s=a; \
                spf=neutral smtp.mailfrom=b@bounce.example";
    let world = allowed(vec![code("k", "no-reply@globex.example", auth)]);
    assert_eq!(ask(&world, SITE).unwrap().len(), 1);
}

#[test]
fn a_site_anyone_can_have_pages_on_gets_nothing() {
    let world = allowed(vec![code(
        "g",
        "no-reply@google.com",
        &passed("google.com"),
    )]);
    assert!(ask(&world, "docs.google.com").unwrap().is_empty());
}

#[test]
fn links_of_a_plain_mail_are_those_written_in_it() {
    let mail = Message::new(
        "p",
        "t-p",
        "no-reply@globex.example",
        "Confirm",
        "Confirm your account: https://globex.example/confirm/abc.\n",
    )
    .ago(5)
    .header("Authentication-Results", &passed("globex.example"));
    let world = allowed(vec![mail]);
    assert_eq!(
        ask(&world, SITE).unwrap()[0]["links"],
        json!([{"words": "", "url": "https://globex.example/confirm/abc"}])
    );
}

#[test]
fn without_an_account_or_a_network_it_says_why() {
    let mut world = World::new(vec![good("c")]);
    world.asker = Some(Arc::default());
    world.start();
    world.call(
        "module_setting_set",
        json!({"id": "apply", "key": "mail_codes", "value": true}),
    );
    let error = ask(&world, SITE).unwrap_err();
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
    let error = ask(&world, SITE).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(error.message, "Google is busy.");
    assert_eq!(ask(&world, SITE).unwrap().len(), 1);
}
