//! What Mail hands to Transactions, against a Google of our own. Every name, address and number
//! here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use common::*;
use serde_json::{Value, json};
use talaria_core::{
    AppError, Device, Engine, ErrorCode, Manifest, Module, ModuleContext, Now, Platform,
    SettingControl, SettingDef, Take,
};
use talaria_mail::{Clock, Endpoints, Mail, Setup};

const BANK: &str = "estatement@harbourbank.example";
const CARD: &str = "statements@harbourcard.example";
const PDF: &[u8] = b"%PDF-1.4 invented";

/// Stands where Transactions does.
struct Money(Arc<Mutex<Option<ModuleContext>>>, Arc<AtomicUsize>);

impl Module for Money {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "money",
            name: "Transactions",
            description: "Asks",
            prerequisites: Vec::new(),
            settings: vec![SettingDef {
                key: "mail_statements".into(),
                label: "Get statements from Mail".into(),
                help: None,
                group: None,
                control: SettingControl::Toggle { default: false },
            }],
            contract: "",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[Take {
                from: "mail",
                offer: "statements",
                setting: "mail_statements",
            }],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn news(&mut self, from: &str, offer: &str) {
        assert_eq!((from, offer), ("mail", "statements"));
        self.1.fetch_add(1, Ordering::SeqCst);
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }
}

