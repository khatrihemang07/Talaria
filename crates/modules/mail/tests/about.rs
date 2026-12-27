//! The records Mail hands to a module that the user allowed to follow replies. Every name and
//! number here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiUsage, AppError};

const WORK: &str = "Kestrel Labs <jobs@kestrel.example>";
const HIRING: &str = "Fernhill via Greenhouse <no-reply@greenhouse-mail.io>";

fn mail(n: u32, from: &str, subject: &str, text: &str) -> Message {
    Message::new(&format!("m{n}"), &format!("t{n}"), from, subject, text).ago(i64::from(n))
}

/// What AI says of an application's mail.
fn applied(place: &str, state: &str, company: &str, title: &str, proof: &str) -> Value {
    json!({"place": place, "state": state, "company": company, "title": title, "proof": proof})
}

/// Answers each mail of a request by the first of `by` whose words it holds; any other is a note.
fn say_of(by: Vec<(&'static str, Value)>) -> Script {
    Box::new(move |request, _| {
        let mails: Vec<Value> = request
            .prompt
            .split("<mail n=\"")
            .skip(1)
            .map(|part| {
                let (n, rest) = part.split_once("\">").unwrap();
                let block = rest.split("</mail>").next().unwrap();
                let n: u32 = n.parse().unwrap();
                let mut said = json!({"n": n, "place": "reading", "headline": "A note",
                    "detail": "", "summary": "", "who": "", "facts": [],
                    "need": {"why": "none", "say": "", "by": ""}, "state": "", "number": "",
                    "company": "", "title": "", "proof": ""});
                if let Some((_, more)) = by.iter().find(|(words, _)| block.contains(words)) {
                    for (key, value) in more.as_object().unwrap() {
                        said[key] = value.clone();
                    }
                }
                said
            })
            .collect();
        let value = json!({ "mails": mails });
        Ok(AiAnswer {
            text: value.to_string(),
            value: Some(value),
            record: Some(1),
            usage: Some(AiUsage::default()),
        })
    })
}

/// Connected and read, with a module beside it that the user has allowed to follow replies.
fn world(messages: Vec<Message>, script: Script) -> World {
    let mut world = World::new(messages);
    world.asker = Some(Arc::default());
    *world.ai.script.lock().unwrap() = Some(script);
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.call(
        "module_setting_set",
        json!({"id": "apply", "key": "replies", "value": true}),
    );
    world
}

fn start_reading(world: &World) {
    world.act("sorting_start", Value::Null);
    world.act("sorting_on", Value::Null);
    world.act("sorting_start", Value::Null);
    until(|| (world.query("overview", Value::Null)["sorting"]["left"] == 0).then_some(()));
}

fn ask(world: &World, input: Value) -> Result<Vec<Value>, AppError> {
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
        "about",
        input,
        Duration::from_secs(20),
        move |result| done.send(result).unwrap(),
    )?;
    let answer = answered.recv_timeout(Duration::from_secs(25)).unwrap()?;
    Ok(answer["mails"].as_array().unwrap().clone())
}

