//! Picking codes and links out of invented mails, and waiting for them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use talaria_core::{AppError, ErrorCode};

use super::{Found, Inbox, Link, Mail, Mails, Outcome, Patience, pick};
use crate::reach::Halt;

const SITE: &str = "jobs.globex.example";

fn mail(subject: &str, text: &str) -> Mail {
    Mail {
        sender: "no-reply@globex.example".into(),
        subject: subject.into(),
        at: 1000,
        text: text.into(),
        links: Vec::new(),
    }
}

fn linked(text: &str, links: &[(&str, &str)]) -> Mail {
    Mail {
        links: links
            .iter()
            .map(|(words, url)| Link {
                words: (*words).into(),
                url: (*url).into(),
            })
            .collect(),
        ..mail("Welcome", text)
    }
}

fn picked(mails: &[Mail]) -> Option<Found> {
    pick(mails, SITE, &HashSet::new())
}

/// The code each invented mail holds; `None` when it holds none that is sure.
const MAILS: [(&str, &str, Option<&str>); 40] = [
    (
        "Verify",
        "Your verification code is 482913.",
        Some("482913"),
    ),
    (
        "Sign in",
        "Use 7741 as your one-time password.",
        Some("7741"),
    ),
    (
        "Your code",
        "Use the following code to finish signing up:\n\n309 \n\n55219087\n\nIt expires in 10 minutes.",
        Some("55219087"),
    ),
    (
        "482913 is your Globex verification code",
        "Hello Sam,",
        Some("482913"),
    ),
    (
        "Verify",
        "G-482913 is your verification code.",
        Some("G-482913"),
    ),
    ("Security", "Your security code: 123-456", Some("123-456")),
    ("Security", "OTP: A7K9Q2. Do not share it.", Some("A7K9Q2")),
    ("Security", "Your passcode is\n4821", Some("4821")),
    ("Security", "Your PIN is 90817", Some("90817")),
    // A table of HTML as Mail words it: cells parted by spaces, rows by lines.
    (
        "Confirm your email",
        "Globex Careers\nVerification code 662201\nValid for 15 minutes",
        Some("662201"),
    ),
    (
        "Confirm your email",
        "Your code\n\n662201\n\n© 2026 Globex, 500 Harbour Road",
        Some("662201"),
    ),
    (
        "Bestätigung",
        "Dein Bestätigungscode lautet: 551904",
        Some("551904"),
    ),
    (
        "Verificación",
        "Su código de verificación es 204417",
        Some("204417"),
    ),
    ("Code", "Your code number is 778812", Some("778812")),
    (
        "Your order 48213",
        "Order 48213 is on its way. Your delivery code is 993311.",
        Some("993311"),
    ),
    (
        "Verify",
        "Enter this code:\u{200b} 31\u{200b}4159",
        Some("314159"),
    ),
    // Years, prices, order and phone numbers.
    (
        "Verify your account",
        "Join us in 2026. Verification is quick.",
        None,
    ),
    ("Offer", "Use code SAVE to pay only $1499 this week.", None),
    (
        "Offer",
        "Verified sellers: from ₹ 12,00,000 down to Rs 4999.",
        None,
    ),
    (
        "Angebot",
        "Mit Code jetzt nur 1.499,00 € statt 2.000 €.",
        None,
    ),
    ("Offre", "Avec le code, seulement 1 499 EUR.", None),
    (
        "Pay",
        "Your code of conduct: salary 12500 INR a month.",
        None,
    ),
    ("Order", "Verification of order #48213 is complete.", None),
    (
        "Order",
        "Your order number is 48213. Keep this code of practice.",
        None,
    ),
    ("Help", "Need a code? Call 1800123456.", None),
    ("Help", "For your code, phone +91 98765 43210 today.", None),
    ("Help", "Code problems? (555) 123-4567.", None),
    ("Help", "Code problems? Ring 555-0199.", None),
    (
        "Application",
        "Verification of application 5521334 has started.",
        None,
    ),
    ("Address", "Verify your address. PIN code: 560001", None),
    ("Address", "Verify your address, ZIP code 94105.", None),
    ("Ref", "Please verify. Reference: 88123456", None),
    (
        "Meeting",
        "Your verification call is on 12-12-2026 at 1030AM.",
        None,
    ),
    ("Plain", "We have 48213 open roles.", None),
    ("Devices", "Verify your new 128GB device.", None),
    // Nothing is taken for being the first at hand.
    (
        "Verify",
        "Room 4021 is ready.\n\nYour verification code is 667788.",
        Some("667788"),
    ),
    // Two as likely as each other are none.
    ("Codes", "Your code is 111222. Your code is 333444.", None),
    (
        "Codes",
        "Your old code was 111222 and your new code is 333444.",
        Some("333444"),
    ),
    (
        "Verify",
        "Your code is 909090.\n\nCode: 909090",
        Some("909090"),
    ),
    ("Verify", "Click the button to verify your email.", None),
];

