//! Mail written to get a code or a link to AI, and mail that only looks like it carries one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::AiAnswer;

const FROM: &str = "Quillpad <no-reply@quillpad.example>";

/// Connected, with AI that places nothing.
fn world(messages: Vec<Message>) -> World {
    let mut world = World::new(messages);
    *world.ai.script.lock().unwrap() = Some(Box::new(|request, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                json!({"n": n, "place": "unsure", "headline": "", "detail": "", "summary": "",
                    "who": "", "facts": [], "need": {"why": "none", "say": "", "by": ""},
                    "state": "", "number": "", "company": "", "title": "", "proof": ""})
            })
            .collect();
        Ok(AiAnswer {
            value: Some(json!({ "mails": mails })),
            ..AiAnswer::default()
        })
    }));
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.act("sorting_start", Value::Null);
    world
}

fn prompts(world: &World) -> String {
    let asked = world.ai.asked.lock().unwrap();
    asked.iter().map(|r| r.prompt.clone()).collect()
}

fn settled(world: &World) {
    until(|| {
        let left = world.query("overview", Value::Null)["sorting"]["left"].clone();
        (left == 0).then_some(())
    });
}

/// One conversation for each (subject, words), marked `[w00]` and on.
fn each(mails: &[(&str, &str)]) -> World {
    let messages = mails
        .iter()
        .enumerate()
        .map(|(n, (subject, text))| {
            let subject = format!("{subject} [w{n:02}]");
            Message::new(&format!("m{n}"), &format!("t{n}"), FROM, &subject, text).ago(1)
        })
        .collect();
    let world = world(messages);
    settled(&world);
    world
}

/// The subjects of those that were given to AI, or of those that were not.
fn given<'a>(mails: &[(&'a str, &'a str)], was: bool) -> Vec<(usize, &'a str)> {
    let asked = prompts(&each(mails));
    mails
        .iter()
        .enumerate()
        .filter(|(n, _)| asked.contains(&format!("[w{n:02}]")) == was)
        .map(|(n, m)| (n, m.0))
        .collect()
}

const CODES: [(&str, &str); 10] = [
    ("Quillpad", "Use 482913 as your verification number."),
    ("Your Quillpad code", "482913"),
    ("Almost there", "Here is the code you requested:\n\n482913"),
    (
        "Welcome",
        "Enter the code below to finish signing up:\n\n482913",
    ),
    ("Sign in", "Do not share this OTP with anyone:\n482913"),
    ("Quillpad", "Your Quillpad PIN: 4829"),
    ("2-step verification", "482913"),
    ("Finish logging in", "Type this into the app.\n\n482913"),
    ("Sign in", "Your one-time password is 482.913"),
    ("Sign in", "Your OTP:\n48-29-13"),
];

#[test]
fn a_code_set_apart_from_its_words_never_reaches_ai() {
    assert_eq!(given(&CODES, true), Vec::new());
}

const LINKS: [(&str, &str); 11] = [
    ("Recover your account", "Click the button to get back in."),
    (
        "Your secure link to Quillpad is here | 2026-12-07 11:54:15",
        "Sign in to Quillpad. Click the button to sign in.",
    ),
    (
        "Quillpad",
        "Sign in to Quillpad. Click the button to sign in.",
    ),
    ("Your magic link", "Here it is."),
    ("Your login link", "Here it is."),
    ("Quillpad", "Tap to sign in."),
    ("Quillpad", "Use this link to log in."),
    ("Reset your Quillpad password", "Choose a new one below."),
    (
        "Account",
        "Click the button to reset your password. If you did not ask for this, ignore this mail.",
    ),
    ("Account", "Click here to reset your Quillpad password."),
    ("Account", "Follow this link to choose a new password."),
];

#[test]
fn a_link_that_signs_in_or_resets_never_reaches_ai() {
    assert_eq!(given(&LINKS, true), Vec::new());
}

/// A web address can be the key to an account, whatever is written around it.
#[test]
fn no_web_address_is_given_to_ai() {
    let world = each(&[(
        "Hello",
        "Come in: https://app.quillpad.example/m/9fQz-SECRET-TOKEN?k=hunter2 and www.quillpad.example/k/OTHERSECRET",
    )]);
    let asked = prompts(&world);
    assert!(asked.contains("[w00]"), "{asked}");
    for secret in ["SECRET-TOKEN", "hunter2", "OTHERSECRET"] {
        assert!(!asked.contains(secret), "{secret} was given: {asked}");
    }
}

