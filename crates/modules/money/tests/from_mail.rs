//! Statements from Mail, against a giver that answers as the contract in `docs/modules/mail.md`
//! says.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{World, harbour};
use serde_json::{Value, json};
use talaria_core::{AppError, Change, Manifest, Module, ModuleContext, OfferWork, Offered};

const BANK: &str = "statements@northway.example";
/// 26 December 2026, and the days before it, in seconds.
const NOW: i64 = 1_798_280_400;
const DAY: i64 = 86_400;

#[derive(Clone)]
struct Mail {
    id: &'static str,
    from: &'static str,
    at: i64,
    /// Name and content of each file.
    files: Vec<(String, String)>,
}

#[derive(Default)]
struct Given {
    senders: Vec<Value>,
    mails: Vec<Mail>,
    /// What was asked, in order.
    asked: Vec<Value>,
    /// Every ask fails with this.
    broken: Option<String>,
    /// Why nothing could be given now.
    unready: Option<String>,
    /// Files that are no longer in the mailbox, by mail.
    gone: BTreeSet<&'static str>,
    /// Mails whose file cannot be handed over.
    stubborn: BTreeSet<&'static str>,
    /// Only asks of this sort fail.
    broken_ask: Option<&'static str>,
    /// Asks for mails find nothing of what was asked about.
    missing: bool,
    /// Mails that can never be offered: named as passed over.
    never: BTreeSet<&'static str>,
    /// Not every sender could be looked for.
    partial: bool,
    /// A search ran out of time.
    late: bool,
}

#[derive(Clone, Default)]
struct Giver {
    given: Arc<Mutex<Given>>,
    /// Asks for a file wait while this is set.
    hold: Arc<AtomicBool>,
    /// The same of asks for mails.
    hold_mails: Arc<AtomicBool>,
    /// And of asks for senders.
    hold_senders: Arc<AtomicBool>,
    /// The next ask for senders takes its answer at once, and waits to give it while
    /// `parked` is set.
    park_next: Arc<AtomicBool>,
    parked: Arc<AtomicBool>,
    ctx: Arc<Mutex<Option<ModuleContext>>>,
}

impl Giver {
    fn mail(&self, id: &'static str, days_ago: i64, files: &[(&str, &str)]) {
        self.mail_from(BANK, id, days_ago, files);
    }

    fn mail_from(
        &self,
        from: &'static str,
        id: &'static str,
        days_ago: i64,
        files: &[(&str, &str)],
    ) {
        self.given.lock().unwrap().mails.push(Mail {
            id,
            from,
            at: NOW - days_ago * DAY,
            files: files
                .iter()
                .map(|f| (f.0.to_string(), f.1.to_string()))
                .collect(),
        });
    }

    /// The asks of a sort, in order.
    fn asked(&self, what: &str) -> Vec<Value> {
        let given = self.given.lock().unwrap();
        given
            .asked
            .iter()
            .filter(|a| a["ask"] == what)
            .cloned()
            .collect()
    }

    fn answer(given: &Given, input: &Value) -> Result<Value, AppError> {
        if let Some(why) = &given.broken {
            return Err(AppError::io(why.clone(), "no network"));
        }
        if given.broken_ask.is_some() && given.broken_ask == input["ask"].as_str() {
            return Err(AppError::io("That took too long.", "x"));
        }
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let wanted: Vec<String> = input["senders"]
            .as_array()
            .map(|a| a.iter().map(text).collect())
            .unwrap_or_default();
        Ok(match input["ask"].as_str() {
            Some("senders") => json!({ "senders": given.senders, "partial": given.partial,
                "late": given.late }),
            Some("mails") if given.missing => {
                return Err(AppError::not_found("That sender is not in Mail."));
            }
            Some("mails") => {
                let since = input["since"].as_i64().unwrap_or_default();
                let skip: Vec<String> =
                    input["skip"].as_array().unwrap().iter().map(text).collect();
                let mut mails: Vec<&Mail> = given
                    .mails
                    .iter()
                    .filter(|m| wanted.iter().any(|w| w == m.from) && m.at >= since)
                    .filter(|m| !skip.iter().any(|s| s == m.id))
                    .collect();
                mails.sort_by_key(|m| m.at);
                // Those that can never be offered are only named, with more to come.
                let passed: Vec<&str> = mails
                    .iter()
                    .map(|m| m.id)
                    .filter(|id| given.never.contains(id))
                    .collect();
                if !passed.is_empty() {
                    return Ok(json!({"mails": [], "more": true, "passed_over": passed}));
                }
                let more = mails.len() > 25;
                let mails: Vec<Value> = mails
                    .iter()
                    .take(25)
                    .map(|m| {
                        let files: Vec<Value> = m
                            .files
                            .iter()
                            .enumerate()
                            .map(|(i, f)| json!({"part": i.to_string(), "name": f.0, "size": f.1.len()}))
                            .collect();
                        json!({"id": m.id, "sender": m.from, "subject": "Your statement", "at": m.at,
                            "files": files})
                    })
                    .collect();
                json!({"mails": mails, "more": more})
            }
            Some("file") => {
                let id = text(&input["id"]);
                if given.stubborn.contains(id.as_str()) {
                    return Err(AppError::io("That file could not be read.", "x"));
                }
                let part: usize = text(&input["part"]).parse().unwrap_or(0);
                let file = given
                    .mails
                    .iter()
                    .find(|m| m.id == id)
                    .filter(|m| !given.gone.contains(m.id))
                    .and_then(|m| m.files.get(part));
                match file {
                    Some(f) => json!({"name": f.0, "data": STANDARD.encode(&f.1)}),
                    None => json!({"gone": true}),
                }
            }
            _ => return Err(AppError::validation("Not understood.")),
        })
    }
}

impl Module for Giver {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "mail",
            name: "Mail",
            description: "A giver for tests",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: "abc",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &["statements"],
            takes: &[],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        *self.ctx.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn act(&mut self, _name: &str, _input: Value) -> Result<Change, AppError> {
        Err(AppError::not_found("Nothing."))
    }

    fn offer_ready(&self, _offer: &str) -> Result<(), AppError> {
        match &self.given.lock().unwrap().unready {
            Some(why) => Err(AppError::validation(why.clone())),
            None => Ok(()),
        }
    }

    fn offer(&self, _offer: &str, _to: &str, input: Value) -> Result<OfferWork, AppError> {
        self.offer_ready("statements")?;
        self.given.lock().unwrap().asked.push(input.clone());
        let giver = self.clone();
        let parked = (input["ask"] == "senders" && self.park_next.swap(false, Ordering::SeqCst))
            .then(|| Giver::answer(&self.given.lock().unwrap(), &input));
        Ok(Box::new(move || {
            let end = Instant::now() + Duration::from_secs(10);
            let held = || match input["ask"].as_str() {
                Some("file") => giver.hold.load(Ordering::SeqCst),
                Some("mails") => giver.hold_mails.load(Ordering::SeqCst),
                Some("senders") => giver.hold_senders.load(Ordering::SeqCst),
                _ => false,
            };
            let answer = if let Some(answer) = parked {
                while giver.parked.load(Ordering::SeqCst) && Instant::now() < end {
                    thread::sleep(Duration::from_millis(5));
                }
                answer?
            } else {
                while held() && Instant::now() < end {
                    thread::sleep(Duration::from_millis(5));
                }
                Giver::answer(&giver.given.lock().unwrap(), &input)?
            };
            Ok(Offered::new(answer, || Ok(())))
        }))
    }
}

fn sender(address: &str, name: &str, mails: u32) -> Value {
    json!({"address": address, "name": name, "mails": mails, "without_file": 0,
        "from": "2026-09-02", "to": "2026-12-02", "subject": "Statement for account 123456789012"})
}

fn world() -> (World, Giver) {
    let giver = Giver::default();
    giver.given.lock().unwrap().senders = vec![sender(BANK, "Northway Bank", 3)];
    let theirs = giver.clone();
    let w = World::beside(
        "[mail]\nenabled = true\n",
        Box::new(move || vec![Box::new(theirs.clone()) as Box<dyn Module>]),
    );
    w.first("old.pdf", &harbour("2026-08-01", "2026-08-31", &[]));
    (w, giver)
}

