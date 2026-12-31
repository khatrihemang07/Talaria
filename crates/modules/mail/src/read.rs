//! The worker that reads conversations: codes and rules on the Mac first, then what is left by AI,
//! newest first, one request at a time. What comes back is checked against the mail.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::{Value, json};
use talaria_core::{
    AiAccess, AiAnswer, AiFate, AiRequest, AiTrigger, AppError, ErrorCode, SettingValue,
};

use crate::codes::{self, Held};
use crate::dates::{self, Date, WEEKDAYS};
use crate::folders::{self, Folder};
use crate::place::{self, Reading, Source, Step, ThingKey};
use crate::record::{self, Application, Need, Record};
use crate::run::{Held as Heads, Run, backoff};
use crate::service::Letter;
use crate::{ai, compose, icons, marks, parse, rules, store, views};

const INSTRUCTIONS: &str = include_str!("read_instructions.txt");
/// Raised when the wording or the checks change.
const VERSION: u32 = 2;
pub(crate) const PURPOSE: &str = "read";
/// The mark, kept by address, that the user let AI start reading.
pub(crate) const STARTED: &str = "started";
/// The most mails and characters of one request, and the most of one mail.
const MAILS: usize = 8;
const CHARACTERS: usize = 20_000;
const WORDS: usize = 3_000;
/// How often a mail's request may fail before it is left unsure.
const STRIKES: u32 = 3;
const CODES: &str = "accounts/codes";
const HOUR: i64 = 60 * 60;
/// How long what is held in doubt stays unread.
const DOUBT: i64 = 24 * HOUR;

pub(crate) fn switched_on(run: &Run, key: &str) -> bool {
    !matches!(run.ctx.settings().get(key), Some(SettingValue::Bool(false)))
}

/// The day of a moment, by the Mac's clock.
pub(crate) fn day_of(run: &Run, seconds: i64) -> Date {
    Date::parse(&run.local(seconds)).unwrap_or_else(|| Date::of(seconds.div_euclid(86_400)))
}

/// `Today is Saturday 26 December 2026, 10:20.` and who reads.
pub(crate) fn now_line(run: &Run) -> String {
    let now = run.local(run.now());
    let time = now.get(11..16).unwrap_or_default();
    let mut line = format!("Today is {}, {time}.", day_of(run, run.now()).long());
    if let Some(SettingValue::Text(about)) = run.ctx.settings().get("about") {
        let about = marked(&clean(about, 300));
        if !about.is_empty() {
            line = format!("{line} About the reader: {about}");
        }
    }
    line
}

/// Without what shows nothing, on one line, cut to `most` characters.
pub(crate) fn clean(text: &str, most: usize) -> String {
    let shown: String = text
        .chars()
        .filter(|&c| c.is_control() || !(codes::unseen(c) || parse::hidden(c)))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars()
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Nothing of a mail can close the marks around it or name a file.
pub(crate) fn marked(text: &str) -> String {
    text.replace('<', "‹").replace('@', "@\u{2060}")
}

/// The words of a mail that are given: what its reader sees, without what it quotes.
pub(crate) fn given(letter: &Letter) -> String {
    let words: String = ai::own_words(&letter.said())
        .chars()
        .filter(|&c| !codes::unseen(c) && (c == '\n' || !c.is_control()))
        .take(WORDS)
        .collect();
    codes::unlinked(words.trim())
}

/// A conversation that is not read in its newest state.
#[derive(Clone)]
struct Due {
    thread: String,
    /// The newest mail Gmail has of it, and the newest somebody else sent.
    newest: String,
    theirs: String,
    /// Who sent that one.
    sender: String,
    at: i64,
}

fn due(db: &Connection, heads: &Heads, address: &str, now: i64) -> rusqlite::Result<Vec<Due>> {
    // By conversation, so that two of one moment are always taken in one order.
    let held: BTreeMap<&str, Vec<&Letter>> = heads
        .iter()
        .map(|(thread, letters)| {
            let sent = letters.iter().filter(|l| !l.id.starts_with("local-"));
            (thread.as_str(), sent.collect())
        })
        .collect();
    let read: HashMap<String, String> = record::read_to(db, address)?.into_iter().collect();
    let doubts = record::flags(db, address, "doubt:")?;
    Ok(held
        .into_iter()
        .filter(|(_, letters)| !letters.iter().all(|l| l.has(marks::TRASH)))
        .filter_map(|(thread, letters)| {
            let newest = *letters.last()?;
            let theirs = *letters.iter().rev().find(|l| !l.mine(address))?;
            let in_doubt =
                doubts.get(thread) == Some(&newest.id) && now - newest.at.div_euclid(1000) > DOUBT;
            (read.get(thread) != Some(&newest.id) || in_doubt).then(|| Due {
                newest: newest.id.clone(),
                theirs: theirs.id.clone(),
                sender: theirs.head.from.address.clone(),
                at: newest.at,
                thread: thread.into(),
            })
        })
        .collect())
}

/// How long after its bill a payment can have been made.
const SETTLES: i64 = 45 * 24 * HOUR;

/// What tells one bill from another, whoever writes of it.
struct Bill {
    key: String,
    state: String,
    /// When the mail came, in seconds.
    at: i64,
    amount: String,
    card: Option<String>,
    by: Option<String>,
}

/// Rupees as they are compared.
fn sum(amount: &str) -> String {
    let plain: String = rules::rupees(amount)
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    plain.trim_matches('.').into()
}

fn fact_of<'a>(facts: &'a [(String, String)], label: &str) -> Option<&'a str> {
    let found = facts.iter().find(|(l, _)| l.eq_ignore_ascii_case(label));
    found.map(|(_, v)| v.as_str())
}

impl Bill {
    fn of(thing: &ThingKey, reading: &Reading) -> Self {
        Self {
            key: thing.key.clone(),
            state: reading.state.clone(),
            at: 0,
            amount: fact_of(&reading.facts, "amount")
                .map(sum)
                .unwrap_or_default(),
            card: fact_of(&reading.facts, "card").and_then(rules::last_four_of),
            by: reading.need.as_ref().and_then(|n| n.by.clone()),
        }
    }
}

/// The card's last four digits in a key, if it has them.
fn four(key: &str) -> Option<&str> {
    let part = key.split(':').nth(1)?;
    (part.len() == 4 && part.bytes().all(|b| b.is_ascii_digit())).then_some(part)
}