fn threads(mails: &[Value]) -> Vec<&str> {
    mails
        .iter()
        .map(|m| m["thread"].as_str().unwrap())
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

fn inbox() -> World {
    let proof = "We have received your application for Data Analyst.";
    world(
        vec![
            mail(10, WORK, "Your application", proof),
            mail(
                20,
                "Oakline <hr@oakline.example>",
                "Your application at Oakline",
                "Oakline will not take it further.",
            ),
            mail(
                30,
                "Riverside <news@riverside.example>",
                "Garden notes",
                "Kestrel Labs came to the garden.",
            ),
            mail(40, WORK, "Win a job", "Pay to be placed at Kestrel Labs."),
            mail(
                50,
                WORK,
                "Your verification code",
                "Your verification code is 482913. Kestrel Labs.",
            ),
        ],
        say_of(vec![
            (
                "Data Analyst",
                applied(
                    "jobs/applications",
                    "applied",
                    "",
                    "Data Analyst",
                    "We have received your application",
                ),
            ),
            (
                "take it further",
                applied("jobs/applications", "rejected", "Oakline", "", ""),
            ),
            (
                "Pay to be placed",
                applied("jobs/junk", "", "Kestrel Labs", "", ""),
            ),
        ]),
    )
}

#[test]
fn only_applications_of_what_is_named_are_handed_over_and_each_is_recorded_once() {
    let world = inbox();
    start_reading(&world);
    let asked = json!({"companies": ["Kestrel Labs Pvt Ltd"], "since": 0});
    let mails = ask(&world, asked.clone()).unwrap();
    assert_eq!(threads(&mails), ["t10"]);
    let one = &mails[0];
    assert_eq!(one["mail"], "m10");
    assert_eq!(one["sender"], "Kestrel Labs");
    assert_eq!(one["subject"], "Your application");
    assert_eq!(one["kind"], "received");
    assert_eq!(one["sentence"], "We have received your application");
    assert_eq!(one["asks"], Value::Null);
    assert_eq!(handed(&world), ["jobs@kestrel.example: Your application"]);
    ask(&world, asked).unwrap();
    assert_eq!(handed(&world).len(), 1);
    // Named by nothing, nothing is handed over.
    assert!(ask(&world, json!({"since": 0})).unwrap().is_empty());
    // Not what came before the moment asked from.
    let later = json!({"companies": ["Kestrel Labs"], "since": NOW});
    assert!(ask(&world, later).unwrap().is_empty());
}

#[test]
fn nothing_is_given_before_the_user_pressed_start() {
    let world = inbox();
    let error = ask(&world, json!({"companies": ["Kestrel Labs"]})).unwrap_err();
    assert_eq!(
        error.message,
        "Press Start in Mail first, so that your mail is read."
    );
    let modules = world.call("modules_list", Value::Null);
    assert_eq!(modules[1]["links"][1]["unavailable"], error.message);
    assert!(handed(&world).is_empty());
}

#[test]
fn a_quiet_sender_and_a_trashed_mail_are_never_handed_over() {
    let world = inbox();
    start_reading(&world);
    let asked = json!({"companies": ["Kestrel Labs", "Oakline"]});
    assert_eq!(
        threads(&ask(&world, asked.clone()).unwrap()),
        ["t10", "t20"]
    );
    world.act(
        "keep_from_ai",
        json!({"address": "jobs@kestrel.example", "on": true}),
    );
    world.act("trash", json!({"ids": ["t20"]}));
    assert!(ask(&world, asked).unwrap().is_empty());
}

#[test]
fn a_hiring_system_counts_only_with_the_company_the_title_or_the_number() {
    let world = world(
        vec![mail(
            10,
            HIRING,
            "Application received",
            "Thanks for applying as Platform Engineer.",
        )],
        say_of(vec![(
            "Platform Engineer",
            applied("jobs/applications", "applied", "", "Platform Engineer", ""),
        )]),
    );
    start_reading(&world);
    let site = json!({"companies": ["Umbra"], "sites": ["boards.greenhouse-mail.io"]});
    assert!(ask(&world, site).unwrap().is_empty());
    let title = json!({"titles": ["Platform Engineer"]});
    assert_eq!(threads(&ask(&world, title).unwrap()), ["t10"]);
    let thread = json!({"threads": ["t10"]});
    assert_eq!(threads(&ask(&world, thread).unwrap()), ["t10"]);
}

#[test]
fn a_conversation_moved_out_of_jobs_is_no_longer_given_also_when_named() {
    let world = inbox();
    start_reading(&world);
    let asked = json!({"companies": ["Kestrel Labs"], "threads": ["t10"]});
    assert_eq!(threads(&ask(&world, asked.clone()).unwrap()), ["t10"]);
    let moved = world.act(
        "move",
        json!({"ids": ["t10"], "section": "reading", "only": true}),
    );
    assert!(ask(&world, asked.clone()).unwrap().is_empty());
    world.undo(&moved).unwrap();
    assert_eq!(threads(&ask(&world, asked).unwrap()), ["t10"]);
}

#[test]
fn a_short_or_common_name_counts_only_as_the_records_own_company() {
    let world = inbox();
    start_reading(&world);
    // Both stand in a sender's address.
    for name in ["HR", "Jobs"] {
        let asked = json!({ "companies": [name] });
        assert!(ask(&world, asked).unwrap().is_empty(), "{name}");
    }
}

#[test]
fn a_hiring_systems_mail_of_another_company_is_not_taken_by_its_title() {
    let world = world(
        vec![mail(
            10,
            HIRING,
            "Application received",
            "Thanks for applying to Fernhill as Platform Engineer.",
        )],
        say_of(vec![(
            "Platform Engineer",
            applied(
                "jobs/applications",
                "applied",
                "Fernhill",
                "Platform Engineer",
                "",
            ),
        )]),
    );
    start_reading(&world);
    let other = json!({"companies": ["Umbra"], "titles": ["Platform Engineer"]});
    assert!(ask(&world, other).unwrap().is_empty());
    let longer = json!({"companies": ["Fernhill Labs"], "titles": ["Platform Engineer"]});
    assert_eq!(threads(&ask(&world, longer).unwrap()), ["t10"]);
}

#[test]
fn what_could_be_a_code_is_left_out_of_the_sentence() {
    let proof = "Your application AB12345 was received.";
    let world = world(
        vec![mail(10, WORK, "Your application", proof)],
        say_of(vec![(
            "AB12345",
            applied("jobs/applications", "applied", "", "", proof),
        )]),
    );
    start_reading(&world);
    let mails = ask(&world, json!({"companies": ["Kestrel Labs"]})).unwrap();
    assert_eq!(mails[0]["sentence"], "Your application ••• was received.");
}

#[test]
fn a_mail_held_in_doubt_is_never_handed_over() {
    // Two numbers that could be the code. A day on, AI reads it without them.
    let text = "Your OTP is 482913 or 771204. We have your application for Data Analyst.";
    let world = world(
        vec![mail(25 * 60, WORK, "Your application", text)],
        say_of(vec![(
            "Data Analyst",
            applied("jobs/applications", "applied", "", "Data Analyst", ""),
        )]),
    );
    start_reading(&world);
    let record = world.conversation("t1500")["record"].clone();
    assert_eq!(record["place"], "jobs/applications");
    let asked = json!({"companies": ["Kestrel Labs"], "threads": ["t1500"]});
    assert!(ask(&world, asked).unwrap().is_empty());
}

#[test]
fn what_is_moved_to_spam_is_no_longer_given() {
    let world = inbox();
    start_reading(&world);
    let asked = json!({"companies": ["Kestrel Labs", "Oakline"]});
    assert_eq!(
        threads(&ask(&world, asked.clone()).unwrap()),
        ["t10", "t20"]
    );
    for message in &mut world.google().messages {
        if message.id == "m20" {
            message.labels = vec!["SPAM".into()];
        }
    }
    world.google().touch("t20");
    world.check_until(|| (threads(&ask(&world, asked.clone()).unwrap()) == ["t10"]).then_some(()));
}

#[test]
fn a_hundred_at_a_time_newest_first_and_the_rest_before_the_last() {
    let messages = (1..=105)
        .map(|n| mail(n, WORK, "Your application", "We have your application."))
        .collect();
    let world = world(
        messages,
        say_of(vec![(
            "your application",
            applied("jobs/applications", "applied", "", "", ""),
        )]),
    );
    start_reading(&world);
    let asked = json!({"companies": ["Kestrel Labs"]});
    let first = ask(&world, asked.clone()).unwrap();
    assert_eq!((first.len(), &first[0]["thread"]), (100, &json!("t1")));
    let mut older = asked;
    older["before"] = first[99]["at"].clone();
    let rest = ask(&world, older).unwrap();
    // The one the page ended with, again, and the five that did not fit.
    assert_eq!(rest.len(), 6);
    assert_eq!(rest[5]["thread"], "t105");
}

#[test]
fn no_link_goes_along_in_any_field() {
    let text = "Kestrel example.com/apply/k9 has your application for Analyst www.kestrel.example \
                under https://kestrel.example/r/1.";
    let proof = "has your application for Analyst www.kestrel.example";
    let world = world(
        vec![mail(10, WORK, "Your application", text)],
        say_of(vec![(
            "Analyst",
            applied(
                "jobs/applications",
                "applied",
                "example.com/apply/k9",
                "Analyst www.kestrel.example",
                proof,
            ),
        )]),
    );
    start_reading(&world);
    let mails = ask(&world, json!({"threads": ["t10"]})).unwrap();
    let told = mails[0].to_string();
    assert!(!told.contains("www."), "{told}");
    assert!(!told.contains("://"), "{told}");
    assert!(!told.contains("example.com/apply"), "{told}");
}