fn allow(w: &World, on: bool) {
    w.call(
        "module_setting_set",
        json!({"id": "money", "key": "mail_statements", "value": on}),
    )
    .unwrap();
}

fn mail(w: &World) -> Value {
    w.query("mail", Value::Null)
}

/// Neither a check nor a search is under way.
fn idle(w: &World) -> bool {
    let m = mail(w);
    m["checking"] == false && m["search"].is_null()
}

/// Turned on, with the senders found.
fn found(w: &World) {
    allow(w, true);
    w.until("the senders", || !mail(w)["searched"].is_null() && idle(w));
}

fn turn(w: &World, on: bool, back: &str) -> Value {
    w.act(
        "mail_sender",
        json!({"address": BANK, "on": on, "back": back}),
    )
}

/// Until nothing more is to fetch or to read.
fn quiet(w: &World) {
    w.until("the fetching", || {
        let m = mail(w);
        idle(w) && m["senders"][0]["left"] == 0
    });
    w.settle();
}

fn statement(month: &str, reference: &str) -> String {
    harbour(
        &format!("{month}-01"),
        &format!("{month}-28"),
        &[(
            &format!("{month}-03"),
            "POS 412345/ZORBA TRADERS",
            -5,
            reference,
        )],
    )
}

fn entries(w: &World, title: &str) -> Vec<String> {
    w.activity()
        .iter()
        .filter(|e| e["title"] == title)
        .map(|e| e["detail"].as_str().unwrap().to_string())
        .collect()
}

fn from_mail(w: &World) -> usize {
    let statements = w.holdings()["statements"].clone();
    let all = statements.as_array().unwrap();
    all.iter()
        .filter(|s| s["file"].as_str().unwrap().starts_with("northway"))
        .count()
}

#[test]
fn off_at_first_and_nothing_is_asked() {
    let (w, giver) = world();
    let m = mail(&w);
    assert_eq!(m["allowed"], false);
    assert_eq!(m["senders"], json!([]));
    assert_eq!(w.overview()["fromMail"], false);
    let refused = w.try_act("mail_find", Value::Null).unwrap_err();
    assert_eq!(refused.message, "Turn on Get statements from Mail first.");
    thread::sleep(Duration::from_millis(800));
    assert!(giver.given.lock().unwrap().asked.is_empty());
}

#[test]
fn turned_on_it_finds_senders_and_fetches_nothing() {
    let (w, giver) = world();
    giver.mail("m1", 10, &[("northway-1.pdf", &statement("2026-11", "1"))]);
    {
        let mut shared = giver.given.lock().unwrap();
        shared.senders.push(sender(
            "9876543210123@cards.example",
            "Card\u{202e} 4000111122223333",
            9,
        ));
        shared.senders.push(sender("no address", "Broken", 1));
    }
    found(&w);
    let m = mail(&w);
    let senders = m["senders"].as_array().unwrap();
    assert_eq!(senders.len(), 2);
    assert_eq!(
        senders[0]["address"], "9876543210123@cards.example",
        "whole, as it is approved"
    );
    assert_eq!(senders[0]["name"], "Card XXXX3333");
    assert_eq!(senders[1]["state"], "new");
    assert_eq!(senders[1]["subject"], "Statement for account XXXX9012");
    assert_eq!(senders[1]["mails"], 3);
    assert_eq!(w.overview()["newSenders"], 2);
    assert_eq!(w.overview()["fromMail"], true);
    assert!(giver.asked("mails").is_empty() && giver.asked("file").is_empty());
}

#[test]
fn a_sender_turned_on_has_its_statements_fetched_oldest_first_and_counted() {
    let (w, giver) = world();
    let (a, b) = (statement("2026-10", "1"), statement("2026-11", "2"));
    giver.mail("newer", 20, &[("northway-nov.pdf", &b)]);
    giver.mail("older", 50, &[("northway-oct.pdf", &a)]);
    found(&w);
    turn(&w, true, "three");
    quiet(&w);
    assert_eq!(from_mail(&w), 2);
    assert_eq!(w.rows().len(), 2);
    let files: Vec<String> = giver
        .asked("file")
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(files, ["older", "newer"]);
    let asked = giver.asked("mails");
    assert_eq!(asked[0]["senders"], json!([BANK]));
    let since = asked[0]["since"].as_i64().unwrap();
    assert!((NOW - 93 * DAY..NOW - 89 * DAY).contains(&since), "{since}");
    assert_eq!(
        entries(&w, "Statements from Mail"),
        ["Northway Bank, 2 statements"]
    );
    assert_eq!(entries(&w, "Statement counted").len(), 2);
    let sender = mail(&w)["senders"][0].clone();
    assert_eq!(
        (&sender["state"], &sender["back"]),
        (&json!("on"), &json!("three"))
    );
    assert_eq!(
        (&sender["fetched"], &sender["left"]),
        (&json!(2), &json!(0))
    );
    // Step times are kept in a file, which a run from the Finder would else lose.
    let steps = std::fs::read_to_string(w.data().join("mail-steps.log")).unwrap();
    assert!(steps.contains("checked 1 senders in"), "{steps}");
    assert!(steps.contains(" ms"), "{steps}");
    for private in [BANK, "Northway", "northway", ".pdf", "older"] {
        assert!(!steps.contains(private), "{private}: {steps}");
    }
}

#[test]
fn a_file_already_here_passes_in_silence_and_a_mail_is_looked_at_once() {
    let (w, giver) = world();
    let same = statement("2026-10", "1");
    w.add("mine.pdf", &same);
    giver.mail("a", 50, &[("northway-oct.pdf", &same)]);
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    assert_eq!(from_mail(&w), 0);
    assert_eq!(w.overview()["reading"]["failed"], json!([]));
    assert_eq!(entries(&w, "Statements from Mail"), Vec::<String>::new());
    w.act("mail_check", Value::Null);
    w.until("the look", || giver.asked("mails").len() >= 2);
    quiet(&w);
    assert_eq!(giver.asked("mails")[1]["skip"], json!(["a"]));
    assert_eq!(giver.asked("file").len(), 1);
}

#[test]
fn a_look_comes_every_six_hours_and_brings_what_is_new() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "new");
    quiet(&w);
    assert!(giver.asked("mails")[0]["since"].as_i64().unwrap() >= NOW);
    giver.mail(
        "late",
        -1,
        &[("northway-dec.pdf", &statement("2026-12", "9"))],
    );
    thread::sleep(Duration::from_millis(700));
    assert_eq!(from_mail(&w), 0, "not before its time");
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    w.until("the next look", || from_mail(&w) == 1);
}

#[test]
fn a_statement_mail_tells_of_is_fetched_before_the_six_hours_are_over() {
    let (w, giver) = world();
    found(&w);
    let tell = || {
        let ctx = giver.ctx.lock().unwrap();
        ctx.as_ref().unwrap().offers().news("statements");
    };
    // Nobody is approved, so nobody's mails are asked for.
    tell();
    thread::sleep(Duration::from_millis(500));
    assert!(giver.asked("mails").is_empty());
    turn(&w, true, "new");
    quiet(&w);
    let files = [("northway-dec.pdf", &*statement("2026-12", "9"))];
    giver.mail("late", -1, &files);
    tell();
    w.until("the statement", || from_mail(&w) == 1);
    // Told again, it is not taken twice.
    let looks = giver.asked("mails").len();
    tell();
    w.until("another look", || giver.asked("mails").len() > looks);
    quiet(&w);
    assert_eq!((from_mail(&w), giver.asked("file").len()), (1, 1));
}