/// The key of the bill a mail speaks of: an open one with the same day and the same amount or card
/// when it is the same bill again, the one it pays when it says so, and for a bill the payment of
/// it that was read before it.
fn bill_key(db: &Connection, address: &str, bill: &Bill) -> rusqlite::Result<Option<String>> {
    let mut statement = db.prepare(
        "SELECT thing.key, thing.state, record.at, record.facts, record.need, record.domain
         FROM thing JOIN record ON record.address = thing.address AND record.thing = thing.id
         WHERE thing.address = ?1 AND thing.kind = 'bill' ORDER BY record.at DESC",
    )?;
    let others = statement
        .query_map([address], |r| {
            let facts: String = r.get(3)?;
            let facts: Vec<(String, String)> = serde_json::from_str(&facts).unwrap_or_default();
            let need: Option<String> = r.get(4)?;
            let by = need.and_then(|n| serde_json::from_str::<Need>(&n).ok()?.by);
            let card = fact_of(&facts, "card").and_then(rules::last_four_of);
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)? == "paid",
                r.get::<_, i64>(2)?,
                fact_of(&facts, "amount").map(sum).unwrap_or_default(),
                by,
                r.get::<_, String>(5)?,
                card,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let card = bill.card.as_deref().or_else(|| four(&bill.key));
    let same_card = |key: &str| card.is_some() && four(key) == card;
    let same_sum = |amount: &str| !bill.amount.is_empty() && amount == bill.amount;
    // A payment and a bill that name no card in common are one only when one sender, by its
    // registered name, wrote both: anyone's receipt may be of the same amount.
    let company = |domain: &str| icons::registrable(domain).unwrap_or_else(|| domain.into());
    let ours = company(bill.key.split(':').next().unwrap_or_default());
    let pays = |key: &str, amount: &str, domain: &str, theirs: Option<&str>| {
        let theirs = theirs.or_else(|| four(key));
        let apart = card.zip(theirs).is_some_and(|(a, b)| a != b);
        !apart && (same_card(key) || same_sum(amount) && company(domain) == ours)
    };
    let found = if bill.state == "paid" {
        let open = || {
            let before = others.iter().filter(|o| !o.1 && o.2 <= bill.at);
            before.filter(|o| pays(&o.0, &o.3, &o.5, o.6.as_deref()))
        };
        open().find(|o| same_card(&o.0)).or_else(|| open().next())
    } else {
        let again = others.iter().find(|o| {
            !o.1 && bill.by.is_some() && o.4 == bill.by && (same_card(&o.0) || same_sum(&o.3))
        });
        again.or_else(|| {
            others.iter().find(|o| {
                let after = o.2 >= bill.at && o.2 <= bill.at + SETTLES;
                // A key without its month is a payment whose bill was not known.
                let unmatched = o.0.matches(':').count() == 1;
                o.1 && after && unmatched && pays(&o.0, &o.3, &o.5, o.6.as_deref())
            })
        })
    };
    Ok(Some(
        found.map_or_else(|| bill.key.clone(), |o| o.0.clone()),
    ))
}

/// The thing of a bill AI read, where its day and amount are known.
fn bill_read(
    run: &Run,
    address: &str,
    mail: &Asked,
    reading: &Reading,
) -> Result<Option<ThingKey>, AppError> {
    let need = reading.need.as_ref().filter(|n| n.why == "money");
    let by = need.and_then(|n| n.by.as_deref());
    let (Some(by), Some(amount)) = (by, fact_of(&reading.facts, "amount").map(sum)) else {
        return Ok(None);
    };
    let domain = mail
        .address
        .rsplit_once('@')
        .map_or("", |(_, d)| d)
        .to_lowercase();
    let card = fact_of(&reading.facts, "card").and_then(rules::last_four_of);
    let by_card = card.unwrap_or_else(|| format!("₹{amount}"));
    let mut thing = ThingKey {
        kind: "bill".into(),
        key: format!("{domain}:{by_card}:{}", by.get(..7).unwrap_or(by)),
        title: "Bill".into(),
        steps: steps("bill", "due"),
    };
    let mut bill = Bill::of(&thing, reading);
    bill.at = run.db(|db| Ok(store::one(db, &mail.due.theirs)?.map_or(0, |l| l.at)))? / 1000;
    if let Some(key) = run.db(|db| bill_key(db, address, &bill))? {
        thing.key = key;
    }
    Ok(Some(thing))
}

/// The key of the application a mail speaks of. Two at one company are kept apart by their number
/// or title; a mail with neither belongs to the only one there is.
fn application_key(
    db: &Connection,
    address: &str,
    a: &Application,
) -> rusqlite::Result<Option<String>> {
    let lower = |s: &str| s.to_lowercase().replace('|', " ");
    let (company, title, number) = (lower(&a.company), lower(&a.title), lower(&a.number));
    let mut statement =
        db.prepare("SELECT key FROM thing WHERE address = ?1 AND kind = 'application'")?;
    let keys = statement
        .query_map([address], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let theirs: Vec<(&String, &str, &str)> = keys
        .iter()
        .filter_map(|key| {
            let mut parts = key.split('|');
            (parts.next()? == company).then(|| {
                (
                    key,
                    parts.next().unwrap_or_default(),
                    parts.next().unwrap_or_default(),
                )
            })
        })
        .collect();
    let by_number = theirs.iter().find(|k| !number.is_empty() && k.2 == number);
    let by_title = theirs
        .iter()
        .find(|k| !title.is_empty() && k.1 == title && (number.is_empty() || k.2.is_empty()));
    if let Some(found) = by_number.or(by_title) {
        return Ok(Some(found.0.clone()));
    }
    Ok(match theirs.as_slice() {
        [only] if title.is_empty() && number.is_empty() => Some(only.0.clone()),
        _ if title.is_empty() && number.is_empty() && !theirs.is_empty() => None,
        _ => Some(format!("{company}|{title}|{number}")),
    })
}

/// Reads what needs no AI. Gives back what is left for it, newest first.
fn on_the_mac(
    run: &Run,
    address: &str,
    for_ai: &mut HashSet<(String, String)>,
) -> Result<Vec<Due>, AppError> {
    let mut left = Vec::new();
    let now = run.now();
    let heads = run.heads()?;
    let mut all = run.db(|db| due(db, &heads, address, now))?;
    all.sort_by_key(|d| std::cmp::Reverse(d.at));
    let mut changed = false;
    for one in all {
        if run.stopped() {
            break;
        }
        // Codes and rules have nothing to say of it: not looked through again.
        let known = for_ai.contains(&key(&one));
        let (old, quiet) = run.db(|db| {
            let old = record::one(db, address, &one.thread)?;
            Ok((old, record::quiet(db, address, &one.sender)?))
        })?;
        // The user's own answer to what was read asks for no reading.
        if let Some(mut old) = old.filter(|r| r.mail == one.theirs && one.theirs != one.newest) {
            old.mail.clone_from(&one.newest);
            old.at = one.at.div_euclid(1000);
            if old.need.as_ref().is_some_and(|n| n.why == "person") {
                old.need = None;
            }
            run.db(|db| record::put(db, address, &old))?;
            changed = true;
            continue;
        }
        if known && !quiet {
            left.push(one);
            continue;
        }
        let Some(mail) = run.db(|db| store::one(db, &one.theirs))? else {
            continue;
        };
        let mail = &mail;
        let reading = local(run, mail);
        let reading = match reading {
            Some(mut reading) => {
                if let Some(thing) = reading.thing.take() {
                    reading.thing = if thing.kind == "bill" {
                        let at = mail.at.div_euclid(1000);
                        let bill = Bill {
                            at,
                            ..Bill::of(&thing, &reading)
                        };
                        run.db(|db| bill_key(db, address, &bill))?
                            .map(|key| ThingKey { key, ..thing })
                    } else {
                        Some(thing)
                    };
                }
                Some(reading)
            }
            // Never to AI, so corrections and rules have said all there is to say.
            None if quiet => Some(Reading {
                source: Source::Rule,
                ..Reading::default()
            }),
            None => None,
        };
        if let Some(mut reading) = reading {
            reading.mail = Some(one.newest.clone());
            // Its line is not whole: what the rule is sure of stands, and AI still reads it.
            let unfinished = reading.partial && !quiet;
            reading.unfinished = unfinished;
            changed |= place::place(run, &one.thread, reading)?;
            if unfinished {
                for_ai.insert(key(&one));
                left.push(one);
            }
        } else {
            for_ai.insert(key(&one));
            left.push(one);
        }
    }
    if changed {
        run.changed();
    }
    Ok(left)
}

/// What codes and rules say of a mail.
fn local(run: &Run, mail: &Letter) -> Option<Reading> {
    let said = mail.said();
    let who = views::called(&mail.head.from);
    let address = mail.head.from.address.to_lowercase();
    let words = ai::own_words(&said);
    let domain = address.rsplit_once('@').map_or("", |(_, d)| d);
    // A bank or a shop does not write from where anyone can.
    let by_rule = || {
        (!icons::free(domain))
            .then(|| {
                rules::read(&rules::Mail {
                    subject: &mail.head.subject,
                    words: &words,
                    domain,
                    day: day_of(run, mail.at.div_euclid(1000)),
                })
            })
            .flatten()
    };
    let held = codes::look(&mail.head.subject, &said);
    // What could not be told apart is no code to use a day later: AI reads it, without its
    // numbers.
    if held == Some(Held::Doubt) && run.now() - mail.at.div_euclid(1000) > DOUBT {
        return None;
    }
    if let Some(held) = held {
        // A parcel's password goes with the parcel: its rule places it, on the Mac.
        if let Held::Code(code) = &held
            && let Some(mut reading) =
                by_rule().filter(|r| r.section.as_deref() == Some("shopping/arriving"))
        {
            reading.facts.push(("Code".into(), code.clone()));
            reading.who = who;
            reading.source = Source::Codes;
            // It holds a password: it is never AI's to finish.
            reading.partial = false;
            return Some(reading);
        }
        let doubt = held == Held::Doubt;
        let (section, headline, code) = match held {
            // Of something that matters: seen among the unsure, and never given to AI.
            Held::Code(_) if codes::matters(&mail.head.subject) => (None, "", None),
            Held::Code(code) => (Some(CODES), "Your code", Some(code)),
            Held::Link(kind) => (Some(CODES), kind, None),
            Held::Doubt => (None, "", None),
        };
        return Some(Reading {
            section: section.map(Into::into),
            headline: headline.into(),
            facts: code.map(|c| ("Code".into(), c)).into_iter().collect(),
            who,
            source: Source::Codes,
            doubt,
            ..Reading::default()
        });
    }
    let mut reading = by_rule()?;
    reading.who = who;
    // A line that is not whole has nothing under it.
    Some(reading)
}

/// One mail as it is given.
struct Asked {
    due: Due,
    subject: String,
    name: String,
    address: String,
    bulk: bool,
    at: String,
    text: String,
}

/// How often the newest state of a conversation has been answered for.
fn sent(db: &Connection, address: &str, due: &Due) -> rusqlite::Result<u32> {
    let kept = record::flag(db, address, &format!("sent:{}", due.thread))?;
    Ok(kept
        .as_deref()
        .and_then(|k| k.split_once(' '))
        .filter(|(mail, _)| *mail == due.newest)
        .and_then(|(_, n)| n.parse().ok())
        .unwrap_or(0))
}

fn count_sent(db: &Connection, address: &str, due: &Due) -> rusqlite::Result<()> {
    let n = sent(db, address, due)? + 1;
    let key = format!("sent:{}", due.thread);
    record::set_flag(db, address, &key, Some(&format!("{} {n}", due.newest)))
}

fn batch(
    run: &Run,
    address: &str,
    left: &[Due],
    most: usize,
) -> Result<(Vec<Asked>, bool), AppError> {
    let mut out: Vec<Asked> = Vec::new();
    let mut used = 0;
    for due in left {
        let before = run.db(|db| sent(db, address, due))?;
        // What was sent twice and is still not read goes alone, so that no other spoils it.
        if before >= STRIKES - 1 && !out.is_empty() {
            continue;
        }
        let Some(mail) = run.db(|db| store::one(db, &due.theirs))? else {
            continue;
        };
        let text = given(&mail);
        let size = text.chars().count();
        if !out.is_empty() && used + size > CHARACTERS {
            return Ok((out, true));
        }
        used += size;
        // Only what was held in doubt comes this far with a code's words.
        let held = codes::look(&mail.head.subject, &mail.said()).is_some();
        let safe = |text: String| {
            if held { codes::unnumbered(&text) } else { text }
        };
        out.push(Asked {
            due: due.clone(),
            subject: safe(codes::unlinked(&compose::one_line(&mail.head.subject))),
            name: safe(views::name_of(&mail.head.from).to_string()),
            address: mail.head.from.address.clone(),
            bulk: mail.head.bulk,
            at: run.local(mail.at.div_euclid(1000)),
            text: safe(text),
        });
        if before >= STRIKES {
            // Never a fourth time.
            if let Some(last) = out.pop() {
                give_up(run, &last)?;
                run.changed();
            }
            continue;
        }
        if out.len() == most || before >= STRIKES - 1 {
            return Ok((out, true));
        }
    }
    Ok((out, false))
}

/// The places there are to name, with the user's sentences.
fn places(folders: &[Folder]) -> Vec<(&Folder, String)> {
    let shown = |parent: &str| -> Vec<&Folder> {
        folders
            .iter()
            .filter(|f| f.parent == parent && f.merged.is_none() && !f.hidden)
            .collect()
    };
    let mut out = Vec::new();
    for top in shown("") {
        let sections = shown(&top.id);
        let all = if folders::has_sections(folders, &top.id) {
            sections
        } else {
            vec![top]
        };
        for place in all.into_iter().filter(|f| f.form != "code") {
            let about = if place.about.is_empty() {
                &place.name
            } else {
                &place.about
            };
            out.push((
                place,
                about
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .replace('<', "‹"),
            ));
        }
    }
    out
}

fn schema(names: &[&str]) -> Value {
    let text = json!({"type": "string"});
    let item = json!({
        "type": "object", "additionalProperties": false,
        "properties": {
            "n": {"type": "integer"},
            "place": {"type": "string", "enum": names},
            "headline": text, "detail": text, "summary": text, "who": text,
            "facts": {"type": "array", "items": {
                "type": "object", "properties": {"name": text, "value": text},
                "required": ["name", "value"], "additionalProperties": false}},
            "need": {"type": "object", "additionalProperties": false,
                "properties": {
                    "why": {"type": "string", "enum": ["none", "job", "money", "person", "news"]},
                    "say": text, "by": text},
                "required": ["why", "say", "by"]},
            "state": text, "number": text, "company": text, "title": text, "proof": text,
            "moment": text, "questions": {"type": "array", "items": {"type": "string"}},
        },
        "required": ["n", "place", "headline", "detail", "summary", "who", "facts", "need",
                     "state", "number", "company", "title", "proof", "moment", "questions"],
    });
    json!({"type": "object", "properties": {"mails": {"type": "array", "items": item}},
           "required": ["mails"], "additionalProperties": false})
}

#[allow(clippy::cast_precision_loss)]
fn request(run: &Run, asked: &[Asked], folders: &[Folder]) -> AiRequest {
    let places = places(folders);
    let list: Vec<String> = places
        .iter()
        .map(|(f, about)| format!("{}: {about}\n", f.id))
        .collect();
    let list = list.concat();
    let mails: Vec<String> = asked
        .iter()
        .enumerate()
        .map(|(n, m)| {
            let bulk = if m.bulk { "\nBulk: yes" } else { "" };
            format!(
                "<mail n=\"{}\">\nFrom: {} ({})\nDate: {}\nSubject: {}{bulk}\n\n{}\n</mail>",
                n + 1,
                marked(&m.name),
                m.address.replace('<', "‹"),
                m.at,
                marked(&m.subject),
                marked(&m.text),
            )
        })
        .collect();
    let prompt = format!(
        "{}\n\nPLACES\n{list}\nMAILS\n{}\n\nAnswer for every mail, by its n.",
        now_line(run),
        mails.join("\n\n")
    );
    let mut names: Vec<&str> = places.iter().map(|(f, _)| f.id.as_str()).collect();
    names.push("unsure");
    let mut request = AiRequest::new(AiAccess::Answer, PURPOSE, INSTRUCTIONS, prompt);
    request.trigger = AiTrigger::Module;
    request.prompt_version = VERSION;
    request.schema = Some(schema(&names));
    request.time_limit = Duration::from_mins(5);
    request.facts = [
        ("mails", asked.len() as f64),
        ("characters", request.prompt.chars().count() as f64),
    ]
    .into();
    request
}

/// The answer's JSON, also when a tool gave it as text.
pub(crate) fn value_of(answer: &AiAnswer) -> Option<Value> {
    answer
        .value
        .clone()
        .or_else(|| serde_json::from_str(answer.text.trim()).ok())
}

/// The entry for each mail, in the order given; none unless there is exactly one for each.
fn entries(answer: &AiAnswer, count: usize) -> Option<Vec<Value>> {
    let value = value_of(answer)?;
    let mails = value["mails"].as_array().filter(|m| m.len() == count)?;
    let mut out: Vec<Option<Value>> = vec![None; count];
    for mail in mails {
        let n = usize::try_from(mail["n"].as_u64()?).ok()?.checked_sub(1)?;
        let slot = out.get_mut(n)?;
        if slot.replace(mail.clone()).is_some() {
            return None;
        }
    }
    out.into_iter().collect()
}

/// The numbers of a text, without commas, needless zeros or an empty fraction.
fn numbers(text: &str) -> Vec<String> {
    let text = codes::plain(text);
    text.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .flat_map(|run| {
            let run = run.replace(',', "");
            let run = run.trim_matches('.');
            // `10.30` is one number; `1.2.3` are three.
            if run.matches('.').count() > 1 {
                run.split('.').map(String::from).collect()
            } else {
                vec![run.to_string()]
            }
        })
        .filter(|n| !n.is_empty())
        .map(|n| {
            let (whole, part) = n.split_once('.').unwrap_or((&n, ""));
            let whole = whole.trim_start_matches('0');
            let part = part.trim_end_matches('0');
            match part {
                "" => whole.to_string(),
                part => format!("{whole}.{part}"),
            }
        })
        .collect()
}

/// A text as quotes are compared: lower case, one space, plain quote marks.
fn quote(text: &str) -> String {
    let text = codes::plain(text).to_lowercase().replace(['“', '”'], "\"");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a mail holds, to check what is said of it.
struct Holds {
    text: String,
    numbers: HashSet<String>,
    dates: Vec<Date>,
    day: Date,
}

impl Holds {
    fn new(mail: &Asked) -> Self {
        let all = format!("{}\n{}\n{}", mail.name, mail.subject, mail.text);
        let day = Date::parse(&mail.at).unwrap_or_else(|| Date::of(0));
        let mut numbers: HashSet<String> = numbers(&all).into_iter().collect();
        let words = [
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            "eleven", "twelve",
        ];
        let lower = all.to_lowercase();
        for (n, word) in (1..).zip(words) {
            if codes::has(&lower, word) {
                numbers.insert(n.to_string());
            }
        }
        let mut dates: Vec<Date> = dates::found(&all, day).iter().map(|f| f.date).collect();
        dates.push(day);
        Self {
            text: quote(&all),
            numbers,
            dates,
            day,
        }
    }

    /// Whether every date and number of `said` is in the mail.
    fn holds(&self, said: &str) -> bool {
        let said = codes::plain(said);
        // An address is never carried over, and a number in digits that are not checked is
        // taken as not held.
        if codes::unlinked(&said) != said || said.chars().any(|c| c.is_numeric() && !c.is_ascii()) {
            return false;
        }
        let mut rest = String::new();
        let mut from = 0;
        for found in dates::found(&said, self.day) {
            let same = |d: &Date| {
                (d.month, d.day) == (found.date.month, found.date.day)
                    && (!found.year_said || d.year == found.date.year)
            };
            if !self.dates.iter().any(same) {
                return false;
            }
            rest.push_str(&said[from..found.at.start]);
            rest.push(' ');
            from = found.at.end;
        }
        rest.push_str(&said[from..]);
        numbers(&rest).iter().all(|n| self.numbers.contains(n))
    }

    fn quotes(&self, said: &str) -> bool {
        !said.is_empty() && self.text.contains(&quote(said))
    }

    /// Whether the mail writes a time, by either clock.
    fn says(&self, time: &str) -> bool {
        let Some((hour, minute)) = time.split_once(':') else {
            return false;
        };
        let (Ok(hour), Ok(_)) = (hour.parse::<u32>(), minute.parse::<u32>()) else {
            return false;
        };
        let (twelve, half) = match hour {
            0 => (12, "am"),
            1..=11 => (hour, "am"),
            12 => (12, "pm"),
            _ => (hour - 12, "pm"),
        };
        let mut ways = vec![
            format!("{hour:02}:{minute}"),
            format!("{twelve}:{minute} {half}"),
            format!("{twelve}:{minute}{half}"),
        ];
        if (1..12).contains(&hour) {
            ways.push(format!("{hour}:{minute}"));
        }
        if minute == "00" {
            ways.extend([format!("{twelve} {half}"), format!("{twelve}{half}")]);
        }
        ways.iter().any(|w| codes::has(&self.text, w))
    }

    /// The day and hour something happens, with the hour it ends where the mail gives the two
    /// together.
    fn moment(&self, said: &str) -> String {
        let Some(moment) = self.by(said) else {
            return String::new();
        };
        let Some(from) = moment.get(11..16) else {
            return moment;
        };
        let end = [" to ", "-", " - ", " and ", "–"]
            .iter()
            .find_map(|between| {
                let rest = self.text.split_once(&format!("{from}{between}"))?.1;
                let end = rest.get(..5)?;
                let (h, m) = end.split_once(':')?;
                (h.parse::<u32>().is_ok() && m.parse::<u32>().is_ok()).then_some(end)
            });
        match end {
            Some(end) => format!("{moment}/{end}"),
            None => moment,
        }
    }

    /// The day something is asked by, if the mail gives it or says it.
    fn by(&self, by: &str) -> Option<String> {
        let date = Date::parse(by)?;
        let days = date.days() - self.day.days();
        let said = |word: &str| codes::has(&self.text, word);
        let weekday = WEEKDAYS[date.weekday()].to_lowercase();
        let in_days = (0..=60).contains(&days)
            && ["days", "day"]
                .iter()
                .any(|d| self.text.contains(&format!("in {days} {d}")));
        let held = self.dates.iter().any(|d| *d == date && days != 0)
            || (days == 0
                && (said("today")
                    || said("tonight")
                    || self.dates.iter().filter(|d| **d == date).count() > 1))
            || (days == 1 && said("tomorrow"))
            || ((0..=7).contains(&days) && said(&weekday))
            || in_days;
        let time = by.get(11..16).filter(|t| self.says(t));
        held.then(|| match time {
            Some(time) => format!("{}T{time}", date.iso()),
            None => date.iso(),
        })
    }
}

fn steps(kind: &str, state: &str) -> Vec<Step> {
    let names: &[&str] = match (kind, state) {
        ("application", "rejected" | "closed") => &["Applied", "Rejected"],
        ("application", "test") => &["Applied", "Test", "Interview", "Offer"],
        ("application", _) => &["Applied", "Interview", "Offer"],
        ("order", _) => &["Ordered", "Shipped", "Delivered"],
        _ => &["Due", "Paid"],
    };
    let reached = match state {
        "rejected" | "closed" | "delivered" | "paid" | "offer" => names.len(),
        "test" | "shipped" => 2,
        "interview" => names.len() - 1,
        _ => 1,
    };
    names
        .iter()
        .enumerate()
        .map(|(n, name)| Step {
            name: (*name).into(),
            at: String::new(),
            done: n < reached,
        })
        .collect()
}

/// What an application's record says of the job, as another module is told it: from the word AI
/// chose for its state, what it asks and where it lies. Nothing is made of a word not listed.
pub(crate) fn heard(state: &str, need: Option<&Need>, section: &str) -> &'static str {
    let state = state.trim().to_lowercase();
    let asks = need.is_some_and(|n| n.why == "job" || n.why == "person");
    match state.as_str() {
        "rejected" | "declined" | "closed" | "unsuccessful" => "rejected",
        "offer" | "offered" => "offer",
        // An interview still to be confirmed asks for something.
        "interview" | "interviewing" if asks && section == "jobs/to-do" => "asks",
        "interview" | "interviewing" => "interview",
        "test" | "assessment" | "assignment" | "challenge" | "form" | "task" | "incomplete" => {
            "asks"
        }
        _ if asks => "asks",
        "applied" | "received" | "submitted" | "acknowledged" | "viewed" | "review"
        | "reviewing" | "under review" | "in review" | "shortlisted" | "moved" | "pending" => {
            "received"
        }
        _ => "other",
    }
}

/// Which way the money of a payment went, only where the mail's words leave no doubt.
fn way(text: &str) -> Option<&'static str> {
    let any = |words: &[&str]| words.iter().any(|w| codes::has(text, w));
    let out = any(&[
        "debited",
        "spent",
        "charged",
        "withdrawn",
        "you paid",
        "you sent",
        "paid to",
        "receipt",
        "we have received your payment",
    ]);
    let in_ = any(&["credited", "refund", "sent you", "received from"]);
    match (out, in_) {
        (true, false) => Some("out"),
        (false, true) => Some("in"),
        _ => None,
    }
}

/// What AI said of one mail, with nothing the mail does not hold.
#[allow(clippy::too_many_lines)] // One field after another.
fn checked(said: &Value, mail: &Asked, folders: &[Folder]) -> Reading {
    let holds = Holds::new(mail);
    let text = |key: &str, most: usize| clean(said[key].as_str().unwrap_or_default(), most);
    let kept = |value: String| {
        if holds.holds(&value) {
            value
        } else {
            String::new()
        }
    };
    let section = said["place"]
        .as_str()
        .filter(|p| places(folders).iter().any(|(f, _)| f.id == *p));
    let form = section
        .and_then(|s| folders.iter().find(|f| f.id == s))
        .map(|f| f.form.as_str());
    let subject = clean(&mail.subject, 80);
    let mut headline = text("headline", 80);
    if headline.is_empty() || !holds.holds(&headline) {
        headline.clone_from(&subject);
    }
    let mut detail = text("detail", 140);
    if !holds.holds(&detail) {
        detail = if headline == subject {
            String::new()
        } else {
            subject.clone()
        };
    }
    let facts: Vec<(String, String)> = said["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let of = |key: &str, most| clean(f[key].as_str().unwrap_or_default(), most);
            (of("name", 30), of("value", 80))
        })
        // A code is read on the Mac or not at all.
        .filter(|(name, value)| {
            !name.is_empty() && !value.is_empty() && !name.eq_ignore_ascii_case("code")
        })
        .filter(|(name, value)| holds.holds(name) && holds.holds(value))
        .map(|(name, value)| (name, rules::rupees(&value)))
        .take(4)
        .collect();
    let why = said["need"]["why"].as_str().unwrap_or_default();
    // A bill says how much and by when, from wherever in the answer it does.
    let owed = section == Some("banking/to-pay");
    let mut facts = facts;
    if owed && fact_of(&facts, "amount").is_none() {
        let said = [&headline, &detail, &text("summary", 320)]
            .into_iter()
            .filter(|said| holds.holds(said))
            .cloned()
            .collect::<Vec<_>>();
        if let Some(amount) = rules::owed(&said) {
            facts.insert(0, ("Amount".into(), amount));
        }
    }
    let due = || {
        let written = [&text("moment", 24), &headline]
            .into_iter()
            .find_map(|said| {
                Date::parse(said).or_else(|| dates::found(said, holds.day).first().map(|f| f.date))
            })?;
        holds.by(&written.iso())
    };
    let need =
        (["job", "money", "person", "news"].contains(&why) && form != Some("offer")).then(|| {
            let of = |key: &str| clean(said["need"][key].as_str().unwrap_or_default(), 40);
            let mut say = of("say");
            let by = holds
                .by(&of("by"))
                .or_else(|| (owed && why == "money").then(due).flatten());
            // Never the subject, which says nothing of what is asked.
            if say.is_empty() || !holds.holds(&say) {
                say = match by.as_deref().and_then(Date::parse) {
                    _ if headline != subject => headline.clone(),
                    Some(day) => format!("Due {}", day.short()),
                    None => match why {
                        "money" => "To pay",
                        "job" => "To do",
                        "person" => "Reply",
                        _ => "News",
                    }
                    .into(),
                };
            }
            Need {
                why: why.into(),
                say: rules::rupees(&say),
                by,
            }
        });
    // One word or a few, and no sentence of the mail's choosing.
    let state = Some(text("state", 24).to_lowercase())
        .filter(|s| s.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-'))
        .unwrap_or_default();
    let held = |key: &str, most| {
        Some(text(key, most))
            .filter(|v| holds.quotes(v))
            .unwrap_or_default()
    };
    let number = held("number", 40);
    let who = text("who", 60);
    let applying = section.is_some_and(|s| s == "jobs/applications" || s == "jobs/to-do");
    let application = applying.then(|| {
        let company = held("company", 60);
        Application {
            kind: "application".into(),
            company: if company.is_empty() {
                who.clone()
            } else {
                company
            },
            title: held("title", 100),
            number: number.clone(),
            sentence: held("proof", 300),
        }
    });
    let day = (section == Some("travel/coming"))
        .then(|| {
            let dated = facts.iter().flat_map(|(_, v)| dates::found(v, holds.day));
            dated.map(|f| f.date.iso()).max()
        })
        .flatten();
    let shopping = section.is_some_and(|s| s.starts_with("shopping/") && s != "shopping/offers");
    let domain = mail
        .address
        .rsplit_once('@')
        .map_or("", |(_, d)| d)
        .to_lowercase();
    let thing = (shopping && !number.is_empty()).then(|| ThingKey {
        kind: "order".into(),
        key: format!("{domain}:{}", number.to_lowercase()),
        title: format!("Order {number}"),
        steps: steps("order", &state),
    });
    let questions = said["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|q| clean(q.as_str().unwrap_or_default(), 80))
        .filter(|q| q.ends_with('?') && holds.holds(q))
        .take(3)
        .collect();
    let direction = (section == Some("banking/payments"))
        .then(|| way(&holds.text))
        .flatten();
    Reading {
        moment: holds.moment(&text("moment", 24)),
        questions,
        direction: direction.unwrap_or_default().into(),
        section: section.map(Into::into),
        headline: rules::rupees(&headline),
        detail: rules::rupees(&detail),
        summary: kept(text("summary", 320)),
        facts,
        who: Some(views::capitals(&kept(who), &mail.address))
            .filter(|w| !w.is_empty() && !w.contains('@'))
            .unwrap_or_else(|| views::company_of(&mail.address).unwrap_or_default()),
        need,
        state,
        thing,
        application,
        day,
        source: Source::Ai,
        doubt: false,
        partial: false,
        unfinished: false,
        version: VERSION,
        mail: Some(mail.due.newest.clone()),
    }
}

/// Places what was read of one mail.
fn keep(
    run: &Run,
    address: &str,
    mail: &Asked,
    said: &Value,
    folders: &[Folder],
) -> Result<(), AppError> {
    let mut reading = checked(said, mail, folders);
    // What a rule is sure of is kept over AI's words.
    let rule = run
        .db(|db| store::one(db, &mail.due.theirs))?
        .and_then(|letter| local(run, &letter))
        .filter(|r| r.partial && r.source == Source::Rule);
    if let Some(rule) = rule {
        let mut facts = rule.facts;
        for fact in std::mem::take(&mut reading.facts) {
            if !facts.iter().any(|(l, _)| l.eq_ignore_ascii_case(&fact.0)) {
                facts.push(fact);
            }
        }
        reading.facts = facts;
        reading.section = rule.section;
        reading.source = Source::Rule;
        // A parcel that arrives today stays news.
        if rule.need.is_some() {
            reading.need = rule.need;
        }
        if !rule.state.is_empty() {
            reading.state = rule.state;
        }
        if !rule.direction.is_empty() {
            reading.direction = rule.direction;
        }
        reading.thing = match rule.thing {
            Some(thing) if thing.kind == "bill" => {
                let bill = Bill::of(&thing, &reading);
                run.db(|db| bill_key(db, address, &bill))?
                    .map(|key| ThingKey { key, ..thing })
            }
            thing => thing.or(reading.thing),
        };
    }
    // A bill that AI alone read is one with what a rule or another sender says of it.
    if reading.thing.is_none() && reading.section.as_deref() == Some("banking/to-pay") {
        reading.thing = bill_read(run, address, mail, &reading)?;
    }
    // The user has answered since.
    if mail.due.newest != mail.due.theirs
        && reading.need.as_ref().is_some_and(|n| n.why == "person")
    {
        reading.need = None;
    }
    if let Some(a) = reading
        .application
        .as_ref()
        .filter(|a| !a.company.is_empty())
        && let Some(key) = run.db(|db| application_key(db, address, a))?
    {
        let title = [&a.title, &a.number, &a.company]
            .into_iter()
            .find(|t| !t.is_empty())
            .cloned()
            .unwrap_or_default();
        reading.thing = Some(ThingKey {
            kind: "application".into(),
            key,
            title,
            steps: steps("application", &reading.state),
        });
    }
    place::place(run, &mail.due.thread, reading)?;
    Ok(())
}

/// Leaves a mail unsure, with Gmail's snippet for a summary.
fn give_up(run: &Run, mail: &Asked) -> Result<(), AppError> {
    let address = run.known_address().unwrap_or_default().to_lowercase();
    let kept = run.db(|db| {
        let Some(mut old) = record::one(db, &address, &mail.due.thread)?
            .filter(|r| !r.headline.is_empty() || !r.summary.is_empty() || r.section.is_some())
        else {
            return Ok(false);
        };
        old.mail.clone_from(&mail.due.newest);
        old.at = mail.due.at.div_euclid(1000);
        old.version = VERSION;
        record::put(db, &address, &old)?;
        Ok(true)
    })?;
    let unreadable = || {
        let key = format!("unreadable:{}", mail.due.thread);
        run.db(|db| record::set_flag(db, &address, &key, Some("yes")))
    };
    if kept {
        return unreadable();
    }
    let snippet = run.db(|db| store::one(db, &mail.due.theirs))?;
    place::place(
        run,
        &mail.due.thread,
        Reading {
            summary: snippet
                .map(|l| {
                    let words = clean(&l.head.snippet, 320);
                    match codes::look(&l.head.subject, &l.said()) {
                        Some(_) => codes::unnumbered(&words),
                        None => words,
                    }
                })
                .unwrap_or_default(),
            version: VERSION,
            mail: Some(mail.due.newest.clone()),
            ..Reading::default()
        },
    )?;
    unreadable()
}

/// Takes the codes and parcel passwords that have run out from the records, and moves what the
/// day has moved on, whether or not anything is being read.
fn tend(run: &Run, address: &str) -> Result<(), AppError> {
    let now = run.now();
    let today: String = run.local(now).chars().take(10).collect();
    let changed = run.db(|db| {
        let moved = place::settle(db, address, &today)?;
        let folders = folders::all(db, address)?;
        let dropped = record::drop_codes(db, Some(address), |section, state, at| {
            let code = section.is_some_and(|s| folders::holds_codes(&folders, s));
            let parcel = section == Some("shopping/arriving") && state != "delivered";
            code && now - at <= views::CODE_GOOD || parcel && now - at <= views::PARCEL_GOOD
        })?;
        Ok(moved || dropped)
    })?;
    // What a phone holds a copy of would go on showing it as it was.
    if changed {
        run.changed();
    }
    Ok(())
}

/// Adds to the figures of what sorting used.
fn used(run: &Run, answer: &AiAnswer) -> Result<(), AppError> {
    let count: u32 = run
        .meta("ai_requests")?
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    run.set_meta("ai_requests", Some(&(count + 1).to_string()))?;
    if let Some(usd) = answer.usage.as_ref().and_then(|u| u.usd) {
        let before: f64 = run
            .meta("ai_usd")?
            .and_then(|n| n.parse().ok())
            .unwrap_or(0.0);
        run.set_meta("ai_usd", Some(&(before + usd).to_string()))?;
    }
    Ok(())
}

/// Says in Activity how much was read, at most once an hour.
fn noted(run: &Run) -> Result<(), AppError> {
    let count: u32 = run
        .meta("read_count")?
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let last: Option<i64> = run.meta("read_noted")?.and_then(|n| n.parse().ok());
    if count == 0 || last.is_some_and(|last| run.now() - last < HOUR) {
        return Ok(());
    }
    run.set_meta("read_count", None)?;
    run.set_meta("read_noted", Some(&run.now().to_string()))?;
    let mails = if count == 1 { "mail" } else { "mails" };
    run.note("read", &format!("Read {count} {mails}"), "", None, false);
    run.changed();
    Ok(())
}

#[derive(Default)]
struct Reader {
    /// How many mails go into the next request; halved when one fails.
    limit: usize,
    /// Requests that failed in a row.
    failures: u32,
    resume: Option<Instant>,
    /// Mails wait for `resume`.
    waits: bool,
    /// Failures of one mail alone, by conversation and mail.
    strikes: HashMap<(String, String), u32>,
    /// A mail whose request the service did not answer: it counts once another is answered,
    /// for then the fault was not the service's.
    suspects: HashSet<(String, String)>,
    /// Mails that are left to AI.
    for_ai: HashSet<(String, String)>,
    /// The minute codes were last looked through.
    purged: Option<i64>,
    /// What there was to see when there was nothing to do.
    seen: Option<(u64, bool, bool, bool, i64)>,
}

fn key(due: &Due) -> (String, String) {
    (due.thread.clone(), due.newest.clone())
}

impl Reader {
    fn pause(&mut self, run: &Run) {
        self.failures = self.failures.saturating_add(1);
        let first = run.setup.pace.retry;
        let wait = backoff(first, self.failures - 1, first.saturating_mul(900));
        self.resume = Some(Instant::now() + wait);
    }

    /// How long to sleep when there is nothing to do: until a pause that holds mails back ends.
    fn idle(&self, run: &Run) -> Duration {
        match self.resume {
            Some(at) if self.waits => at
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1))
                .min(run.nap()),
            _ => run.nap(),
        }
    }

    /// One pass. `true` when there may be more to do at once.
    #[allow(clippy::too_many_lines)] // One pass, told in order.
    fn step(&mut self, run: &Arc<Run>) -> Result<bool, AppError> {
        self.waits = false;
        let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
            return Ok(false);
        };
        let minute = run.now().div_euclid(60);
        if self.purged != Some(minute) {
            tend(run, &address)?;
            self.purged = Some(minute);
        }
        let on = switched_on(run, "reading");
        let started = run.db(|db| Ok(record::flag(db, &address, STARTED)?.is_some()))?;
        let ready = on && started && run.ctx.ai().ready().is_ok();
        // Taken before the look, so that what is written during it brings another one.
        let changes = run.changes()?;
        let loaded = run.meta("loaded")?.as_deref() == Some("1");
        let waiting = self.resume.is_some_and(|at| Instant::now() < at);
        let now = run.now();
        let overdue = run.memory(|m| m.headers.overdue(now))?;
        // Looked at each hour too: what was in doubt grows old.
        let hour = now.div_euclid(HOUR);
        if self.seen == Some((changes, ready, loaded, overdue, hour)) {
            return Ok(false);
        }
        let mut left = on_the_mac(run, &address, &mut self.for_ai)?;
        if left.is_empty() {
            noted(run)?;
        }
        if left.is_empty() || !ready {
            self.seen = Some((changes, ready, loaded, overdue, hour));
            return Ok(false);
        }
        // Not before it is known whether each was sent to many, unless Gmail has long been silent.
        if !overdue {
            let unmarked: HashSet<String> = run.db(store::unmarked)?.into_iter().collect();
            left.retain(|d| !unmarked.contains(&d.theirs));
        }
        if waiting {
            self.seen = None;
            self.waits = true;
            return Ok(false);
        }
        // What failed alone goes last.
        left.sort_by_key(|d| {
            let strikes = self.strikes.get(&key(d)).copied().unwrap_or(0);
            (
                strikes,
                self.suspects.contains(&key(d)),
                std::cmp::Reverse(d.at),
            )
        });
        let most = if self.limit == 0 { MAILS } else { self.limit };
        let (asked, full) = batch(run, &address, &left, most)?;
        // During the first load only full requests go: the rest may still fill them.
        if asked.is_empty() || (!loaded && !full && most == MAILS) {
            self.seen = Some((changes, ready, loaded, overdue, hour));
            return Ok(false);
        }
        self.seen = None;
        let folders = run.db(|db| {
            folders::start(db, &address)?;
            folders::all(db, &address)
        })?;
        let began = Instant::now();
        let Some(answer) = ask(run, request(run, &asked, &folders))? else {
            return Ok(false);
        };
        if answer.is_ok() {
            let mails = u32::try_from(asked.len()).unwrap_or(0);
            let took = began.elapsed().as_secs_f64();
            run.memory(|m| {
                let (requests, read, seconds) = m.pace;
                m.pace = (requests + 1, read + mails, seconds + took);
            })?;
        }
        let entries = answer.as_ref().ok().and_then(|a| entries(a, asked.len()));
        let record = answer.as_ref().ok().and_then(|a| a.record);
        if let Ok(answer) = &answer {
            used(run, answer)?;
            run.db(|db| {
                asked
                    .iter()
                    .try_for_each(|mail| count_sent(db, &address, &mail.due))
            })?;
        }
        if let Some(entries) = entries {
            for (mail, said) in asked.iter().zip(&entries) {
                keep(run, &address, mail, said, &folders)?;
                self.strikes.remove(&key(&mail.due));
                self.suspects.remove(&key(&mail.due));
            }
            run.memory(|m| m.failing = None)?;
            for suspect in self.suspects.drain() {
                *self.strikes.entry(suspect).or_default() += 1;
            }
            self.failures = 0;
            self.resume = None;
            self.limit = (most * 2).min(MAILS);
            if let Some(record) = record {
                run.ctx.ai().fate(record, AiFate::Used);
            }
            let count: u32 = run
                .meta("read_count")?
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            let count = count + u32::try_from(asked.len()).unwrap_or(0);
            run.set_meta("read_count", Some(&count.to_string()))?;
            run.changed();
            crate::about::news(run);
            return Ok(true);
        }
        if let Some(record) = record {
            run.ctx.ai().fate(record, AiFate::Dropped);
        }
        let reason = match &answer {
            Ok(_) => "The answer could not be used.".to_string(),
            Err(e) => e.message.clone(),
        };
        run.note("read", "Mails could not be read", &reason, None, true);
        run.memory(|m| m.failing = Some(reason.clone()))?;
        run.changed();
        self.pause(run);
        if let [mail] = asked.as_slice() {
            let strikes = self.strikes.entry(key(&mail.due)).or_default();
            if answer.is_ok() {
                *strikes += 1;
            } else {
                self.suspects.insert(key(&mail.due));
            }
        } else {
            self.limit = asked.len() / 2;
        }
        // Those that failed three times stay unsure.
        for mail in &asked {
            if self
                .strikes
                .get(&key(&mail.due))
                .is_some_and(|&s| s >= STRIKES)
            {
                give_up(run, mail)?;
                self.strikes.remove(&key(&mail.due));
                self.limit = MAILS;
                run.changed();
            }
        }
        Ok(true)
    }
}