#[test]
fn the_code_is_picked_and_nothing_else() {
    let mut wrong = Vec::new();
    for (subject, text, code) in MAILS {
        let found = picked(&[mail(subject, text)]);
        let wanted = code.map(|c| Found::Code(c.into()));
        if found != wanted {
            wrong.push(format!("{subject} / {text}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn of_two_codes_as_likely_the_newest_mails_is_taken() {
    let older = mail("Verify", "Your code is 111222.");
    let newer = Mail {
        at: 2000,
        ..mail("Verify", "Your code is 333444.")
    };
    assert_eq!(
        picked(&[older.clone(), newer.clone()]),
        Some(Found::Code("333444".into()))
    );
    // But a surer one is taken over a newer one.
    let vague = Mail {
        at: 3000,
        ..mail("Verify", "About your code and 555666 things")
    };
    assert_eq!(picked(&[older, vague]), Some(Found::Code("111222".into())));
}

#[test]
fn a_link_is_one_that_verifies_on_the_site_or_the_job_system_that_wrote() {
    let url = "https://careers.globex.example/verify?t=abc";
    let good = linked("Hello", &[("Verify your email", url)]);
    assert_eq!(picked(&[good]), Some(Found::Link(url.into())));

    let reset = "https://globex.example/account/reset/xyz";
    let by_address = linked("Hello", &[("Click here", reset)]);
    assert_eq!(picked(&[by_address]), Some(Found::Link(reset.into())));

    let workday = "https://globex.wd5.myworkday.com/activate/9";
    let system = Mail {
        sender: "globex@myworkday.com".into(),
        ..linked("Hello", &[("Activate account", workday)])
    };
    assert_eq!(picked(&[system]), Some(Found::Link(workday.into())));
}

#[test]
fn other_links_are_left_alone() {
    for (words, url) in [
        ("Verify your email", "https://evil.example/verify"),
        (
            "Verify your email",
            "https://globex.example.evil.example/verify",
        ),
        ("Verify your email", "https://evilglobex.example/verify"),
        (
            "Verify your email",
            "https://globex.example@evil.example/verify",
        ),
        (
            "Verify your email",
            "https://evil.example\\@globex.example/verify",
        ),
        (
            "Verify your email",
            "javascript:alert(1)//globex.example/verify",
        ),
        ("Verify your email", "file:///etc/verify"),
        ("See the role", "https://globex.example/jobs/1"),
        ("Unsubscribe", "https://globex.example/verify/unsubscribe"),
        (
            "Not you? Reset your password",
            "https://globex.example/reset",
        ),
        // Another job system than the one that wrote.
        ("Verify your email", "https://other.myworkday.com/verify"),
    ] {
        assert_eq!(
            picked(&[linked("Hello", &[(words, url)])]),
            None,
            "{words} {url}"
        );
    }
}

#[test]
fn a_code_is_taken_over_a_link_and_the_words_over_the_address() {
    let links = [
        ("Open", "https://globex.example/confirm/1"),
        ("Confirm your account", "https://globex.example/c/2"),
    ];
    assert_eq!(
        picked(&[linked("Hello", &links)]),
        Some(Found::Link("https://globex.example/c/2".into()))
    );
    assert_eq!(
        picked(&[linked("Your code is 482913", &links)]),
        Some(Found::Code("482913".into()))
    );
}

/// Mail that answers each ask with the next of these.
struct Fake {
    allowed: bool,
    answers: Mutex<VecDeque<Result<Vec<Mail>, AppError>>>,
    asked: Mutex<Vec<(String, i64)>>,
}

fn fake(answers: Vec<Result<Vec<Mail>, AppError>>) -> Fake {
    Fake {
        allowed: true,
        answers: Mutex::new(answers.into()),
        asked: Mutex::default(),
    }
}

impl Mails for Fake {
    fn allowed(&self) -> bool {
        self.allowed
    }

    fn newest(
        &self,
        site: &str,
        since: i64,
        _limit: Duration,
        _halt: &Halt,
    ) -> Result<Vec<Mail>, AppError> {
        self.asked.lock().unwrap().push((site.into(), since));
        self.answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(Vec::new()))
    }
}

const SHORT: Patience = Patience {
    total: Duration::from_millis(200),
    every: Duration::from_millis(20),
    ask: Duration::from_secs(1),
};

fn wait(inbox: &mut Inbox, mails: &Fake, since: i64) -> Outcome {
    inbox.wait(mails, SITE, since, SHORT, &Halt::default())
}

fn code(n: &str) -> Mail {
    mail("Verify", &format!("Your code is {n}."))
}

fn offline() -> Result<Vec<Mail>, AppError> {
    Err(AppError::new(ErrorCode::Io, "Google could not be reached."))
}

#[test]
fn it_asks_again_until_the_mail_is_there() {
    let mails = fake(vec![Ok(Vec::new()), offline(), Ok(vec![code("482913")])]);
    let found = wait(&mut Inbox::default(), &mails, 900);
    assert_eq!(found, Outcome::Found(Found::Code("482913".into())));
    let asked = mails.asked.lock().unwrap().clone();
    assert_eq!(asked, vec![(SITE.to_string(), 900); 3]);
}

#[test]
fn it_does_not_give_the_same_code_twice_or_one_from_before() {
    let mails = fake(vec![Ok(vec![code("482913")])]);
    let mut inbox = Inbox::default();
    assert!(matches!(wait(&mut inbox, &mails, 900), Outcome::Found(_)));
    assert_eq!(wait(&mut inbox, &mails, 900), Outcome::Nothing);
    // Asked for again later: what arrived before does not answer it.
    let mails = fake(vec![Ok(vec![code("111111")])]);
    assert_eq!(wait(&mut Inbox::default(), &mails, 2000), Outcome::Nothing);
}

#[test]
fn it_says_why_there_is_none() {
    let mut not_allowed = fake(Vec::new());
    not_allowed.allowed = false;
    assert_eq!(
        wait(&mut Inbox::default(), &not_allowed, 0),
        Outcome::Missing("Allow Auto Apply to get codes from Mail, or enter it yourself".into())
    );
    assert!(not_allowed.asked.lock().unwrap().is_empty());

    let off = fake(vec![Err(AppError::validation("Mail is turned off."))]);
    assert_eq!(
        wait(&mut Inbox::default(), &off, 0),
        Outcome::Missing("Mail is turned off. Or enter the code yourself.".into())
    );
    assert_eq!(off.asked.lock().unwrap().len(), 1);

    let away = fake((0..40).map(|_| offline()).collect());
    assert_eq!(
        wait(&mut Inbox::default(), &away, 0),
        Outcome::Missing("Google could not be reached. Or enter the code yourself.".into())
    );
    assert!(away.asked.lock().unwrap().len() > 1);
}

#[test]
fn a_halted_job_stops_waiting() {
    let halt = Halt::default();
    halt.halt();
    let mails = fake(Vec::new());
    let patience = Patience::default();
    let outcome = Inbox::default().wait(&mails, SITE, 0, patience, &halt);
    assert_eq!(outcome, Outcome::Nothing);
    assert_eq!(mails.asked.lock().unwrap().len(), 1);
}