/// The senders as (address, state, mails, arrived), in the order shown.
fn listed(w: &World) -> Vec<(String, String, u64, bool)> {
    mail(w)["senders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let text = |key: &str| s[key].as_str().unwrap().to_string();
            (
                text("address"),
                text("state"),
                s["mails"].as_u64().unwrap(),
                s["arrived"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn row(address: &str, state: &str, mails: u64, arrived: bool) -> (String, String, u64, bool) {
    (address.into(), state.into(), mails, arrived)
}

const SECOND: &str = "cards@northway.example";
const ADDED: &str = "alerts@quayside.example";

#[test]
fn news_adds_a_sender_not_known_and_changes_nothing_else() {
    let (w, giver) = world();
    giver
        .given
        .lock()
        .unwrap()
        .senders
        .push(sender(SECOND, "Northway Cards", 2));
    found(&w);
    turn(&w, true, "new");
    quiet(&w);
    // What came since: one not known, the bank with one mail, and one with only a link.
    let mut link = sender("notice@pay.example", "Pay", 1);
    link["without_file"] = json!(1);
    giver.given.lock().unwrap().senders = vec![
        sender(ADDED, "Quayside", 1),
        sender(BANK, "Northway Bank", 1),
        link,
    ];
    giver
        .ctx
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .offers()
        .news("statements");
    w.until("the new sender", || listed(&w).len() == 3);
    quiet_senders(&w);
    assert_eq!(
        listed(&w),
        [
            row(ADDED, "new", 1, true),
            row(BANK, "on", 3, false),
            row(SECOND, "new", 2, false),
        ]
    );
    let asked = giver.asked("senders");
    assert!(asked[0]["since"].is_null(), "the first is of everything");
    assert_eq!(asked[1]["since"], json!(NOW - DAY));
    // Nothing of its is asked for before the user says so.
    let of_it = |a: &Value| a["senders"] == json!([ADDED]);
    assert!(!giver.asked("mails").iter().any(of_it));
    assert!(!giver.asked("file").iter().any(of_it));
}

/// Until nothing is under way, wherever the sender that is on stands in the list.
fn quiet_senders(w: &World) {
    w.until("the look", || idle(w));
    w.settle();
}

#[test]
fn the_six_hour_look_finds_new_senders_with_none_turned_on() {
    let (w, giver) = world();
    found(&w);
    giver
        .given
        .lock()
        .unwrap()
        .senders
        .push(sender(ADDED, "Quayside", 1));
    thread::sleep(Duration::from_millis(700));
    assert_eq!(listed(&w).len(), 1, "not before its time");
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    w.until("the new sender", || listed(&w).len() == 2);
    assert_eq!(listed(&w)[0], row(ADDED, "new", 1, true));
    assert_eq!(w.overview()["newSenders"], 2);
    // Once decided it is new no longer.
    w.act(
        "mail_sender",
        json!({"address": ADDED, "on": true, "back": "new"}),
    );
    let of_it = listed(&w).into_iter().find(|s| s.0 == ADDED).unwrap();
    assert_eq!((of_it.1.as_str(), of_it.3), ("on", false));
}

/// The moment the nth search for senders asked from, once it has been made.
fn asked_since(w: &World, giver: &Giver, nth: usize) -> Value {
    w.until("the search", || giver.asked("senders").len() >= nth);
    thread::sleep(Duration::from_millis(500));
    w.until("the look", || idle(w));
    giver.asked("senders")[nth - 1]["since"].clone()
}

#[test]
fn a_search_that_could_not_look_at_everything_is_made_again_from_the_same_moment() {
    let (w, giver) = world();
    found(&w);
    {
        let mut shared = giver.given.lock().unwrap();
        shared.partial = true;
        shared.senders.push(sender(ADDED, "Quayside", 1));
    }
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    assert_eq!(asked_since(&w, &giver, 2), json!(NOW - DAY));
    assert_eq!(listed(&w).len(), 2, "what was found is kept");
    w.later.store(13 * 3600, Ordering::SeqCst);
    assert_eq!(asked_since(&w, &giver, 3), json!(NOW - DAY));
}

/// Also what data from before new senders were looked for comes to: no moment is kept, so the
/// look for them starts a month before the last look.
#[test]
fn after_a_first_search_that_was_partial_new_senders_are_looked_for_from_a_month_back() {
    let (w, giver) = world();
    giver.given.lock().unwrap().partial = true;
    found(&w);
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    assert_eq!(asked_since(&w, &giver, 2), json!(NOW - 31 * DAY));
}

#[test]
fn a_search_for_new_senders_that_fails_is_left_for_the_next_look() {
    let (w, giver) = world();
    found(&w);
    giver.given.lock().unwrap().broken_ask = Some("senders");
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    giver.given.lock().unwrap().broken_ask = None;
    // Past the pause: it is not tried again, and the looks go on.
    w.later.store(6 * 3600 + 200, Ordering::SeqCst);
    thread::sleep(Duration::from_secs(3));
    assert_eq!(giver.asked("senders").len(), 2);
    w.later.store(13 * 3600, Ordering::SeqCst);
    assert_eq!(asked_since(&w, &giver, 3), json!(NOW - DAY));
}

#[test]
fn a_longer_time_fetches_the_older_ones_too() {
    let (w, giver) = world();
    giver.mail(
        "recent",
        30,
        &[("northway-nov.pdf", &statement("2026-11", "1"))],
    );
    giver.mail(
        "old",
        300,
        &[("northway-mar.pdf", &statement("2026-03", "2"))],
    );
    found(&w);
    turn(&w, true, "three");
    quiet(&w);
    assert_eq!(from_mail(&w), 1);
    turn(&w, true, "twelve");
    w.until("the older one", || from_mail(&w) == 2);
}

#[test]
fn only_a_few_wait_to_be_read_however_many_there_are() {
    let (w, giver) = world();
    let contents: Vec<String> = (0..60)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, content) in contents.iter().enumerate() {
        let id: &'static str = Box::leak(format!("m{n:02}").into_boxed_str());
        giver.mail(
            id,
            80 - i64::try_from(n).unwrap(),
            &[("northway.pdf", content)],
        );
    }
    found(&w);
    w.reader.hold.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("some to wait", || giver.asked("file").len() >= 3);
    thread::sleep(Duration::from_secs(1));
    assert!(
        giver.asked("file").len() <= 4,
        "{}",
        giver.asked("file").len()
    );
    assert!(mail(&w)["senders"][0]["left"].as_u64().unwrap() > 0);
    w.reader.hold.store(false, Ordering::SeqCst);
    quiet(&w);
    w.until("all of them", || from_mail(&w) == 60);
}

#[test]
fn quitting_in_the_middle_loses_and_doubles_nothing() {
    let (mut w, giver) = world();
    let contents: Vec<String> = (0..6)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, id) in ["a", "b", "c", "d", "e", "f"].into_iter().enumerate() {
        giver.mail(
            id,
            40 - i64::try_from(n).unwrap(),
            &[("northway.pdf", &contents[n])],
        );
    }
    found(&w);
    w.reader.hold.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("some to wait", || giver.asked("file").len() >= 3);
    w.restart();
    w.reader.hold.store(false, Ordering::SeqCst);
    w.until("all of them", || from_mail(&w) == 6);
    quiet(&w);
    assert_eq!(from_mail(&w), 6);
    let brought: u32 = entries(&w, "Statements from Mail")
        .iter()
        .map(|d| {
            d.split(", ")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap()
                .parse::<u32>()
                .unwrap()
        })
        .sum();
    assert_eq!(brought, 6);
}

#[test]
fn turning_a_sender_or_the_switch_off_stops_the_fetching() {
    for switch in [false, true] {
        let (w, giver) = world();
        let contents: Vec<String> = (0..4)
            .map(|n| statement("2026-10", &n.to_string()))
            .collect();
        for (n, id) in ["a", "b", "c", "d"].into_iter().enumerate() {
            giver.mail(
                id,
                40 - i64::try_from(n).unwrap(),
                &[("northway.pdf", &contents[n])],
            );
        }
        found(&w);
        giver.hold.store(true, Ordering::SeqCst);
        turn(&w, true, "all");
        w.until("the first file", || giver.asked("file").len() == 1);
        if switch {
            allow(&w, false);
        } else {
            turn(&w, false, "all");
        }
        w.until("to stop", || idle(&w));
        giver.hold.store(false, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(800));
        assert_eq!(giver.asked("file").len(), 1, "switch: {switch}");
        assert_eq!(from_mail(&w), 0);
    }
}

#[test]
fn a_failure_is_said_and_tried_again_after_growing_pauses() {
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    giver.given.lock().unwrap().broken = Some("Google could not be reached.".into());
    turn(&w, true, "all");
    w.until("the trouble", || {
        mail(&w)["trouble"] == "Google could not be reached."
    });
    let tries = || giver.asked("mails").len();
    assert_eq!(tries(), 1);
    w.later.store(40, Ordering::SeqCst);
    w.until("the second try", || tries() == 2);
    w.later.store(80, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(800));
    assert_eq!(tries(), 2, "a longer pause now");
    giver.given.lock().unwrap().broken = None;
    w.later.store(200, Ordering::SeqCst);
    w.until("it goes on", || from_mail(&w) == 1);
    assert_eq!(mail(&w)["trouble"], Value::Null);
}

#[test]
fn a_mail_that_cannot_give_is_said_and_gone_on_with_later() {
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    giver.given.lock().unwrap().unready = Some("Sign in to Google again.".into());
    turn(&w, true, "all");
    w.until("the reason", || {
        mail(&w)["trouble"] == "Sign in to Google again."
    });
    assert!(giver.asked("file").is_empty());
    giver.given.lock().unwrap().unready = None;
    w.until("it goes on", || from_mail(&w) == 1);
    w.call(
        "module_set_enabled",
        json!({"id": "mail", "enabled": false}),
    )
    .unwrap();
    w.until("Mail off", || mail(&w)["trouble"] == "Mail is turned off.");
}

#[test]
fn a_file_that_is_gone_is_left_and_one_that_failed_is_asked_again() {
    let (w, giver) = world();
    giver.mail(
        "gone",
        40,
        &[("northway-oct.pdf", &statement("2026-10", "1"))],
    );
    giver.mail(
        "there",
        30,
        &[("northway-nov.pdf", &statement("2026-11", "2"))],
    );
    giver.given.lock().unwrap().gone.insert("gone");
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    w.until("the other", || from_mail(&w) == 1);
    w.act("mail_check", Value::Null);
    w.until("the look", || giver.asked("mails").len() >= 2);
    assert_eq!(
        giver.asked("mails").last().unwrap()["skip"],
        json!(["gone", "there"])
    );
}

#[test]
fn turning_a_sender_on_can_be_undone_and_what_was_counted_stays() {
    let (mut w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    let on = turn(&w, true, "three");
    quiet(&w);
    let longer = turn(&w, true, "all");
    assert!(w.undo(&on).is_err(), "changed since");
    w.undo(&longer).unwrap();
    assert_eq!(mail(&w)["senders"][0]["back"], "three");
    w.restart();
    w.settle();
    w.undo(&on).unwrap();
    assert_eq!(mail(&w)["senders"][0]["state"], "new");
    assert_eq!(from_mail(&w), 1);
    let same = w.try_act(
        "mail_sender",
        json!({"address": BANK, "on": false, "back": "three"}),
    );
    assert!(same.is_ok(), "off is a decision of its own");
    let again = w.try_act(
        "mail_sender",
        json!({"address": BANK, "on": false, "back": "three"}),
    );
    assert_eq!(again.unwrap_err().message, "That sender is already off.");
    turn(&w, true, "three");
    let same = w.try_act(
        "mail_sender",
        json!({"address": BANK, "on": true, "back": "three"}),
    );
    assert_eq!(
        same.unwrap_err().message,
        "It already goes back that far. Choose another time."
    );
}

#[test]
fn with_no_senders_it_says_it_looked() {
    let (w, giver) = world();
    giver.given.lock().unwrap().senders.clear();
    found(&w);
    let m = mail(&w);
    assert_eq!(m["senders"], json!([]));
    assert!(!m["searched"].is_null());
    assert!(m["checked"].is_null(), "nobody's mails were looked at");
    w.act("mail_find", Value::Null);
    w.until("asked again", || giver.asked("senders").len() == 2);
    assert_eq!(entries(&w, "Statements from Mail"), Vec::<String>::new());
}

#[test]
fn turned_on_it_says_at_once_that_it_searches() {
    let (w, giver) = world();
    giver.hold_senders.store(true, Ordering::SeqCst);
    let told = Arc::new(AtomicU64::new(0));
    let hears = told.clone();
    w.engine().on_change(move |_| {
        hears.fetch_add(1, Ordering::SeqCst);
    });
    allow(&w, true);
    // How often it had told when the search was last not shown yet.
    let mut before = told.load(Ordering::SeqCst);
    loop {
        let now = told.load(Ordering::SeqCst);
        if !mail(&w)["search"].is_null() {
            break;
        }
        before = now;
        thread::sleep(Duration::from_millis(2));
    }
    // Its end would tell too, so that is long after.
    thread::sleep(Duration::from_millis(500));
    assert!(told.load(Ordering::SeqCst) > before, "told of the search");
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet_senders(&w);
}

#[test]
fn a_search_that_failed_is_made_again_after_a_restart() {
    let (mut w, giver) = world();
    giver.given.lock().unwrap().broken = Some("No internet.".into());
    allow(&w, true);
    w.until("the trouble", || mail(&w)["trouble"] == "No internet.");
    giver.given.lock().unwrap().broken = None;
    w.restart();
    w.until("the senders", || {
        mail(&w)["senders"].as_array().unwrap().len() == 1
    });
}

#[test]
fn one_file_that_cannot_be_had_does_not_hold_up_the_others_for_good() {
    let (w, giver) = world();
    giver.mail(
        "bad",
        40,
        &[("northway-oct.pdf", &statement("2026-10", "1"))],
    );
    giver.mail(
        "good",
        30,
        &[("northway-nov.pdf", &statement("2026-11", "2"))],
    );
    giver.given.lock().unwrap().stubborn.insert("bad");
    found(&w);
    turn(&w, true, "all");
    // Every pause passes; each try waits for the one before to have failed.
    w.until("the good one", || {
        w.later.fetch_add(4000, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        from_mail(&w) == 1
    });
    let asked = || -> Vec<String> {
        let files = giver.asked("file");
        let id = |f: &Value| f["id"].as_str().unwrap().to_string();
        files.iter().map(id).collect()
    };
    let bad = || asked().iter().filter(|id| *id == "bad").count();
    in_time(&w, "the third try", || bad() == 3);
    // The pause after the third passes too, and the look is over: no fourth.
    w.later.fetch_add(4000, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(bad(), 3);
    let asked = asked();
    assert_eq!(
        asked[..2],
        ["bad", "good"],
        "it goes behind the others at once"
    );
    assert_eq!(mail(&w)["senders"][0]["left"], 1, "still wanted");
}

#[test]
fn the_whole_count_is_known_before_the_first_file() {
    let (w, giver) = world();
    let contents: Vec<String> = (0..30)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, content) in contents.iter().enumerate() {
        let id: &'static str = Box::leak(format!("m{n:02}").into_boxed_str());
        giver.mail(
            id,
            80 - i64::try_from(n).unwrap(),
            &[("northway.pdf", content)],
        );
    }
    found(&w);
    w.reader.hold.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("some to wait", || giver.asked("file").len() >= 3);
    thread::sleep(Duration::from_millis(400));
    let sender = mail(&w)["senders"][0].clone();
    let all = sender["fetched"].as_u64().unwrap() + sender["left"].as_u64().unwrap();
    assert_eq!(all, 30, "{sender}");
    w.reader.hold.store(false, Ordering::SeqCst);
}

#[test]
fn nothing_is_under_way_once_nothing_can_go_on() {
    // Mail turned off while a file is on its way.
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    giver.hold.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("the file asked", || giver.asked("file").len() == 1);
    assert_eq!(mail(&w)["checking"], true);
    w.call(
        "module_set_enabled",
        json!({"id": "mail", "enabled": false}),
    )
    .unwrap();
    w.until("idle", || idle(&w));
    giver.hold.store(false, Ordering::SeqCst);

    // A reader that cannot be set up takes nothing: the fetching does not say it is going on.
    let (mut w, giver) = world();
    let contents: Vec<String> = (0..5)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, id) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        giver.mail(
            id,
            40 - i64::try_from(n).unwrap(),
            &[("northway.pdf", &contents[n])],
        );
    }
    found(&w);
    w.reader.broken.store(true, Ordering::SeqCst);
    w.restart();
    w.until("the failure", || {
        w.overview()["reader"]["state"] == "failed"
    });
    turn(&w, true, "all");
    w.until("three to wait", || giver.asked("file").len() == 3);
    w.until("idle", || idle(&w));
}

#[test]
fn a_shorter_time_stops_wanting_the_older_ones_and_undo_brings_them_back() {
    let (w, giver) = world();
    let contents: Vec<String> = (0..7)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, id) in ["o1", "o2", "o3", "o4", "o5", "r1", "r2"]
        .into_iter()
        .enumerate()
    {
        let days = if n < 5 {
            300 - i64::try_from(n).unwrap()
        } else {
            40 - i64::try_from(n).unwrap()
        };
        giver.mail(id, days, &[("northway.pdf", &contents[n])]);
    }
    found(&w);
    w.reader.hold.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("three to wait", || mail(&w)["senders"][0]["fetched"] == 3);
    let shorter = turn(&w, true, "three");
    w.reader.hold.store(false, Ordering::SeqCst);
    w.until("the recent ones", || from_mail(&w) == 5);
    quiet(&w);
    let asked: Vec<String> = giver
        .asked("file")
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(asked, ["o1", "o2", "o3", "r1", "r2"]);
    w.undo(&shorter).unwrap();
    w.until("the older ones", || from_mail(&w) == 7);
}

#[test]
fn what_is_asked_of_it_is_done_at_once_and_it_stops_at_once() {
    let (w, giver) = world();
    let soon = |what: &str, done: &dyn Fn() -> bool| {
        let start = Instant::now();
        w.until(what, done);
        assert!(start.elapsed() < Duration::from_millis(1500), "{what}");
    };
    thread::sleep(Duration::from_millis(300));
    allow(&w, true);
    soon("the search once on", &|| giver.asked("senders").len() == 1);
    quiet_search(&w);
    thread::sleep(Duration::from_millis(300));
    w.act("mail_find", Value::Null);
    soon("the search asked for", &|| {
        giver.asked("senders").len() == 2
    });
    quiet_search(&w);
    let start = Instant::now();
    w.call(
        "module_set_enabled",
        json!({"id": "money", "enabled": false}),
    )
    .unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
}

fn quiet_search(w: &World) {
    w.until("the search over", || idle(w));
}

const CARDS: &str = "cards@harbour.example";

/// Puts the clock forward again and again until something is so.
fn in_time(w: &World, what: &str, done: impl Fn() -> bool) {
    w.until(what, || {
        w.later.fetch_add(4000, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        done()
    });
}

#[test]
fn a_look_ends_though_a_file_always_fails_and_holds_no_other_up() {
    let (w, giver) = world();
    giver
        .given
        .lock()
        .unwrap()
        .senders
        .push(sender(CARDS, "Harbour Card", 1));
    giver.mail(
        "bad",
        40,
        &[("northway-oct.pdf", &statement("2026-10", "1"))],
    );
    giver.mail_from(
        CARDS,
        "card",
        30,
        &[("northway-card.pdf", &statement("2026-11", "2"))],
    );
    giver.given.lock().unwrap().stubborn.insert("bad");
    found(&w);
    turn(&w, true, "all");
    w.act(
        "mail_sender",
        json!({"address": CARDS, "on": true, "back": "all"}),
    );
    in_time(&w, "the other sender and the end of the look", || {
        from_mail(&w) == 1 && idle(&w)
    });
    in_time(&w, "what came is said", || {
        entries(&w, "Statements from Mail") == ["Harbour Card, 1 statement"]
    });
    let searches = giver.asked("senders").len();
    w.act("mail_find", Value::Null);
    in_time(&w, "a search", || giver.asked("senders").len() > searches);
}

#[test]
fn a_search_that_always_fails_does_not_hold_up_the_fetching() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.given.lock().unwrap().broken_ask = Some("senders");
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    w.act("mail_find", Value::Null);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    w.act("mail_check", Value::Null);
    in_time(&w, "the file", || from_mail(&w) == 1);
}

#[test]
fn mails_listed_for_a_longer_time_than_is_wanted_by_then_are_not_fetched() {
    let (w, giver) = world();
    giver.mail(
        "old",
        300,
        &[("northway-mar.pdf", &statement("2026-03", "1"))],
    );
    giver.mail(
        "recent",
        30,
        &[("northway-nov.pdf", &statement("2026-11", "2"))],
    );
    found(&w);
    giver.hold_mails.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.until("the listing", || giver.asked("mails").len() == 1);
    turn(&w, true, "three");
    giver.hold_mails.store(false, Ordering::SeqCst);
    w.until("the recent one", || from_mail(&w) == 1);
    quiet(&w);
    let asked: Vec<Value> = giver
        .asked("file")
        .iter()
        .map(|f| f["id"].clone())
        .collect();
    assert_eq!(asked, ["recent"]);
}

#[test]
fn undoing_a_longer_time_wants_the_older_mails_no_more() {
    let (w, giver) = world();
    let contents: Vec<String> = (0..6)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    giver.mail("recent", 30, &[("northway.pdf", &contents[5])]);
    for (n, id) in ["o1", "o2", "o3", "o4", "o5"].into_iter().enumerate() {
        giver.mail(
            id,
            300 - i64::try_from(n).unwrap(),
            &[("northway.pdf", &contents[n])],
        );
    }
    found(&w);
    turn(&w, true, "three");
    quiet(&w);
    w.reader.hold.store(true, Ordering::SeqCst);
    let longer = turn(&w, true, "all");
    w.until("three to wait", || mail(&w)["senders"][0]["fetched"] == 4);
    w.undo(&longer).unwrap();
    w.until("nothing left", || mail(&w)["senders"][0]["left"] == 0);
    w.reader.hold.store(false, Ordering::SeqCst);
    quiet(&w);
    assert_eq!(from_mail(&w), 4);
    assert_eq!(giver.asked("file").len(), 4);
}

#[test]
fn turned_on_again_it_fetches_from_the_senders_already_on() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    allow(&w, false);
    thread::sleep(Duration::from_millis(500));
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    allow(&w, true);
    w.until("the new one, with no wait for the next look", || {
        from_mail(&w) == 1
    });
}