/// Asks and waits. `None` when it was given up: Mail stopped or reading was turned off.
fn ask(run: &Arc<Run>, request: AiRequest) -> Result<Option<Result<AiAnswer, AppError>>, AppError> {
    let (sender, answers) = channel();
    let asked = run.ctx.ai().ask(request, move |answer| {
        // Nobody listens when it was given up.
        let _ = sender.send(answer);
    });
    let stop = match asked {
        Ok(stop) => stop,
        Err(e) => return Ok(Some(Err(e))),
    };
    run.memory(|m| m.reading = Some(stop.clone()))?;
    loop {
        match answers.recv_timeout(Duration::from_millis(50)) {
            Ok(answer) => return Ok(Some(answer)),
            Err(RecvTimeoutError::Timeout) => {
                if run.stopped() || !switched_on(run, "reading") {
                    stop.stop();
                    return Ok(None);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Ok(Some(Err(AppError::new(
                    ErrorCode::Ai,
                    "AI did not answer.",
                ))));
            }
        }
    }
}

pub(crate) fn worker() -> impl FnMut(&Arc<Run>) -> Duration + Send {
    let mut reader = Reader::default();
    move |run| match reader.step(run) {
        Ok(true) => Duration::from_millis(1),
        Ok(false) => reader.idle(run),
        // Mail is stopping, or what it holds cannot be read just now.
        Err(_) => {
            reader.pause(run);
            run.tick()
        }
    }
}

/// Forgets that a sender's mail was read without AI, so that it is read now.
pub(crate) fn unread_of(db: &Connection, address: &str, sender: &str) -> rusqlite::Result<()> {
    for mut r in record::all(db, address)? {
        let skipped = r.version == 0 && r.headline.is_empty() && r.how != "user";
        if r.sender == sender && skipped && !r.mail.is_empty() {
            r.mail = String::new();
            record::put(db, address, &r)?;
        }
    }
    Ok(())
}

/// The newest of a record's mails that could be given to AI, if any may be.
pub(crate) fn may_give(
    db: &Connection,
    address: &str,
    r: Option<&Record>,
    letters: &[Letter],
) -> rusqlite::Result<bool> {
    let folders = folders::all(db, address)?;
    if r.and_then(|r| r.section.as_deref())
        .is_some_and(|s| folders::holds_codes(&folders, s))
    {
        return Ok(false);
    }
    for letter in letters.iter().filter(|l| !l.mine(address)) {
        if record::quiet(db, address, &letter.head.from.address)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{Need, heard};

    fn need(why: &str) -> Need {
        Need {
            why: why.into(),
            say: "Take the test".into(),
            by: None,
        }
    }

    #[test]
    fn a_state_is_told_as_one_of_a_fixed_few() {
        let (applications, todo) = ("jobs/applications", "jobs/to-do");
        for (state, why, section, kind) in [
            ("applied", "", applications, "received"),
            ("Viewed", "", applications, "received"),
            ("under review", "", applications, "received"),
            ("test", "job", todo, "asks"),
            ("test", "", todo, "asks"),
            ("applied", "job", applications, "asks"),
            ("", "person", todo, "asks"),
            ("interview", "", applications, "interview"),
            ("interview", "job", applications, "interview"),
            ("interview", "job", todo, "asks"),
            ("offer", "job", todo, "offer"),
            ("rejected", "news", applications, "rejected"),
            ("closed", "", applications, "rejected"),
            ("", "news", applications, "other"),
            ("marvellous", "", applications, "other"),
            ("", "", todo, "other"),
        ] {
            let asked = (!why.is_empty()).then(|| need(why));
            assert_eq!(
                heard(state, asked.as_ref(), section),
                kind,
                "{state} {why} {section}"
            );
        }
    }
}
