//! Codes, sign-in links and password resets are known on the Mac and never given to AI.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::AiAnswer;

const FROM: &str = "Globex <no-reply@globex.example>";

/// Subject, text, HTML, and the code a row shows; "" when none is certain.
type Writing = (&'static str, &'static str, &'static str, &'static str);

const HELD: [Writing; 30] = [
    (
        "Your verification code",
        "Your verification code is 482913.",
        "",
        "482913",
    ),
    ("Sign in", "Your one-time code: 4 8 2 9 1 3", "", "482913"),
    (
        "Sign in",
        "Use this security code to sign in: 482-913",
        "",
        "482913",
    ),
    (
        "Sign in",
        "Your OTP is 482 913. Do not share it with anyone.",
        "",
        "482913",
    ),
    ("482913 is your Globex code", "Hello.", "", "482913"),
    ("Your code: 482913", "Thanks.", "", "482913"),
    (
        "Sign in",
        "आपका ओटीपी ४८२९१३ है। इसे किसी को न बताएं।",
        "",
        "482913",
    ),
    ("लॉगिन", "आपका सत्यापन कोड 482913 है।", "", "482913"),
    ("Sign in", "Your OTP is ４８２９１３", "", "482913"),
    (
        "Sign in",
        "",
        "<p>Your verification code</p><h1>482913</h1>",
        "482913",
    ),
    (
        "Sign in",
        "",
        "<table><tr><td>Your login code</td></tr><tr><td><b>4</b><b>8</b><b>2</b><b>9</b><b>1</b><b>3</b></td></tr></table>",
        "482913",
    ),
    (
        "Sign in",
        "Your code is four eight two nine one three.",
        "",
        "482913",
    ),
    (
        "Sign in",
        "Enter 482913 to verify your email.",
        "",
        "482913",
    ),
    ("Sign in", "A7K9Q2 is your confirmation code.", "", "A7K9Q2"),
    (
        "Delivery",
        "Share OTP 4829 with the delivery agent.",
        "",
        "4829",
    ),
    (
        "Payment OTP",
        "OTP for your transaction of Rs 5,000.00 on card XX1234 is 482913.",
        "",
        "482913",
    ),
    (
        "Sign in",
        "Your one time password (OTP) is:\n\n482913\n\nIt is valid for 10 minutes.",
        "",
        "482913",
    ),
    (
        "Hello",
        "482913\n\nThis expires in 10 minutes.",
        "",
        "482913",
    ),
    ("Sign in", "Your OTP is 4\u{200b}82\u{ad}913", "", "482913"),
    (
        "Reset your password",
        "Click the button below to choose a new one.",
        "",
        "",
    ),
    (
        "Account help",
        "We received a request to reset your password.",
        "",
        "",
    ),
    (
        "Your sign-in link",
        "Click to sign in. The link expires in 15 minutes.",
        "",
        "",
    ),
    ("पासवर्ड रीसेट करें", "नीचे दिए लिंक पर क्लिक करें।", "", ""),
    ("Verify your identity", "Please confirm it is you.", "", ""),
    (
        "Welcome",
        "Click the link below to verify your email address.",
        "",
        "",
    ),
    ("Your verification code", "Open the app to see it.", "", ""),
    ("Sign in", "Your OTP is 482913 or 771204.", "", ""),
    (
        "Sign in",
        "Use 482913 to sign in to your account.",
        "",
        "482913",
    ),
    ("Sign in", "Code: 482913", "", "482913"),
    ("Sign in", "Your PIN is 4829.", "", "4829"),
];