#[test]
fn two_addresses_that_look_alike_masked_are_told_apart() {
    let (w, giver) = world();
    let (one, other) = ("1234567890123@cards.example", "9999999990123@cards.example");
    giver.given.lock().unwrap().senders = vec![sender(one, "One", 2), sender(other, "Other", 1)];
    found(&w);
    let masked = w.try_act(
        "mail_sender",
        json!({"address": "XXXX0123@cards.example", "on": true, "back": "all"}),
    );
    assert_eq!(
        masked.unwrap_err().message,
        "That sender is not here any more."
    );
    let on = w.act(
        "mail_sender",
        json!({"address": other, "on": true, "back": "all"}),
    );
    assert_eq!(mail(&w)["senders"][0]["address"], other);
    assert_eq!(mail(&w)["senders"][1]["state"], "new");
    let said = format!("{:?}{}", w.activity(), on["message"]);
    assert!(said.contains("Other") && !said.contains("9999999990123"));
}

#[test]
fn mails_passed_over_are_not_read_again_and_are_no_end() {
    let (w, giver) = world();
    giver.mail("forged", 50, &[("x.pdf", "x")]);
    giver.mail(
        "good",
        30,
        &[("northway-nov.pdf", &statement("2026-11", "1"))],
    );
    giver.given.lock().unwrap().never.insert("forged");
    found(&w);
    turn(&w, true, "all");
    w.until("the good one", || from_mail(&w) == 1);
    quiet(&w);
    let asked = giver.asked("mails");
    assert_eq!(
        asked[1]["skip"],
        json!(["forged"]),
        "asked again at once, without it"
    );
}

