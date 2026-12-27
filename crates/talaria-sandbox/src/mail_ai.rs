//! Made-up readings and answers for Mail, so that sorting can be tried on the invented mailbox.
//! It goes by a few words of each mail; nothing here reads as well as AI does.

use serde_json::{Value, json};
use talaria_core::AiRequest;

/// Words that lead to a place, the first that fits.
const PLACES: [(&str, &[&str]); 13] = [
    ("shopping/offers", &["sale", "% off", "offer", "coupon"]),
    ("jobs/to-do", &["interview", "coding test", "take the test"]),
    ("jobs/applications", &["application", "applied"]),
    ("jobs/alerts", &["new jobs", "openings"]),
    ("banking/statements", &["statement"]),
    ("banking/to-pay", &["bill", "payment due", "amount due"]),
    ("banking/payments", &["receipt", "payment", "paid"]),
    ("shopping/arriving", &["order", "delivery", "parcel"]),
    ("travel/coming", &["flight", "ticket", "booking", "trip"]),
    ("accounts/signins", &["sign-in", "new device"]),
    ("accounts/terms", &["terms", "privacy"]),
    ("reading", &["newsletter", "digest", "letter", "bulk: yes"]),
    ("social", &["replies", "follower", "invitation"]),
];

fn cut(text: &str, words: usize) -> String {
    text.split_whitespace()
        .take(words)
        .collect::<Vec<_>>()
        .join(" ")
}

/// One mail of a request, read in the plainest way.
fn reading(n: usize, block: &str, places: &[&str]) -> Value {
    let (head, body) = block.split_once("\n\n").unwrap_or((block, ""));
    let line = |name: &str| {
        head.lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap_or_default()
    };
    let subject = line("Subject: ");
    let name = line("From: ");
    let name = name.split_once(" (").map_or(name, |(name, _)| name);
    let all = block.to_lowercase();
    let place = PLACES
        .iter()
        .find(|(place, words)| places.contains(place) && words.iter().any(|w| all.contains(w)))
        .map(|(place, _)| *place)
        .or_else(|| places.contains(&"people").then_some("people"))
        .unwrap_or("unsure");
    let first = body
        .lines()
        .map(str::trim)
        .find(|l| l.split_whitespace().count() > 3)
        .unwrap_or_default();
    let why = match place {
        "jobs/to-do" => "job",
        "banking/to-pay" => "money",
        "people" if body.contains('?') => "person",
        _ => "none",
    };
    let say = match why {
        "job" => "Your turn",
        "money" => "To pay",
        "person" => "Wants a reply",
        _ => "",
    };
    let job = place.starts_with("jobs/");
    json!({
        "n": n, "place": place, "headline": cut(subject, 6), "detail": cut(first, 14),
        "summary": cut(first, 40), "who": name, "facts": [],
        "need": {"why": why, "say": say, "by": ""}, "state": "", "number": "",
        "company": if job { name } else { "" }, "title": "",
        "proof": if job { first } else { "" },
    })
}

fn readings(request: &AiRequest, names: &Value) -> Value {
    let places: Vec<&str> = names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mails: Vec<Value> = request
        .prompt
        .split("<mail n=\"")
        .skip(1)
        .enumerate()
        .map(|(n, part)| {
            let block = part.split_once("\">\n").map_or(part, |(_, rest)| rest);
            let block = block.split("\n</mail>").next().unwrap_or_default();
            reading(n + 1, block, &places)
        })
        .collect();
    json!({ "mails": mails })
}

/// The numbers of the mails that share a word with the folder.
fn belongs(prompt: &str) -> Value {
    let (folder, mails) = prompt.split_once("\nMails:\n").unwrap_or((prompt, ""));
    let folder = folder
        .replace("Folder: ", "")
        .replace("What belongs in it: ", "")
        .to_lowercase();
    let words: Vec<&str> = folder
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 3)
        .collect();
    let numbers: Vec<u32> = mails
        .lines()
        .filter_map(|line| {
            let (n, text) = line.split_once(". ")?;
            let text = text.to_lowercase();
            words
                .iter()
                .any(|w| text.contains(w))
                .then(|| n.parse().ok())?
        })
        .collect();
    json!({ "belongs": numbers })
}

/// The answers made up for the invented mails, by subject.
const ANSWERS: &str = include_str!("mail_answers.json");

/// The made-up answer to a question about the mail of `subject`: to the question itself, or else
/// to one whose words it holds.
fn known(subject: &str, said: &str) -> Option<String> {
    let all: Value = serde_json::from_str(ANSWERS).ok()?;
    let answers = all[subject].as_array()?;
    let said = said.trim();
    let asked = |a: &&Value| {
        let question = a["question"].as_str().unwrap_or_default();
        question.eq_ignore_ascii_case(said)
    };
    let near = |a: &&Value| {
        a["words"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|w| said.contains(&w.to_lowercase()))
    };
    let found = answers
        .iter()
        .find(asked)
        .or_else(|| answers.iter().find(near))?;
    found["answer"].as_str().map(String::from)
}

fn outcome(prompt: &str) -> Value {
    let said = prompt
        .split_once("\nThey say now:\n")
        .map_or("", |(_, said)| said)
        .to_lowercase();
    let subject = prompt
        .lines()
        .find_map(|l| l.strip_prefix("Subject: "))
        .unwrap_or_default();
    let mut subjects = prompt.lines().filter_map(|l| l.strip_prefix("Subject: "));
    let answer = subjects.find_map(|s| known(s, &said));
    let (outcome, text) = if let Some(answer) = answer.filter(|_| said.contains('?')) {
        ("answer", answer)
    } else if said.contains('?') {
        let text = format!("The Sandbox made this answer up. The mail is about: {subject}");
        ("answer", text)
    } else if said.contains("done") || said.contains("handled") {
        ("done", String::new())
    } else if ["not ", "won't", "bad company", "terrible"]
        .iter()
        .any(|w| said.contains(w))
    {
        ("dropped", String::new())
    } else {
        ("note", String::new())
    };
    json!({"outcome": outcome, "text": text})
}

/// The answer to a request of Mail's about sorting; nothing for any other, such as a reply.
pub(crate) fn answer(request: &AiRequest) -> Option<Value> {
    let asked = &request.schema.as_ref()?["properties"];
    let names = &asked["mails"]["items"]["properties"]["place"]["enum"];
    if names.is_array() {
        Some(readings(request, names))
    } else if asked["belongs"].is_object() {
        Some(belongs(&request.prompt))
    } else if asked["outcome"].is_object() {
        Some(outcome(&request.prompt))
    } else {
        None
    }
}