/// Days since 1970 as a date, after Howard Hinnant's `civil_from_days`.
fn local(seconds: i64) -> String {
    let z = seconds.div_euclid(86_400) + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let rest = seconds.rem_euclid(86_400);
    format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

/// The words of a header, lower case, with a space around each.
fn words(text: &str) -> String {
    let lower = text.to_lowercase();
    let all: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    format!(" {} ", all.join(" "))
}

/// The terms of a search: a group in braces holds when one of it does.
fn terms(query: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let (mut term, mut quoted, mut grouped) = (String::new(), false, false);
    for c in query.chars().chain([' ']) {
        match c {
            '"' => quoted = !quoted,
            '{' if !quoted => {
                grouped = true;
                out.push(Vec::new());
            }
            ' ' | '}' if !quoted => {
                if !term.is_empty() {
                    let term = std::mem::take(&mut term);
                    match out.last_mut() {
                        Some(group) if grouped => group.push(term),
                        _ => out.push(vec![term]),
                    }
                }
                grouped &= c != '}';
            }
            c => term.push(c),
        }
    }
    out
}

/// Whether a message is found by one term, as Gmail would find it.
fn holds(message: &Message, term: &str) -> bool {
    if let Some(term) = term.strip_prefix('-') {
        return !holds(message, term);
    }
    let header = |name: &str| {
        message
            .headers
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.to_lowercase())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let labelled = |label: &str| message.labels.iter().any(|l| l == label);
    match term.split_once(':').unwrap() {
        ("subject", phrase) => words(&header("Subject")).contains(&words(phrase)),
        ("from", "me") => header("From").contains(ME),
        ("from", address) => header("From").contains(address),
        ("in", "trash") => labelled("TRASH"),
        ("in", "spam") => labelled("SPAM"),
        ("in", "drafts") => labelled("DRAFT"),
        ("has", "attachment") => !message.files.is_empty(),
        ("filename", ending) => message
            .files
            .iter()
            .any(|f| f.1.to_lowercase().ends_with(&format!(".{ending}"))),
        ("after", at) => NOW - message.ago * 60 > at.parse::<i64>().unwrap(),
        other => panic!("a search Gmail would not be asked: {other:?}"),
    }
}

/// The Google of the other tests, with a search in front of it.
struct Search {
    /// Mails to a page of what is found.
    page: AtomicUsize,
    queries: Mutex<Vec<String>>,
    /// Requests to be kept waiting, each once.
    holds: Mutex<Vec<Hold>>,
}

/// One such: a piece of the request, and the fake's ends of a `Held`.
struct Hold {
    piece: String,
    arrived: mpsc::Sender<()>,
    release: mpsc::Receiver<()>,
}

/// A request that Google keeps waiting until it is let go.
struct Held {
    arrived: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}

impl Held {
    fn arrived(&self) {
        self.arrived.recv_timeout(Duration::from_secs(20)).unwrap();
    }

    fn release(&self) {
        self.release.send(()).unwrap();
    }
}

struct Rig {
    world: World,
    money: Arc<Mutex<Option<ModuleContext>>>,
    search: Arc<Search>,
    /// How often Transactions was told that a statement may have come.
    told: Arc<AtomicUsize>,
    /// Seconds the clock is ahead.
    later: Arc<AtomicI64>,
}

fn searching(world: &mut World) -> Arc<Search> {
    let search = Arc::new(Search {
        page: AtomicUsize::new(100),
        queries: Mutex::default(),
        holds: Mutex::default(),
    });
    let (google, kept) = (world.google.clone(), search.clone());
    let behind = world.url.clone();
    let agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .new_agent();
    world.url = serve(move |method, path, query, body| {
        let line = format!("{method} {path}?{query}");
        let held = {
            let mut holds = kept.holds.lock().unwrap();
            let at = holds.iter().position(|h| line.contains(h.piece.as_str()));
            at.map(|at| holds.remove(at))
        };
        if let Some(Hold {
            arrived, release, ..
        }) = held
        {
            let _ = arrived.send(());
            let _ = release.recv_timeout(Duration::from_mins(1));
        }
        let q = value_of(query, "q");
        if method == "GET" && path == "/gmail/v1/users/me/messages" && !q.is_empty() {
            kept.queries.lock().unwrap().push(q.clone());
            let mut google = google.lock().unwrap();
            google.log.push(line.clone());
            if let Some((piece, more)) = &google.slow
                && format!("{method} {path}").contains(piece.as_str())
            {
                std::thread::sleep(*more);
            }
            let failure = google
                .failures
                .iter()
                .position(|(piece, ..)| line.contains(piece.as_str()));
            if let Some(at) = failure {
                let (_, status, body) = google.failures.remove(at).unwrap();
                return Some((status, Vec::new(), body.into_bytes()));
            }
            let groups = terms(&q);
            let mut found: Vec<&Message> = google
                .messages
                .iter()
                .filter(|m| {
                    groups
                        .iter()
                        .all(|group| group.iter().any(|term| holds(m, term)))
                })
                .collect();
            found.sort_by_key(|m| m.ago);
            let size = kept.page.load(Ordering::SeqCst);
            let from: usize = value_of(query, "pageToken").parse().unwrap_or(0);
            let listed: Vec<_> = found
                .iter()
                .skip(from)
                .take(size)
                .map(|m| json!({"id": m.id, "threadId": m.thread}))
                .collect();
            let mut out = json!({ "messages": listed });
            if from + size < found.len() {
                out["nextPageToken"] = json!((from + size).to_string());
            }
            return Some((200, Vec::new(), out.to_string().into_bytes()));
        }
        let url = format!("{behind}{path}?{query}");
        let response = match method {
            "GET" => agent.get(&url).call(),
            "DELETE" => agent.delete(&url).call(),
            _ => agent.post(&url).send(body),
        }
        .ok()?;
        let status = response.status().as_u16();
        let body = response.into_body().read_to_vec().ok()?;
        Some((status, Vec::new(), body))
    });
    search
}

impl Rig {
    /// Mail started, with a module beside it that may ask once allowed.
    fn new(messages: Vec<Message>) -> Self {
        let mut world = World::new(messages);
        let search = searching(&mut world);
        // A minute long enough that only a test about time runs out of it.
        world.pace.minute = Duration::from_mins(1);
        Self {
            world,
            money: Arc::default(),
            told: Arc::default(),
            later: Arc::default(),
            search,
        }
    }

    fn start(&mut self, invented: bool) {
        let world = &mut self.world;
        let later = self.later.clone();
        let clock = Clock {
            now: Arc::new(move || NOW + later.load(Ordering::SeqCst)),
            local: Arc::new(local),
        };
        let opened = world.opened.clone();
        let endpoints = Endpoints {
            auth: format!("{}/auth", world.url),
            token: format!("{}/token", world.url),
            api: world.url.clone(),
        };
        let setup = Setup::google(
            world.documents(),
            clock.clone(),
            Arc::new(move |url: &str| {
                opened.lock().unwrap().push(url.into());
                true
            }),
        )
        .endpoints(endpoints)
        .pace(world.pace);
        #[cfg(feature = "invented")]
        let setup = if invented {
            Setup::invented(world.documents(), clock)
        } else {
            setup
        };
        let _ = invented;
        let device = Device {
            version: "0.0.0".into(),
            sandbox: false,
            device_name: "Test Mac".into(),
            capabilities: BTreeSet::new(),
            platform: Platform::Macos,
            can_be_engine: true,
            engine_prerequisites: Vec::new(),
            clock: Box::new(|| Now {
                date: "2026-12-26".into(),
                time: "10:20".into(),
            }),
        };
        let modules: Vec<Box<dyn Module>> = vec![
            Box::new(Mail::new(setup)),
            Box::new(Money(self.money.clone(), self.told.clone())),
        ];
        let engine = Engine::with_ai(
            world.dir.path().join("data"),
            modules,
            device,
            world.ai.clone(),
        )
        .unwrap();
        world.engine = Some(engine);
        for id in ["mail", "money"] {
            world.call("module_set_enabled", json!({"id": id, "enabled": true}));
        }
        world.call(
            "module_setting_set",
            json!({"id": "money", "key": "mail_statements", "value": true}),
        );
    }

    fn connected(messages: Vec<Message>) -> Self {
        let mut rig = Self::new(messages);
        rig.start(false);
        rig.world.connect();
        rig.world.ready();
        rig
    }

    fn ask(&self, input: Value) -> Result<Value, AppError> {
        let answered = self.asking(input)?;
        answered.recv_timeout(Duration::from_secs(70)).unwrap()
    }

    /// Asks and does not wait for the answer.
    fn asking(&self, input: Value) -> Result<mpsc::Receiver<Result<Value, AppError>>, AppError> {
        let ctx = self.money.lock().unwrap().clone().unwrap();
        let (done, answered) = mpsc::channel();
        ctx.offers().ask(
            "mail",
            "statements",
            input,
            Duration::from_mins(1),
            move |result| done.send(result).unwrap(),
        )?;
        Ok(answered)
    }

    fn hold(&self, piece: &str) -> Held {
        let (arrived, seen) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let mut holds = self.search.holds.lock().unwrap();
        holds.push(Hold {
            piece: piece.into(),
            arrived,
            release: released,
        });
        Held {
            arrived: seen,
            release,
        }
    }

    /// Mails whose headers alone were asked for: what only a search for senders does.
    fn headed(&self) -> usize {
        self.world.google().count("format=metadata")
    }

    fn senders(&self) -> Vec<Value> {
        let answer = self.ask(json!({"ask": "senders"})).unwrap();
        answer["senders"].as_array().unwrap().clone()
    }

    fn mails(&self, senders: &[&str], since: i64, skip: &[&str]) -> (Vec<Value>, bool) {
        let answer = self
            .ask(json!({"ask": "mails", "senders": senders, "since": since, "skip": skip}))
            .unwrap();
        (
            answer["mails"].as_array().unwrap().clone(),
            answer["more"].as_bool().unwrap(),
        )
    }

    fn file(&self, id: &str, part: &str, senders: &[&str]) -> Value {
        self.ask(json!({"ask": "file", "id": id, "part": part, "senders": senders}))
            .unwrap()
    }

    fn handed(&self) -> Vec<String> {
        self.world
            .activity()
            .iter()
            .filter(|e| e["title"] == "Handed a statement to Transactions")
            .map(|e| e["detail"].as_str().unwrap().into())
            .collect()
    }
}

/// What Google writes of a mail that passed.
fn passed(domain: &str) -> String {
    format!(
        "mx.google.com;\r\n       dkim=pass header.i=@{domain} header.s=s1 header.b=AbC+/12;\r\n       \
         spf=pass (google.com: domain of no-reply@{domain} designates 192.0.2.1 as permitted sender) \
         smtp.mailfrom=no-reply@{domain};\r\n       dmarc=pass (p=REJECT sp=REJECT dis=NONE) \
         header.from={domain}"
    )
}

/// A statement mail that passed, `days` old, with one file.
fn statement(id: &str, address: &str, days: i64) -> Message {
    let domain = address.rsplit('@').next().unwrap();
    let mut message = Message::new(
        id,
        &format!("t-{id}"),
        &format!("Harbour Bank <{address}>"),
        "Your account statement",
        "Attached.",
    )
    .ago(days * 24 * 60)
    .header("Authentication-Results", &passed(domain));
    message.files = vec![file("2", "statement.pdf", "application/pdf", PDF)];
    message
}

fn file(part: &str, name: &str, mime: &str, content: &[u8]) -> (String, String, String, Vec<u8>) {
    (part.into(), name.into(), mime.into(), content.to_vec())
}

fn ids(mails: &[Value]) -> Vec<&str> {
    mails.iter().map(|m| m["id"].as_str().unwrap()).collect()
}

fn addresses(senders: &[Value]) -> Vec<&str> {
    senders
        .iter()
        .map(|s| s["address"].as_str().unwrap())
        .collect()
}

#[test]
fn senders_are_counted_from_headers_over_the_whole_mailbox() {
    // 26 December less 24, 54 and 420 days: 2 December, 2 November, and 1 November 2025.
    let link = statement("b3", BANK, 420).header("Subject", "Your e-Statement 2025");
    let mut link = link;
    link.files.clear();
    let newest = statement("b1", BANK, 24).header("Subject", "Account statement for November 2026");
    let card = statement("c1", CARD, 14)
        .header("From", CARD)
        .header("Subject", "Your credit card bill has been generated");
    let rig = Rig::connected(vec![
        newest,
        statement("b2", BANK, 54),
        link,
        card,
        statement("spam", BANK, 3).labels(&["SPAM"]),
        statement("trash", BANK, 3).labels(&["TRASH"]),
        statement("mine", ME, 3),
        statement("other", "news@shop.example", 3).header("Subject", "A sale on statements?"),
        statement("none", "offers@shop.example", 3).header("Subject", "Our offers"),
    ]);
    rig.search.page.store(2, Ordering::SeqCst);
    let before = rig.world.google().log.len();
    let senders = rig.senders();
    assert_eq!(
        senders,
        [
            json!({"address": BANK, "name": "Harbour Bank", "mails": 3, "without_file": 1,
                "from": "2025-11-01", "to": "2026-12-02",
                "subject": "Account statement for November 2026"}),
            json!({"address": "news@shop.example", "name": "Harbour Bank", "mails": 1,
                "without_file": 0, "from": "2026-12-23", "to": "2026-12-23",
                "subject": "A sale on statements?"}),
            json!({"address": CARD, "name": "", "mails": 1, "without_file": 0,
                "from": "2026-12-12", "to": "2026-12-12",
                "subject": "Your credit card bill has been generated"}),
        ]
    );
    assert!(rig.handed().is_empty());
    let asked: Vec<_> = rig.world.google().log[before..].to_vec();
    assert!(asked.iter().all(|l| l.starts_with("GET ")), "{asked:?}");
    assert!(
        asked
            .iter()
            .all(|l| !l.contains("format=full") && !l.contains("/attachments/")),
        "{asked:?}"
    );
    let queries = rig.search.queries.lock().unwrap().clone();
    for query in &queries {
        for wanted in ["-from:me", "-in:trash", "-in:spam", "subject:estatement"] {
            assert!(query.contains(wanted), "{query}");
        }
    }
    assert!(queries.iter().any(|q| q.contains("has:attachment")));
}

#[test]
fn senders_asked_for_since_a_moment_are_only_those_who_wrote_after_it() {
    let rig = Rig::connected(vec![statement("old", BANK, 10), statement("new", CARD, 1)]);
    let answer = rig
        .ask(json!({"ask": "senders", "since": NOW - 2 * 86_400}))
        .unwrap();
    assert_eq!(addresses(answer["senders"].as_array().unwrap()), [CARD]);
    assert_eq!(answer["partial"], false, "all of them were looked at");
}

#[test]
fn no_more_than_600_mails_are_looked_at_newest_first() {
    let mails = (0..605_i64)
        .map(|n| {
            let mut m = statement(&format!("m{n}"), BANK, 1);
            m.ago = 40 * 24 * 60 + n;
            m
        })
        .collect();
    let rig = Rig::connected(mails);
    rig.search.page.store(500, Ordering::SeqCst);
    let before = rig.world.google().count("format=metadata");
    let answer = rig.ask(json!({"ask": "senders"})).unwrap();
    assert_eq!(answer["partial"], true, "five were not looked at");
    assert_eq!(answer["late"], false, "cut by number, not by time");
    let senders = &answer["senders"];
    assert_eq!(senders[0]["mails"], 600);
    assert_eq!(senders[0]["without_file"], 0);
    assert_eq!(rig.world.google().count("format=metadata") - before, 600);
}

/// Many notices that never have a file crowd out no old statement.
#[test]
fn mails_with_a_file_are_looked_at_before_those_without() {
    let mut mails: Vec<Message> = (0..150_i64)
        .map(|n| {
            let mut m = statement(&format!("n{n}"), "notice@pay.example", 1 + n / 10);
            m.files.clear();
            m.header("From", "notice@pay.example")
        })
        .collect();
    mails.push(statement("old", BANK, 1200));
    let rig = Rig::connected(mails);
    rig.search.page.store(500, Ordering::SeqCst);
    let before = rig.world.google().log.len();
    let senders = rig.senders();
    let asked = rig.world.google().log[before..].to_vec();
    let read: Vec<_> = asked
        .iter()
        .filter(|l| l.contains("format=metadata"))
        .collect();
    assert!(read[0].contains("messages/old"), "{}", read[0]);
    assert_eq!(read.len(), 101);
    assert_eq!(addresses(&senders), [BANK, "notice@pay.example"]);
}

#[test]
fn statement_mails_come_oldest_first_25_at_a_time() {
    let mut all: Vec<Message> = (1..=27)
        .map(|n| statement(&format!("m{n}"), BANK, n * 10))
        .collect();
    let mut no_file = statement("nofile", BANK, 5);
    no_file.files.clear();
    all.push(no_file);
    all.push(statement("card", CARD, 4));
    let rig = Rig::connected(all);
    rig.search.page.store(10, Ordering::SeqCst);

    let (mails, more) = rig.mails(&[BANK], 0, &[]);
    assert!(more);
    assert_eq!(mails.len(), 25);
    assert_eq!(
        mails[0],
        json!({"id": "m27", "sender": BANK, "subject": "Your account statement",
            "at": NOW - 270 * 86_400,
            "files": [{"part": "2", "name": "statement.pdf", "size": PDF.len()}]})
    );
    assert_eq!(mails[24]["id"], "m3");

    let done: Vec<&str> = ids(&mails);
    let (rest, more) = rig.mails(&[BANK], 0, &done);
    assert_eq!((ids(&rest), more), (vec!["m2", "m1"], false));

    // Only from a moment on, that moment counted.
    let (since, more) = rig.mails(&[BANK], NOW - 20 * 86_400, &[]);
    assert_eq!((ids(&since), more), (vec!["m2", "m1"], false));

    // Whole addresses, whatever their case; what is no address is not searched for.
    let (cards, _) = rig.mails(&["Statements@HarbourCard.example"], 0, &[]);
    assert_eq!(ids(&cards), ["card"]);
    let (none, more) = rig.mails(
        &["harbourcard.example", "a@b.example} {in:anywhere"],
        0,
        &[],
    );
    assert!(none.is_empty() && !more);
    let queries = rig.search.queries.lock().unwrap();
    assert!(
        queries.iter().all(|q| !q.contains("anywhere")),
        "{queries:?}"
    );
}

#[test]
fn a_file_is_handed_over_and_recorded_with_its_numbers_masked() {
    let mail =
        statement("b1", BANK, 24).header("Subject", "Statement for account 1234567788, November");
    let rig = Rig::connected(vec![mail]);
    assert!(rig.handed().is_empty());
    let answer = rig.file("b1", "2", &[BANK]);
    assert_eq!(
        answer,
        json!({"name": "statement.pdf", "data": STANDARD.encode(PDF)})
    );
    assert_eq!(
        rig.handed(),
        [format!("{BANK}: Statement for account ••• November")]
    );
    let kept = World::bytes_of(&rig.world.dir.path().join("data"), "activity.db");
    assert!(!kept.contains("1234567788") && !kept.contains("statement.pdf"));
    assert!(
        rig.world
            .google()
            .labels_of("b1")
            .contains(&"UNREAD".to_string())
    );
}

#[test]
fn only_statement_files_are_offered_by_name_and_kind_together() {
    let sheet = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    let big = vec![b'x'; 20 * 1024 * 1024 + 1];
    let mut mail = statement("b1", BANK, 24);
    mail.files = vec![
        file("2", "a.PDF", "application/octet-stream", PDF),
        file("3", "b.csv", "text/csv", b"date,amount\n"),
        file("4", "c.xlsx", sheet, b"PK\x03\x04"),
        file(
            "5",
            "d.xls",
            "application/vnd.ms-excel",
            b"\xd0\xcf\x11\xe0",
        ),
        file("6", "e.zip", "application/zip", b"PK\x03\x04"),
        file("7", "logo.png", "image/png", b"\x89PNG"),
        file("8", "f.pdf", "application/zip", PDF),
        file("9", "g.pdf.exe", "application/pdf", PDF),
        file("10", "h.exe", "application/octet-stream", b"MZ"),
        file("11", "big.pdf", "application/pdf", &big),
        file("12", "../../i\u{202e}.pdf", "application/pdf", PDF),
    ];
    let rig = Rig::connected(vec![mail]);
    let (mails, _) = rig.mails(&[BANK], 0, &[]);
    let names: Vec<_> = mails[0]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["part"].as_str().unwrap(), f["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        names,
        [
            ("2", "a.PDF"),
            ("3", "b.csv"),
            ("4", "c.xlsx"),
            ("5", "d.xls"),
            ("12", "i.pdf")
        ]
    );
    for part in ["2", "3", "4", "5", "12"] {
        assert_ne!(rig.file("b1", part, &[BANK])["data"], Value::Null, "{part}");
    }
    for part in ["6", "7", "8", "9", "10", "11"] {
        assert_eq!(
            rig.file("b1", part, &[BANK]),
            json!({"gone": true}),
            "{part}"
        );
    }
}

#[test]
fn a_file_that_is_not_what_it_says_is_not_handed_over() {
    let mut mail = statement("b1", BANK, 24);
    mail.files = vec![
        file("2", "a.pdf", "application/pdf", b"PK\x03\x04 a zip"),
        file("3", "b.csv", "text/csv", b"%PDF-1.4"),
        file("4", "c.xlsx", "application/octet-stream", b"MZ\x90\0"),
        file("5", "d.xls", "application/vnd.ms-excel", b"MZ\x90\0"),
        // Banks' own forms: a locked workbook, and a table of HTML named xls.
        file(
            "6",
            "e.xlsx",
            "application/octet-stream",
            b"\xd0\xcf\x11\xe0",
        ),
        file("7", "f.xls", "application/vnd.ms-excel", b"<table></table>"),
    ];
    let rig = Rig::connected(vec![mail]);
    for part in ["2", "3", "4", "5"] {
        assert_eq!(
            rig.file("b1", part, &[BANK]),
            json!({"gone": true}),
            "{part}"
        );
    }
    assert!(rig.handed().is_empty());
    for part in ["6", "7"] {
        assert_ne!(rig.file("b1", part, &[BANK])["data"], Value::Null, "{part}");
    }
}

/// A mail that arrives inside a mail, and one whose file comes with it: as Gmail gives them.
fn nested(id: &str) -> String {
    let pdf = URL_SAFE.encode(PDF);
    let headers = json!([
        {"name": "From", "value": BANK},
        {"name": "Subject", "value": "Your statement"},
        {"name": "Authentication-Results", "value": passed("harbourbank.example")},
    ]);
    let part = |id: &str, name: &str| {
        json!({"partId": id, "mimeType": "application/pdf", "filename": name,
            "body": {"size": PDF.len(), "data": pdf}})
    };
    json!({
        "id": id, "threadId": id, "labelIds": ["INBOX"],
        "internalDate": (NOW * 1000 - 1000).to_string(),
        "payload": {"mimeType": "multipart/mixed", "headers": headers, "parts": [
            {"partId": "0", "mimeType": "multipart/related", "filename": "",
                "parts": [part("0.1", "inside.pdf")]},
            {"partId": "1", "mimeType": "message/rfc822", "filename": "forwarded.eml",
                "parts": [part("1.0", "strangers.pdf")]},
        ]},
    })
    .to_string()
}

#[test]
fn files_of_a_mail_inside_a_mail_are_not_the_senders() {
    let rig = Rig::connected(vec![statement("n", BANK, 1)]);
    let give = || {
        rig.world.google().failures.push_back((
            "GET /gmail/v1/users/me/messages/n?format=full".into(),
            200,
            nested("n"),
        ));
    };
    give();
    let (mails, _) = rig.mails(&[BANK], 0, &[]);
    assert_eq!(
        mails[0]["files"],
        json!([{"part": "0.1", "name": "inside.pdf", "size": PDF.len()}])
    );
    give();
    assert_eq!(rig.file("n", "0.1", &[BANK])["data"], STANDARD.encode(PDF));
    give();
    assert_eq!(rig.file("n", "1.0", &[BANK]), json!({"gone": true}));
}

/// A statement from the bank with these `Authentication-Results`, the first on top.
fn claimed(id: &str, results: &[&str]) -> Message {
    let mut message = statement(id, BANK, 1);
    message
        .headers
        .retain(|(n, _)| n != "Authentication-Results");
    for result in results {
        message = message.and_header("Authentication-Results", result);
    }
    message
}

#[test]
#[allow(clippy::too_many_lines)] // One hostile case after another.
fn only_what_google_says_of_a_mail_is_believed() {
    let d = "harbourbank.example";
    let good = passed(d);
    let failed = format!("mx.google.com; spf=fail smtp.mailfrom=x@{d}; dmarc=fail header.from={d}");
    let mut all = vec![
        claimed("good", &[&good]),
        claimed(
            "dkim",
            &[&format!(
                "mx.google.com; dkim=pass header.i=@mail.{d} header.s=a"
            )],
        ),
        claimed(
            "dkim-d",
            &[&format!(
                "mx.google.com; dkim=pass header.d={d} header.i=@x.example"
            )],
        ),
        claimed(
            "dmarc",
            &[&format!("mx.google.com; dmarc=pass header.from={d}")],
        ),
        // As Google writes a value with a sign in it.
        claimed(
            "signs",
            &[&format!(
                "mx.google.com;\r\n       dkim=pass header.i=@{d} header.s=s1 header.b=\"Q/ab+c1=\";\r\n       \
                 spf=pass (google.com: domain of b+1-me=mail.example@{d} designates 192.0.2.1 as \
                 permitted sender) smtp.mailfrom=\"b+1-me=mail.example@{d}\";\r\n       \
                 dmarc=pass (p=REJECT sp=REJECT dis=NONE) header.from={d}"
            )],
        ),
    ];
    let cases: &[(&str, Vec<String>)] = &[
        ("none", vec![]),
        ("below", vec![failed.clone(), good.clone()]),
        (
            "theirs",
            vec![
                good.replace("mx.google.com", "mx.evil.example"),
                good.clone(),
            ],
        ),
        (
            "look",
            vec![good.replace("mx.google.com", "mx.google.com.evil.example")],
        ),
        (
            "other-dkim",
            vec!["mx.google.com; dkim=pass header.i=@evil.example".into()],
        ),
        (
            "other-dmarc",
            vec!["mx.google.com; dmarc=pass header.from=evil.example".into()],
        ),
        (
            "veto",
            vec![format!(
                "mx.google.com; dkim=pass header.i=@{d}; dmarc=fail header.from={d}"
            )],
        ),
        (
            "fail",
            vec![format!("mx.google.com; dkim=fail header.i=@{d}")],
        ),
        (
            "suffix",
            vec!["mx.google.com; dkim=pass header.i=@example".into()],
        ),
        // Words of the sender's inside a comment or a quoted address.
        (
            "comment",
            vec![format!(
                "mx.google.com; spf=pass (domain of a; dmarc=pass header.from={d} @evil.example) \
             smtp.mailfrom=a@evil.example"
            )],
        ),
        (
            "broken-out",
            vec![format!(
                "mx.google.com; spf=pass (domain of \"x) ; dmarc=pass header.from={d} (\"@evil.example \
             designates) smtp.mailfrom=a@evil.example"
            )],
        ),
        (
            "quoted",
            vec![format!(
                "mx.google.com; spf=pass smtp.mailfrom=\"a;dmarc=pass header.from={d}\"@evil.example"
            )],
        ),
        (
            "quoted-domain",
            vec![format!("mx.google.com; dmarc=pass header.from=\"{d}\"")],
        ),
        (
            "quote-left-open",
            vec![format!(
                "mx.google.com; dmarc=pass header.from={d} header.b=\"ab"
            )],
        ),
        (
            "quote-run-on",
            vec![format!(
                "mx.google.com; spf=pass smtp.mailfrom=\"a\"@evil.example; dmarc=pass header.from={d}"
            )],
        ),
        (
            "unclosed",
            vec![format!("mx.google.com; dmarc=pass header.from={d} (p=NONE")],
        ),
        (
            "twice",
            vec![format!(
                "mx.google.com; dmarc=pass header.from={d}; dmarc=none header.from={d}"
            )],
        ),
    ];
    for (id, results) in cases {
        let results: Vec<&str> = results.iter().map(String::as_str).collect();
        all.push(claimed(id, &results));
    }
    let rig = Rig::connected(all);
    let (mails, _) = rig.mails(&[BANK], 0, &[]);
    let mut got = ids(&mails);
    got.sort_unstable();
    assert_eq!(got, ["dkim", "dkim-d", "dmarc", "good", "signs"]);
    assert_eq!(rig.senders()[0]["mails"], 5);
    for (id, _) in cases {
        assert_eq!(rig.file(id, "2", &[BANK]), json!({"gone": true}), "{id}");
    }
    assert!(rig.handed().is_empty());
}

#[test]
fn each_bank_under_a_shared_ending_is_its_own() {
    let address = "estatement@harbour.bank.in";
    let theirs = |id: &str, domain: &str| {
        statement(id, address, 1).header(
            "Authentication-Results",
            &format!("mx.google.com; dkim=pass header.i=@{domain}"),
        )
    };
    let rig = Rig::connected(vec![
        theirs("own", "harbour.bank.in"),
        theirs("sub", "mail.harbour.bank.in"),
        theirs("other", "evil.bank.in"),
        theirs("ending", "bank.in"),
    ]);
    let (mails, _) = rig.mails(&[address], 0, &[]);
    let mut got = ids(&mails);
    got.sort_unstable();
    assert_eq!(got, ["own", "sub"]);
}

#[test]
fn a_from_that_could_mislead_is_refused() {
    let from = |id: &str, header: &str| statement(id, BANK, 1).header("From", header);
    let cases = [
        ("two", format!("{BANK}, x@evil.example")),
        (
            "two-named",
            format!("Bank <{BANK}>, Other <x@evil.example>"),
        ),
        ("brackets", format!("<x@evil.example> <{BANK}>")),
        ("group", format!("Bank: {BANK};")),
        ("unquoted", format!("x@evil.example, Bank <{BANK}>")),
        ("after", format!("Bank <{BANK}> x@evil.example")),
        (
            "lines",
            format!("Bank\r\nFrom: <{BANK}>\r\n <x@evil.example>"),
        ),
    ];
    let mut all: Vec<Message> = cases.iter().map(|(id, header)| from(id, header)).collect();
    all.push(statement("second", BANK, 1).and_header("From", "x@evil.example"));
    all.push(from(
        "fine",
        &format!("\"Harbour Bank, Retail\" <{}>", BANK.to_uppercase()),
    ));
    // Letters that look like others, spelled out or as they arrive: not for any approved.
    let odd = "estatement@h\u{430}rbourbank.example";
    let puny = "estatement@xn--hrbourbank-x2g.example";
    all.push(statement("odd", odd, 1));
    all.push(statement("puny", puny, 1));
    let rig = Rig::connected(all);
    let (mails, _) = rig.mails(&[BANK, odd, puny], 0, &[]);
    assert_eq!(ids(&mails), ["fine"]);
    let senders = rig.senders();
    assert_eq!(addresses(&senders), [BANK]);
    assert_eq!(senders[0]["name"], "Harbour Bank, Retail");
    for (id, _) in &cases {
        assert_eq!(rig.file(id, "2", &[BANK]), json!({"gone": true}), "{id}");
    }
}

#[test]
fn a_name_that_reads_like_an_address_is_not_shown() {
    for name in [
        "\"support@other.example\"",
        "\"statements @ harbourbank . example\"",
        "\"support\u{ff20}other.example\"",
        // "a@b.example" as an encoded word.
        "=?utf-8?B?YUBiLmV4YW1wbGU=?=",
        // "Bank <x>"
        "=?utf-8?B?QmFuayA8eD4=?=",
    ] {
        let mail = statement("b1", BANK, 1).header("From", &format!("{name} <{BANK}>"));
        let rig = Rig::connected(vec![mail]);
        let senders = rig.senders();
        assert_eq!(addresses(&senders), [BANK], "{name}");
        assert_eq!(senders[0]["name"], "", "{name}");
        assert_eq!(ids(&rig.mails(&[BANK], 0, &[]).0), ["b1"], "{name}");
    }
}

#[test]
fn a_subject_cannot_break_a_line() {
    let mail =
        statement("b1", BANK, 1).header("Subject", "Your statement\r\nBcc: x@evil.example\u{7}");
    let rig = Rig::connected(vec![mail]);
    let subject = "Your statement  Bcc: x@evil.example";
    assert_eq!(rig.senders()[0]["subject"], subject);
    assert_eq!(rig.mails(&[BANK], 0, &[]).0[0]["subject"], subject);
    rig.file("b1", "2", &[BANK]);
    assert!(!rig.handed()[0].contains(['\r', '\n']));
}

/// Read once, such a mail is named, so that it is not read at every ask.
#[test]
fn what_can_never_be_offered_is_named_as_passed_over() {
    let mut odd = statement("odd", BANK, 3);
    odd.files = vec![file("2", "statement.pdf", "image/png", PDF)];
    let failed = "mx.google.com; dmarc=fail header.from=harbourbank.example";
    let mut forged = statement("forged", BANK, 2);
    forged.headers.retain(|h| h.0 != "Authentication-Results");
    let rig = Rig::connected(vec![
        statement("good", BANK, 1),
        odd,
        forged.header("Authentication-Results", failed),
    ]);
    let input = json!({"ask": "mails", "senders": [BANK], "since": 0, "skip": []});
    let answer = rig.ask(input).unwrap();
    assert_eq!(ids(answer["mails"].as_array().unwrap()), ["good"]);
    assert_eq!(answer["passed_over"], json!(["odd", "forged"]));
    // Left out for the moment asked about, which can change: not named.
    let input = json!({"ask": "mails", "senders": [BANK], "since": NOW, "skip": []});
    assert_eq!(rig.ask(input).unwrap()["passed_over"], json!([]));
}

/// The fault of one file is told from a fault of the whole mailbox.
#[test]
fn a_file_google_will_not_give_is_that_mails_fault() {
    let rig = Rig::connected(vec![statement("b1", BANK, 1)]);
    // Asked again with the id the file has by then, and refused again.
    for _ in 0..2 {
        rig.world.google().failures.push_back((
            "/attachments/".into(),
            400,
            r#"{"error": {"code": 400}}"#.into(),
        ));
    }
    let input = json!({"ask": "file", "id": "b1", "part": "2", "senders": [BANK]});
    assert_eq!(rig.ask(input).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn a_file_is_checked_all_over_again() {
    let mut zip = statement("zip", BANK, 1);
    zip.files = vec![file("2", "a.zip", "application/zip", b"PK\x03\x04")];
    let rig = Rig::connected(vec![
        statement("b1", BANK, 1),
        statement("news", BANK, 1).header("Subject", "News from your bank"),
        statement("trash", BANK, 1).labels(&["TRASH"]),
        statement("spam", BANK, 1).labels(&["SPAM"]),
        statement("sent", BANK, 1).labels(&["SENT"]),
        zip,
    ]);
    let gone = json!({"gone": true});
    assert_eq!(rig.file("b1", "2", &[CARD]), gone);
    assert_eq!(rig.file("b1", "2", &[]), gone);
    assert_eq!(rig.file("b1", "3", &[BANK]), gone);
    assert_eq!(rig.file("b1", "0", &[BANK]), gone);
    for id in ["news", "trash", "spam", "sent", "zip", "nothing"] {
        assert_eq!(rig.file(id, "2", &[BANK]), gone, "{id}");
    }
    let before = rig.world.google().log.len();
    for (id, part) in [
        ("", "2"),
        ("..", "2"),
        ("b1/attachments/x", "2"),
        ("b1?q=1", "2"),
        ("b1", "2/.."),
        ("b1", "a"),
    ] {
        assert_eq!(rig.file(id, part, &[BANK]), gone, "{id} {part}");
    }
    let asked: Vec<_> = rig.world.google().log[before..].to_vec();
    assert!(asked.iter().all(|l| !l.contains("/messages/")), "{asked:?}");
    assert!(rig.handed().is_empty());
    for input in [
        json!({"ask": "all"}),
        json!({}),
        json!({"ask": "file", "id": 1}),
    ] {
        assert!(rig.ask(input.clone()).is_err(), "{input}");
    }
}

#[test]
fn a_statement_that_comes_is_told_of_once_and_no_other_mail_is() {
    let rig = Rig::connected(vec![statement("old", BANK, 3)]);
    let pass = |seconds| rig.later.fetch_add(seconds, Ordering::SeqCst);
    let calm = || std::thread::sleep(Duration::from_millis(400));
    let told = || rig.told.load(Ordering::SeqCst);
    let arrives = |message: Message| {
        let subject = message
            .headers
            .iter()
            .find(|h| h.0 == "Subject")
            .unwrap()
            .1
            .clone();
        rig.world.google.lock().unwrap().add(message);
        rig.world.check_until(|| {
            let held = World::bytes_of(rig.world.dir.path(), "mail.db");
            held.contains(&subject).then_some(())
        });
        calm();
    };
    // The first load may be told of too.
    pass(120);
    calm();
    let before = told();

    let mut bare = statement("bare", BANK, 0);
    bare.files.clear();
    arrives(bare.header("Subject", "Your statement as a link"));
    let mut other = statement("other", BANK, 0).header("Subject", "An offer for you");
    other.files = vec![file("2", "offer.pdf", "application/pdf", PDF)];
    arrives(other);
    let mut junk = statement("junk", BANK, 0).header("Subject", "Junk statement");
    junk.labels = vec!["SPAM".into()];
    // Mail holds no spam, so there is nothing to wait for.
    rig.world.google.lock().unwrap().add(junk);
    rig.world.act("check_now", Value::Null);
    calm();
    pass(120);
    calm();
    assert_eq!(told(), before);

    arrives(statement("new", BANK, 0).header("Subject", "December statement"));
    assert_eq!(told(), before, "Gmail's search may not find it yet");
    pass(60);
    until(|| (told() == before + 1).then_some(()));
    // Read or looked at again, it is no new one.
    rig.world.google.lock().unwrap().touch("t-new");
    rig.world.act("check_now", Value::Null);
    calm();
    pass(120);
    calm();
    assert_eq!(told(), before + 1);
}

#[test]
fn what_sorting_put_with_the_statements_counts_too() {
    let mail = statement("s1", BANK, 40).header("Subject", "November at Harbour");
    let rig = Rig::connected(vec![mail, statement("b1", BANK, 1)]);
    assert_eq!(rig.senders()[0]["mails"], 1);
    assert_eq!(ids(&rig.mails(&[BANK], 0, &[]).0), ["b1"]);
    assert_eq!(rig.file("s1", "2", &[BANK]), json!({"gone": true}));

    let db = rusqlite::Connection::open(rig.world.module_dir().join("record.db")).unwrap();
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO record (address, thread, sender, at, section, mail) \
         VALUES (?1, 't-s1', ?2, ?3, 'banking/statements', 's1')",
        rusqlite::params![ME, BANK, NOW - 40 * 86_400],
    )
    .unwrap();
    let senders = rig.senders();
    assert_eq!(senders[0]["mails"], 2);
    assert_eq!(senders[0]["without_file"], 0);
    assert_eq!(ids(&rig.mails(&[BANK], 0, &[]).0), ["s1", "b1"]);
    assert_eq!(ids(&rig.mails(&[BANK], 0, &["s1"]).0), ["b1"]);
    assert_eq!(ids(&rig.mails(&[BANK], NOW - 39 * 86_400, &[]).0), ["b1"]);
    assert_ne!(rig.file("s1", "2", &[BANK])["data"], Value::Null);
}

#[test]
fn without_an_account_an_api_or_a_network_it_says_why() {
    let mut rig = Rig::new(vec![statement("b1", BANK, 1)]);
    rig.start(false);
    let error = rig.ask(json!({"ask": "senders"})).unwrap_err();
    assert_eq!(error.code, ErrorCode::Prerequisite);
    assert_eq!(error.message, "No Google account is connected in Mail.");

    rig.world.connect();
    rig.world.ready();
    let fail = |status, body: &str, times| {
        for _ in 0..times {
            rig.world.google().failures.push_back((
                "GET /gmail/v1/users/me/messages?maxResults".into(),
                status,
                body.into(),
            ));
        }
    };
    fail(403, "accessNotConfigured GOOGLE-WORDS", 1);
    let error = rig.ask(json!({"ask": "senders"})).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(
        error.message.starts_with("The Gmail API is off"),
        "{}",
        error.message
    );
    // A passing fault is tried again, a lasting one said.
    fail(503, "GOOGLE-WORDS", 1);
    assert_eq!(rig.senders().len(), 1);
    fail(503, "GOOGLE-WORDS", 4);
    let error = rig.ask(json!({"ask": "senders"})).unwrap_err();
    assert_eq!(error.message, "Google is busy.");
}

#[test]
fn told_to_slow_down_it_waits_and_goes_on() {
    let mut rig = Rig::new(vec![statement("b1", BANK, 1)]);
    rig.world.pace.minute = Duration::from_millis(800);
    rig.start(false);
    rig.world.connect();
    rig.world.ready();
    rig.world.google().failures.push_back((
        "GET /gmail/v1/users/me/messages/b1".into(),
        429,
        String::new(),
    ));
    let before = std::time::Instant::now();
    assert_eq!(rig.senders()[0]["mails"], 1);
    assert!(before.elapsed() >= Duration::from_millis(700));
}

#[test]
fn out_of_time_it_answers_with_what_it_has_looked_at() {
    let mails = (1..=20)
        .map(|n| statement(&format!("m{n}"), BANK, n))
        .collect();
    let mut rig = Rig::new(mails);
    // An ask may take four of these minutes at the first look, two after it.
    rig.world.pace.minute = Duration::from_millis(250);
    rig.start(false);
    rig.world.connect();
    rig.world.ready();
    rig.world.google().slow = Some((
        "GET /gmail/v1/users/me/messages/".into(),
        Duration::from_millis(150),
    ));
    let answer = rig.ask(json!({"ask": "senders"})).unwrap();
    assert_eq!(answer["partial"], true, "time ran out");
    assert_eq!(answer["late"], true);
    let senders = &answer["senders"];
    let looked = senders[0]["mails"].as_u64().unwrap();
    assert!((1..20).contains(&looked), "{looked}");
    // The newest were looked at, and nothing is said of the rest.
    assert_eq!(senders[0]["to"], "2026-12-25");
    let (mails, more) = rig.mails(&[BANK], 0, &[]);
    assert!(more && !mails.is_empty() && mails.len() < 20);
    assert_eq!(mails[0]["id"], "m20");

    // Nothing looked at is no answer, rather than none found.
    rig.world.google().slow = Some((
        "GET /gmail/v1/users/me/messages".into(),
        Duration::from_millis(1100),
    ));
    let error = rig.ask(json!({"ask": "senders"})).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
}

/// They share Gmail's allowance, so the search would leave a check no room.
#[test]
fn a_search_steps_aside_while_mails_are_asked_for_and_then_goes_on() {
    let rig = Rig::connected(vec![
        statement("b1", BANK, 1),
        statement("b2", BANK, 30),
        statement("c1", CARD, 2),
    ]);
    let undisturbed = rig.ask(json!({"ask": "senders"})).unwrap();
    let before = rig.headed();

    // The search is under way, at its first mail, when mails are asked for.
    let first = rig.hold("messages/b1?format=metadata");
    let search = rig.asking(json!({"ask": "senders"})).unwrap();
    first.arrived();
    let read = rig.hold("messages/b2?format=full");
    let mails = rig
        .asking(json!({"ask": "mails", "senders": [BANK]}))
        .unwrap();
    read.arrived();
    first.release();

    // Nothing shows that it waits but that nothing happens.
    assert!(search.recv_timeout(Duration::from_millis(500)).is_err());
    assert_eq!(rig.headed() - before, 1, "no mail after the one under way");

    read.release();
    let mails = mails.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(
        ids(mails.unwrap()["mails"].as_array().unwrap()),
        ["b2", "b1"]
    );
    let answer = search.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(answer.unwrap(), undisturbed);
    assert_eq!(rig.headed() - before, 3);
}

#[test]
fn a_search_goes_on_when_the_mails_ask_it_waited_for_fails() {
    let rig = Rig::connected(vec![statement("b1", BANK, 1), statement("b2", BANK, 30)]);
    let undisturbed = rig.ask(json!({"ask": "senders"})).unwrap();

    let first = rig.hold("messages/b1?format=metadata");
    let search = rig.asking(json!({"ask": "senders"})).unwrap();
    first.arrived();
    let read = rig.hold("messages/b2?format=full");
    let mails = rig
        .asking(json!({"ask": "mails", "senders": [BANK]}))
        .unwrap();
    read.arrived();
    first.release();
    assert!(search.recv_timeout(Duration::from_millis(500)).is_err());

    rig.world.google().failures.push_back((
        "messages/b2?format=full".into(),
        403,
        "accessNotConfigured".into(),
    ));
    read.release();
    let mails = mails.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(mails.unwrap_err().code, ErrorCode::Io);
    let answer = search.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(answer.unwrap(), undisturbed);
}

#[test]
fn a_search_whose_time_runs_out_while_it_waits_says_late() {
    let mut rig = Rig::new(vec![statement("b1", BANK, 1), statement("b2", BANK, 30)]);
    // The first look may then take four seconds.
    rig.world.pace.minute = Duration::from_millis(500);
    rig.start(false);
    rig.world.connect();
    rig.world.ready();

    let first = rig.hold("messages/b1?format=metadata");
    let search = rig.asking(json!({"ask": "senders"})).unwrap();
    first.arrived();
    let read = rig.hold("messages/b2?format=full");
    let mails = rig
        .asking(json!({"ask": "mails", "senders": [BANK]}))
        .unwrap();
    read.arrived();
    first.release();

    // The mails ask is still held: only its time ends the search.
    let answer = search.recv_timeout(Duration::from_secs(20)).unwrap();
    let answer = answer.unwrap();
    assert_eq!(answer["late"], true);
    assert_eq!(answer["partial"], true);
    read.release();
    mails
        .recv_timeout(Duration::from_secs(20))
        .unwrap()
        .unwrap();
}

#[cfg(feature = "invented")]
#[test]
fn the_invented_mailbox_has_statements_that_agree_with_the_sandbox() {
    let mut rig = Rig::new(Vec::new());
    rig.start(true);
    rig.world.ready();
    let senders = rig.senders();
    let said: Vec<_> = senders
        .iter()
        .map(|s| {
            (
                s["address"].as_str().unwrap(),
                s["mails"].as_u64().unwrap(),
                s["without_file"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (BANK, 6, 0),
            (CARD, 3, 0),
            ("billing@talkwave.example", 1, 1),
            ("news@brightfold.example", 1, 1),
        ]
    );
    assert_eq!(
        (&senders[0]["from"], &senders[0]["to"]),
        (&json!("2026-07-02"), &json!("2026-12-02"))
    );
    let (mails, more) = rig.mails(&[BANK, CARD, "estatement@harb0urbank.example"], 0, &[]);
    assert_eq!((mails.len(), more), (9, false));
    let names: Vec<_> = mails
        .iter()
        .map(|m| m["files"][0]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[0], "harbour-bank-2026-06.pdf");
    assert_eq!(names.iter().filter(|n| n.contains("locked")).count(), 3);
    let mut contents = BTreeSet::new();
    for mail in &mails {
        let answer = rig.file(
            mail["id"].as_str().unwrap(),
            mail["files"][0]["part"].as_str().unwrap(),
            &[BANK, CARD],
        );
        contents.insert(answer["data"].as_str().unwrap().to_string());
    }
    assert_eq!(contents.len(), 9);
    assert_eq!(rig.handed().len(), 9);
}