fn tell(giver: &Giver) {
    let ctx = giver.ctx.lock().unwrap();
    ctx.as_ref().unwrap().offers().news("statements");
}

/// What was asked after the first `from` asks, each as its sort.
fn sorts(giver: &Giver, from: usize) -> Vec<String> {
    let shared = giver.given.lock().unwrap();
    let sort = |a: &Value| a["ask"].as_str().unwrap().to_string();
    shared.asked[from..].iter().map(sort).collect()
}

fn asks(giver: &Giver) -> usize {
    giver.given.lock().unwrap().asked.len()
}

#[test]
fn senders_that_are_on_are_looked_at_before_new_ones_are_searched_for() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    // Mail's word, "Check now", the six hours and a start.
    let mut w = w;
    for way in ["news", "check", "hours", "start"] {
        let before = asks(&giver);
        match way {
            "news" => tell(&giver),
            "check" => drop(w.act("mail_check", Value::Null)),
            "hours" => w.later.store(6 * 3600 + 60, Ordering::SeqCst),
            _ => w.restart(),
        }
        w.until("both", || {
            sorts(&giver, before).contains(&"senders".to_string())
        });
        quiet(&w);
        // Once each; but an answer that a start was too slow to wait for is asked for again.
        let mut asked = sorts(&giver, before);
        asked.dedup();
        assert_eq!(asked, ["mails", "senders"], "{way}");
    }
}