/// Advertisements, safety lines and notices that say of themselves what they are.
const PLAIN: [(&str, &str); 20] = [
    (
        "New sign-in to your account",
        "A new device signed in.\nWasn't you? Reset your password.\nClick here to reset your password.",
    ),
    (
        "A card with more offers",
        "Use your card and save. Enter the code at checkout.\nCall 1800 108 1234.",
    ),
    (
        "Card offer",
        "Your code for the lounge is in the app. Toll free: 1800-1081",
    ),
    (
        "Your receipt",
        "Receipt #2457-8066. Keep this for your records; your code of conduct applies.",
    ),
    (
        "Meet your AI coding assistant",
        "An AI coding assistant, and you keep your code.\nStart with 2000 requests.",
    ),
    (
        "Ship faster",
        "We review code on every pull request. Over 5000 teams do.",
    ),
    ("Weekend", "Use code 50% off on 2000 styles."),
    (
        "A promo code for you",
        "Your promo code works on orders over 1500.",
    ),
    (
        "Your statement",
        "Never share your OTP, CVV or PIN.\nCall 1800 108 1234.",
    ),
    ("Your statement", "We never ask for your password."),
    ("Stay safe", "Protect your PIN at the ATM."),
    (
        "Pay your way",
        "At checkout, enter OTP to authenticate the payment.",
    ),
    (
        "Shop OTP-free",
        "Small payments need no OTP. Shop OTP-free from today.",
    ),
    (
        "The week in scams",
        "A reader got a call and was asked to read out an OTP. She hung up, and 4000 others did too.",
    ),
    (
        "Confirm your $1.34 payment",
        "Your bank asks you to confirm this payment. Click the button to verify your identity and complete it.",
    ),
    ("Rewards", "Click here to sign in and see your rewards."),
    (
        "Your orders",
        "Tap the link to log in to view your invoices.",
    ),
    (
        "Security tips",
        "Keep your OTP to yourself. Our helpline is 1800 2586 1616.",
    ),
    (
        "Home loans",
        "Get a code of 5 benefits. Apply now, call 1860 267 6161.",
    ),
    ("Gift cards", "Enter your gift code to redeem 2500 points."),
];

#[test]
fn plain_advertisements_and_safety_lines_are_read() {
    assert_eq!(given(&PLAIN, false), Vec::new());
}

#[test]
fn a_parcels_password_is_shown_with_the_parcel_and_never_given() {
    let text = "Your package is out for delivery today.\nYour one-time password is 643487. Share it \
                with the agent on arrival.\nOrder # 402-1234567-7654321";
    let world = world(vec![
        Message::new("m1", "t1", FROM, "Out for delivery: your parcel", text).ago(1),
    ]);
    settled(&world);
    assert!(!prompts(&world).contains("643487"));
    world.act("sorting_on", Value::Null);
    let shown = world.conversation("t1")["record"].clone();
    assert_eq!(shown["place"], "shopping/arriving", "{shown}");
    assert!(!shown.to_string().contains("643487"), "{shown}");
    let folder = world.query("folder", json!({"id": "shopping"}));
    assert_eq!(
        folder["sections"][0]["items"][0]["code"], "643487",
        "{folder}"
    );

    let code = |world: &World| {
        let folder = world.query("folder", json!({"id": "shopping"}));
        folder["sections"][0]["items"][0]["code"].clone()
    };
    let day = 24 * 60 * 60;
    let later = |by| world.now.fetch_add(by, std::sync::atomic::Ordering::SeqCst);
    later(day);
    assert_eq!(code(&world), "643487", "the parcel is still on its way");
    later(day + 60 * 60);
    assert_eq!(code(&world), Value::Null, "two days are over");
}

#[test]
fn a_delivered_parcel_shows_no_password() {
    let out = "Your package is out for delivery today.\nYour one-time password is 643487.\n\
               Order # 402-1234567-7654321";
    let there = "Your order # 402-1234567-7654321 has been delivered.";
    let world = world(vec![
        Message::new("m1", "t1", FROM, "Out for delivery: your parcel", out).ago(20),
        Message::new("m2", "t2", FROM, "Delivered: your parcel", there).ago(1),
    ]);
    settled(&world);
    world.act("sorting_on", Value::Null);
    let folder = world.query("folder", json!({"id": "shopping"}));
    assert!(!folder.to_string().contains("643487"), "{folder}");
}

/// The subject names what matters; what it carries is still a code, and is not filed with codes.
#[test]
fn a_code_in_mail_that_matters_is_unsure_and_not_given() {
    let text = "Your one-time password is 643487.";
    let world = world(vec![
        Message::new("m1", "t1", FROM, "Your order", text).ago(1),
    ]);
    settled(&world);
    assert!(!prompts(&world).contains("643487"));
    world.act("sorting_on", Value::Null);
    let shown = world.conversation("t1")["record"].clone();
    assert_eq!(shown["place"], Value::Null, "{shown}");
}