/// Mails that speak of codes, passwords and numbers and hold none.
const OPEN: [(&str, &str); 16] = [
    (
        "Your December statement",
        "Your statement is attached. It is password protected: the password is the first four letters of your name and your birth year.",
    ),
    (
        "New sign-in to your account",
        "A new device signed in. If this wasn't you, reset your password at once.",
    ),
    (
        "Your password was changed",
        "The password of your account was changed today.",
    ),
    ("Order 482913 has left", "Your order 482913 is on its way."),
    (
        "Keep card XX1234 safe",
        "Rs 5,000 is the most a tap can pay. Never share your OTP, PIN or password with anyone.",
    ),
    (
        "Festive sale",
        "Use code SAVE20 for 20% off until 31 December.",
    ),
    ("Your coupon", "Your coupon code is WINTER50."),
    (
        "We moved",
        "Our new office is at 12 Hill Road, PIN code 560001.",
    ),
    (
        "Stay safe",
        "We will never ask for your OTP or verification code.",
    ),
    (
        "Invoice 20418",
        "Invoice number 20418 for 1,250.00 is attached.",
    ),
    ("Meeting", "Call me on 98765 43210 about the plan."),
    ("Code review", "I left 3 comments on the source code."),
    (
        "Your ticket",
        "Booking reference 884213. Show the QR code at the gate.",
    ),
    (
        "Offer",
        "Forgot your password? Click here to reset your password any time.",
    ),
    ("Annual report 2026", "Revenue grew 12% in 2026."),
    (
        "Interview",
        "Join with the link we sent. It lasts 45 minutes.",
    ),
];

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

#[test]
fn a_code_never_reaches_ai_however_it_is_written() {
    let messages = HELD
        .iter()
        .enumerate()
        .map(|(n, (subject, text, html, _))| {
            let subject = format!("{subject} [w{n:02}]");
            let mail =
                Message::new(&format!("m{n}"), &format!("t{n}"), FROM, &subject, text).ago(1);
            if html.is_empty() {
                mail
            } else {
                mail.html(html)
            }
        })
        .collect();
    let world = world(messages);
    settled(&world);
    let asked = prompts(&world);
    for n in 0..HELD.len() {
        assert!(
            !asked.contains(&format!("[w{n:02}]")),
            "writing {n} was given to AI"
        );
    }
    world.act("sorting_on", Value::Null);
    for (n, (.., code)) in HELD.iter().enumerate() {
        let shown = world.conversation(&format!("t{n}"));
        let place = shown["record"]["place"].clone();
        let found = world.query("search", json!({ "text": format!("w{n:02}") }));
        let item = found["items"][0].clone();
        if code.is_empty() {
            assert!(item["code"].is_null(), "writing {n}: {item}");
        } else {
            assert_eq!(place, "accounts/codes", "writing {n}");
            assert_eq!(item["code"], *code, "writing {n}");
        }
    }
    // Certain without a code: links, resets and identity checks.
    for n in 19..25 {
        let place = world.conversation(&format!("t{n}"))["record"]["place"].clone();
        assert_eq!(place, "accounts/codes", "writing {n}");
    }
    // In doubt: unsure, and still not given to AI.
    for n in 25..27 {
        let place = world.conversation(&format!("t{n}"))["record"]["place"].clone();
        assert!(place.is_null(), "writing {n}: {place}");
    }
}

#[test]
fn what_only_speaks_of_codes_and_passwords_is_read() {
    let messages = OPEN
        .iter()
        .enumerate()
        .map(|(n, (subject, text))| {
            let subject = format!("{subject} [n{n:02}]");
            Message::new(&format!("m{n}"), &format!("t{n}"), FROM, &subject, text).ago(1)
        })
        .collect();
    let world = world(messages);
    settled(&world);
    let asked = prompts(&world);
    let held: Vec<&str> = OPEN
        .iter()
        .enumerate()
        .filter(|(n, _)| !asked.contains(&format!("[n{n:02}]")))
        .map(|(_, (subject, _))| *subject)
        .collect();
    assert_eq!(held, Vec::<&str>::new());
}

#[test]
fn a_subject_with_a_code_is_not_kept_in_activity() {
    let world = world(vec![
        Message::new("m1", "t1", FROM, "482913 is your Globex code", "Hello.").ago(1),
    ]);
    settled(&world);
    world.act("sorting_on", Value::Null);
    world.act("done", json!({"ids": ["t1"]}));
    let kept = world
        .activity()
        .iter()
        .map(Value::to_string)
        .collect::<String>();
    assert!(!kept.contains("482913"), "{kept}");
}