/// How the search that goes on is shown.
fn searching(whole: bool, seconds: u32) -> Value {
    json!({"whole": whole, "started": "2026-12-26T10:20", "seconds": seconds})
}

#[test]
fn a_search_for_senders_says_how_long_it_has_gone_on() {
    let (w, giver) = world();
    giver.hold_senders.store(true, Ordering::SeqCst);
    allow(&w, true);
    w.until("the search", || giver.asked("senders").len() == 1);
    assert_eq!(mail(&w)["search"], searching(true, 0));
    assert_eq!(
        (&mail(&w)["checking"], &mail(&w)["run"]),
        (&json!(false), &Value::Null)
    );
    w.later.store(40, Ordering::SeqCst);
    assert_eq!(mail(&w)["search"], searching(true, 40));
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet_senders(&w);
    assert_eq!(mail(&w)["search"], Value::Null);
    // The same of the search for new ones only.
    giver.hold_senders.store(true, Ordering::SeqCst);
    tell(&giver);
    w.until("the next search", || giver.asked("senders").len() == 2);
    w.later.store(70, Ordering::SeqCst);
    assert_eq!(mail(&w)["search"], searching(false, 30));
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet_senders(&w);
    assert_eq!(mail(&w)["search"], Value::Null);
}

#[test]
fn a_full_search_leaves_the_last_check_and_its_time_alone() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    w.later.store(5 * 3600, Ordering::SeqCst);
    w.act("mail_find", Value::Null);
    w.until("the search", || giver.asked("senders").len() == 2);
    w.until("it over", || idle(&w));
    let looks = giver.asked("mails").len();
    w.later.store(6 * 3600 + 60, Ordering::SeqCst);
    w.until("six hours after the check", || {
        giver.asked("mails").len() > looks
    });
    quiet(&w);
}

/// A statement mail that has just come, fetched while the search goes on.
fn fetched_by_news_and_by_check_now(w: &World, giver: &Giver) {
    let searches = giver.asked("senders").len();
    giver.mail("a", 2, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    tell(giver);
    w.until("the one news told of", || from_mail(w) == 1);
    giver.mail("b", 1, &[("northway-dec.pdf", &statement("2026-12", "2"))]);
    w.act("mail_check", Value::Null);
    w.until("the one checked for", || from_mail(w) == 2);
    w.until("the check over", || mail(w)["checking"] == false);
    assert_eq!(
        giver.asked("senders").len(),
        searches,
        "the search is asked once"
    );
}

#[test]
fn statements_are_fetched_while_all_the_mail_is_searched() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.hold_senders.store(true, Ordering::SeqCst);
    w.act("mail_find", Value::Null);
    w.until("the search", || giver.asked("senders").len() == 2);
    fetched_by_news_and_by_check_now(&w, &giver);
    assert_eq!(mail(&w)["search"]["whole"], true);
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet(&w);
    let asked = giver.asked("senders");
    assert_eq!(asked.len(), 3, "the latest once more, after it");
    assert!(asked[1]["since"].is_null() && !asked[2]["since"].is_null());
}

#[test]
fn statements_are_fetched_while_new_senders_are_searched_for() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.hold_senders.store(true, Ordering::SeqCst);
    tell(&giver);
    w.until("the search", || giver.asked("senders").len() == 2);
    fetched_by_news_and_by_check_now(&w, &giver);
    assert_eq!(mail(&w)["search"]["whole"], false);
    assert_eq!(giver.asked("senders").len(), 2);
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet(&w);
}

#[test]
fn news_that_comes_while_new_senders_are_searched_for_has_them_searched_for_once_more() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.park_next.store(true, Ordering::SeqCst);
    giver.parked.store(true, Ordering::SeqCst);
    tell(&giver);
    w.until("the search", || giver.asked("senders").len() == 2);
    // From an address not known, after Mail has looked.
    let new = sender(ADDED, "Quayside", 1);
    giver.given.lock().unwrap().senders.push(new);
    let looks = giver.asked("mails").len();
    tell(&giver);
    w.until("the check", || giver.asked("mails").len() > looks);
    giver.parked.store(false, Ordering::SeqCst);
    w.until("the new sender", || listed(&w).len() == 2);
    quiet(&w);
    assert_eq!(giver.asked("senders").len(), 3);
}

#[test]
fn a_search_that_waits_for_a_check_that_failed_is_not_shown_as_under_way() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.park_next.store(true, Ordering::SeqCst);
    giver.parked.store(true, Ordering::SeqCst);
    tell(&giver);
    w.until("the search", || giver.asked("senders").len() == 2);
    giver.given.lock().unwrap().broken_ask = Some("mails");
    tell(&giver);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    assert_eq!(mail(&w)["search"]["whole"], false);
    giver.parked.store(false, Ordering::SeqCst);
    w.until("nothing under way", || mail(&w)["search"].is_null());
    assert_eq!(giver.asked("senders").len(), 2, "it waits for the check");
}

#[test]
fn a_search_under_way_is_still_shown_after_mail_could_not_give_for_a_moment() {
    let (w, giver) = world();
    found(&w);
    giver.hold_senders.store(true, Ordering::SeqCst);
    w.act("mail_find", Value::Null);
    w.until("the search", || giver.asked("senders").len() == 2);
    giver.given.lock().unwrap().unready = Some("Mail is starting.".into());
    w.until("the reason", || mail(&w)["trouble"] == "Mail is starting.");
    giver.given.lock().unwrap().unready = None;
    w.until("no reason", || mail(&w)["trouble"].is_null());
    assert_eq!(mail(&w)["search"]["whole"], true);
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet(&w);
}

#[test]
fn a_check_and_a_search_show_at_once() {
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    giver.hold.store(true, Ordering::SeqCst);
    giver.hold_senders.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.act("mail_find", Value::Null);
    w.until("both asked", || {
        giver.asked("file").len() == 1 && giver.asked("senders").len() == 2
    });
    let m = mail(&w);
    assert_eq!(m["checking"], true);
    assert_eq!((&m["run"]["at"], &m["run"]["of"]), (&json!(1), &json!(1)));
    assert_eq!(m["search"]["whole"], true);
    giver.hold.store(false, Ordering::SeqCst);
    giver.hold_senders.store(false, Ordering::SeqCst);
    quiet(&w);
}

#[test]
fn all_the_mail_is_searched_without_waiting_for_the_checks() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.hold_mails.store(true, Ordering::SeqCst);
    let looks = giver.asked("mails").len();
    tell(&giver);
    w.until("the look", || giver.asked("mails").len() > looks);
    // The short search waits for the look, and this makes it needless.
    w.act("mail_find", Value::Null);
    w.until("the search", || giver.asked("senders").len() == 2);
    assert!(giver.asked("senders")[1]["since"].is_null());
    giver.hold_mails.store(false, Ordering::SeqCst);
    quiet(&w);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(giver.asked("senders").len(), 2);
}

#[test]
fn all_the_mail_asked_for_while_new_senders_are_searched_for_comes_after() {
    let (w, giver) = world();
    found(&w);
    giver.hold_senders.store(true, Ordering::SeqCst);
    tell(&giver);
    w.until("the short search", || giver.asked("senders").len() == 2);
    w.act("mail_find", Value::Null);
    assert_eq!(mail(&w)["search"]["whole"], true);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(giver.asked("senders").len(), 2, "one search at a time");
    giver.hold_senders.store(false, Ordering::SeqCst);
    w.until("then all of it", || giver.asked("senders").len() == 3);
    assert!(giver.asked("senders")[2]["since"].is_null());
    quiet_senders(&w);
}

#[test]
fn a_search_that_fails_does_not_pause_the_checks() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.given.lock().unwrap().broken_ask = Some("senders");
    w.act("mail_find", Value::Null);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    assert_eq!(mail(&w)["search"], Value::Null);
    giver.mail("a", 1, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    tell(&giver);
    w.until("the statement, with no time gone by", || from_mail(&w) == 1);
    w.until("the check over", || mail(&w)["checking"] == false);
    assert_eq!(mail(&w)["trouble"], "That took too long.", "still said");
}

#[test]
fn a_check_that_fails_does_not_pause_the_search() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.given.lock().unwrap().broken_ask = Some("mails");
    w.act("mail_check", Value::Null);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    assert_eq!(mail(&w)["checking"], false);
    w.act("mail_find", Value::Null);
    w.until("the search, with no time gone by", || {
        giver.asked("senders").len() == 2 && mail(&w)["search"].is_null()
    });
    assert_eq!(mail(&w)["trouble"], "That took too long.", "still said");
}

/// How the last search of all the mail is said to have ended.
fn searched(found: u32, late: bool) -> Value {
    json!({"at": "2026-12-26T10:20", "found": found, "late": late})
}

/// Searches all the mail and waits for the end of it.
fn search_all(w: &World, giver: &Giver) {
    let searches = giver.asked("senders").len();
    w.act("mail_find", Value::Null);
    w.until("the search", || giver.asked("senders").len() > searches);
    w.until("it over", || idle(w));
}

#[test]
fn it_says_how_the_last_search_of_all_the_mail_ended() {
    let (mut w, giver) = world();
    assert_eq!(mail(&w)["searched"], Value::Null);
    found(&w);
    assert_eq!(mail(&w)["searched"], searched(1, false));
    // One not known with a file, and one with only a link.
    let mut link = sender("notice@pay.example", "Pay", 1);
    link["without_file"] = json!(1);
    {
        let mut shared = giver.given.lock().unwrap();
        shared.senders.extend([sender(ADDED, "Quayside", 1), link]);
        shared.late = true;
    }
    search_all(&w, &giver);
    assert_eq!(mail(&w)["searched"], searched(1, true));
    // A short search does not change it.
    giver
        .given
        .lock()
        .unwrap()
        .senders
        .push(sender(SECOND, "Northway Cards", 2));
    tell(&giver);
    w.until("the new sender", || listed(&w).len() == 4);
    quiet_senders(&w);
    assert_eq!(mail(&w)["searched"], searched(1, true));
    giver.given.lock().unwrap().unready = Some("Sign in to Google again.".into());
    w.restart();
    assert_eq!(mail(&w)["searched"], searched(1, true), "kept");
}

#[test]
fn a_search_that_ran_out_of_time_removes_no_sender_to_decide_about() {
    let (w, giver) = world();
    giver
        .given
        .lock()
        .unwrap()
        .senders
        .push(sender(SECOND, "Northway Cards", 2));
    found(&w);
    assert_eq!(listed(&w).len(), 2);
    {
        let mut shared = giver.given.lock().unwrap();
        shared.senders.retain(|s| s["address"] == BANK);
        shared.late = true;
    }
    search_all(&w, &giver);
    assert_eq!(listed(&w).len(), 2);
    giver.given.lock().unwrap().late = false;
    search_all(&w, &giver);
    assert_eq!(listed(&w).len(), 1);
}

#[test]
fn a_search_from_before_the_link_was_turned_off_and_on_stores_nothing() {
    for short in [false, true] {
        let (w, giver) = world();
        if short {
            found(&w);
        }
        giver.park_next.store(true, Ordering::SeqCst);
        giver.parked.store(true, Ordering::SeqCst);
        let before = giver.asked("senders").len();
        if short {
            giver.given.lock().unwrap().senders = vec![sender(SECOND, "Northway Cards", 2)];
            tell(&giver);
        } else {
            allow(&w, true);
        }
        w.until("the search", || giver.asked("senders").len() == before + 1);
        // Off and on again at once, and the mailbox holds other senders by now.
        giver.given.lock().unwrap().senders = vec![sender(ADDED, "Quayside", 1)];
        allow(&w, false);
        allow(&w, true);
        w.until("a search anew", || {
            giver.asked("senders").len() == before + 2
        });
        assert!(giver.asked("senders")[before + 1]["since"].is_null());
        giver.parked.store(false, Ordering::SeqCst);
        quiet_senders(&w);
        thread::sleep(Duration::from_millis(500));
        let all: Vec<String> = listed(&w).into_iter().map(|s| s.0).collect();
        assert!(all.contains(&ADDED.to_string()), "short: {short}, {all:?}");
        assert!(
            !all.contains(&SECOND.to_string()),
            "short: {short}, {all:?}"
        );
        assert_eq!(all.len(), 1, "short: {short}, {all:?}");
    }
}

#[test]
fn it_stops_at_once_with_a_search_and_a_check_under_way() {
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    found(&w);
    giver.hold.store(true, Ordering::SeqCst);
    giver.hold_senders.store(true, Ordering::SeqCst);
    turn(&w, true, "all");
    w.act("mail_find", Value::Null);
    w.until("both asked", || {
        giver.asked("file").len() == 1 && giver.asked("senders").len() == 2
    });
    let start = Instant::now();
    w.call(
        "module_set_enabled",
        json!({"id": "money", "enabled": false}),
    )
    .unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
}

/// Two senders that are on, `CARDS` looked at before `BANK`.
fn two_on(w: &World, giver: &Giver) {
    let mut senders = giver.given.lock().unwrap().senders.clone();
    senders.push(sender(CARDS, "Harbour Card", 1));
    giver.given.lock().unwrap().senders = senders;
    found(w);
    for address in [CARDS, BANK] {
        w.act(
            "mail_sender",
            json!({"address": address, "on": true, "back": "all"}),
        );
    }
    w.until("both looked at", || {
        giver.asked("mails").len() == 2 && idle(w)
    });
}

/// Whose mails were asked for after the first `from` asks for mails.
fn looked_at(giver: &Giver, from: usize) -> Vec<String> {
    let asked = giver.asked("mails");
    let who = |a: &Value| a["senders"][0].as_str().unwrap().to_string();
    asked[from..].iter().map(who).collect()
}

#[test]
fn asked_again_while_looking_it_does_not_start_over() {
    let (w, giver) = world();
    two_on(&w, &giver);
    giver.hold_mails.store(true, Ordering::SeqCst);
    w.act("mail_check", Value::Null);
    w.until("the first", || giver.asked("mails").len() == 3);
    w.act("mail_check", Value::Null);
    giver.hold_mails.store(false, Ordering::SeqCst);
    w.until("over", || idle(&w));
    // The one being asked about is asked once more, as its answer may be old.
    assert_eq!(looked_at(&giver, 2), [CARDS, CARDS, BANK]);
}

#[test]
fn news_while_looking_goes_on_with_the_one_at_hand_and_then_the_others_again() {
    let (w, giver) = world();
    giver.mail("a", 30, &[("northway-oct.pdf", &statement("2026-10", "1"))]);
    giver.hold.store(true, Ordering::SeqCst);
    let mut senders = giver.given.lock().unwrap().senders.clone();
    senders.push(sender(CARDS, "Harbour Card", 1));
    giver.given.lock().unwrap().senders = senders;
    found(&w);
    for address in [CARDS, BANK] {
        w.act(
            "mail_sender",
            json!({"address": address, "on": true, "back": "all"}),
        );
    }
    w.until("the bank's file", || giver.asked("file").len() == 1);
    // One for each: the one looked at already, and the one at hand.
    giver.mail_from(
        CARDS,
        "card",
        1,
        &[("northway-card.pdf", &statement("2026-11", "2"))],
    );
    giver.mail("b", 1, &[("northway-nov.pdf", &statement("2026-11", "3"))]);
    tell(&giver);
    giver.hold.store(false, Ordering::SeqCst);
    w.until("all three", || from_mail(&w) == 3);
    assert_eq!(looked_at(&giver, 2), [BANK, CARDS]);
    let files: Vec<Value> = giver
        .asked("file")
        .iter()
        .map(|f| f["id"].clone())
        .collect();
    assert_eq!(files, ["a", "b", "card"]);
}

#[test]
fn a_look_that_failed_is_tried_again_before_new_senders_are_searched_for() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.given.lock().unwrap().broken_ask = Some("mails");
    let before = asks(&giver);
    tell(&giver);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    giver.given.lock().unwrap().broken_ask = None;
    w.later.store(40, Ordering::SeqCst);
    w.until("both", || {
        sorts(&giver, before).contains(&"senders".to_string())
    });
    assert_eq!(sorts(&giver, before), ["mails", "mails", "senders"]);
}

#[test]
fn it_says_which_sender_is_looked_at_and_how_the_last_look_went() {
    let (w, giver) = world();
    two_on(&w, &giver);
    assert_eq!(mail(&w)["run"], Value::Null);
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    giver.hold_mails.store(true, Ordering::SeqCst);
    giver.hold.store(true, Ordering::SeqCst);
    w.act("mail_check", Value::Null);
    w.until("the first", || giver.asked("mails").len() == 3);
    let run = |at: u32, seconds: u32| {
        json!({"at": at, "of": 2, "started": "2026-12-26T10:20",
        "seconds": seconds})
    };
    assert_eq!(mail(&w)["run"], run(1, 0));
    w.later.store(10, Ordering::SeqCst);
    giver.hold_mails.store(false, Ordering::SeqCst);
    w.until("the file", || giver.asked("file").len() == 1);
    assert_eq!(mail(&w)["run"], run(2, 10));
    w.later.store(30, Ordering::SeqCst);
    giver.hold.store(false, Ordering::SeqCst);
    quiet_senders(&w);
    let last = json!({"seconds": 30, "statements": 1});
    assert_eq!((&mail(&w)["run"], &mail(&w)["last"]), (&Value::Null, &last));
    let mut w = w;
    giver.given.lock().unwrap().unready = Some("Sign in to Google again.".into());
    w.restart();
    assert_eq!(mail(&w)["last"], last, "kept");
}

/// How long the last round is said to have taken, once nothing is under way.
fn took(w: &World) -> Value {
    quiet_senders(w);
    mail(w)["last"]["seconds"].clone()
}

#[test]
fn the_time_of_a_look_leaves_out_the_pause_after_a_failure() {
    let (w, giver) = world();
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    giver.given.lock().unwrap().broken_ask = Some("mails");
    w.act("mail_check", Value::Null);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    giver.given.lock().unwrap().broken_ask = None;
    w.later.store(1000, Ordering::SeqCst);
    w.until("tried again", || giver.asked("mails").len() == 3);
    assert_eq!(took(&w), 0);
}

#[test]
fn the_time_of_a_look_leaves_out_while_mail_cannot_give() {
    let (w, giver) = world();
    found(&w);
    giver.given.lock().unwrap().unready = Some("Sign in to Google again.".into());
    turn(&w, true, "all");
    w.until("the reason", || !mail(&w)["trouble"].is_null());
    w.later.store(1000, Ordering::SeqCst);
    giver.given.lock().unwrap().unready = None;
    w.until("looked at", || giver.asked("mails").len() == 1);
    w.until("over", || !mail(&w)["last"].is_null());
    assert_eq!(took(&w), 0);
}

#[test]
fn the_time_of_a_look_leaves_out_while_the_reader_cannot_be_set_up() {
    let (mut w, giver) = world();
    let contents: Vec<String> = (0..5)
        .map(|n| statement("2026-10", &n.to_string()))
        .collect();
    for (n, id) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        giver.mail(
            id,
            40 - i64::try_from(n).unwrap(),
            &[("northway.pdf", &contents[n])],
        );
    }
    found(&w);
    w.reader.broken.store(true, Ordering::SeqCst);
    w.restart();
    w.until("the failure", || {
        w.overview()["reader"]["state"] == "failed"
    });
    turn(&w, true, "all");
    w.until("three to wait", || mail(&w)["senders"][0]["fetched"] == 3);
    // The step after it, which finds the reader full, is taken at once.
    thread::sleep(Duration::from_millis(300));
    w.later.store(1000, Ordering::SeqCst);
    w.reader.broken.store(false, Ordering::SeqCst);
    w.act("set_up_again", Value::Null);
    quiet(&w);
    assert_eq!(took(&w), 0);
}

#[test]
fn a_round_in_which_nothing_could_be_looked_at_is_not_told_as_the_last() {
    let (w, giver) = world();
    found(&w);
    giver.mail("a", 30, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    turn(&w, true, "all");
    quiet(&w);
    let before = (mail(&w)["last"].clone(), mail(&w)["checked"].clone());
    assert_eq!(before.0["statements"], 1);
    giver.given.lock().unwrap().missing = true;
    w.later.store(600, Ordering::SeqCst);
    w.act("mail_check", Value::Null);
    w.until("the failure", || !mail(&w)["trouble"].is_null());
    w.until("the search after it", || giver.asked("senders").len() == 2);
    quiet_senders(&w);
    assert_eq!(
        (mail(&w)["last"].clone(), mail(&w)["checked"].clone()),
        before
    );
}

#[test]
fn each_sender_says_the_day_of_the_newest_statement_mail_fetched() {
    let (w, giver) = world();
    giver.mail("a", 20, &[("northway-nov.pdf", &statement("2026-11", "1"))]);
    giver.mail("b", 10, &[("northway-dec.pdf", &statement("2026-12", "2"))]);
    // Gone from the mailbox: its statement was not fetched.
    giver.mail("c", 1, &[("northway-x.pdf", &statement("2026-12", "3"))]);
    giver.given.lock().unwrap().gone.insert("c");
    found(&w);
    let latest = || mail(&w)["senders"][0]["latest"].clone();
    assert_eq!(latest(), "2026-12-02", "the day of the newest mail of all");
    turn(&w, true, "all");
    quiet(&w);
    assert_eq!(latest(), "2026-12-16");
}

#[test]
fn the_day_of_the_newest_statement_mail_never_goes_back() {
    let (w, giver) = world();
    // Older than the newest the search saw, which was on 2 December.
    giver.mail(
        "a",
        100,
        &[("northway-sep.pdf", &statement("2026-09", "1"))],
    );
    found(&w);
    turn(&w, true, "all");
    quiet(&w);
    assert_eq!(from_mail(&w), 1);
    assert_eq!(mail(&w)["senders"][0]["latest"], "2026-12-02");
}

#[test]
fn what_is_asked_of_it_says_nothing_more_than_the_page_shows() {
    let (w, _giver) = world();
    found(&w);
    for act in ["mail_find", "mail_check"] {
        assert_eq!(w.act(act, Value::Null)["message"], "", "{act}");
    }
}
