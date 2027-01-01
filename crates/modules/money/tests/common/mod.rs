//! An engine with Transactions on an invented reader, asked only through the API.
//! A file's content is what the reader answers about it.
#![allow(dead_code)] // Each test file uses its part.
#![allow(clippy::unwrap_used, clippy::expect_used)]

pub mod cards;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::api::dispatch;
use talaria_core::{AiRunner, AppError, Caller, Device, Engine, Module, Now, Platform};
use talaria_money::{Ask, Clock, Money, Reader, Setup};

/// 26 December 2026, 10:20.
const NOW: i64 = 1_798_280_400;

#[derive(Default)]
pub struct Invented {
    pub set_ups: AtomicUsize,
    pub reads: AtomicUsize,
    /// How often a file that answers two ways was read.
    pub twice: AtomicUsize,
    /// Every read waits while this is set.
    pub hold: AtomicBool,
    /// The names of the files read, in order.
    pub names: Mutex<Vec<String>>,
    /// Setting up fails while this is set.
    pub broken: AtomicBool,
    /// A file beginning `WAIT` is held until this is set.
    pub open: AtomicBool,
    /// Which reader this is; empty says nothing about it.
    pub made_of: Mutex<String>,
    /// A better reader: the checks that failed now pass.
    pub mended: AtomicBool,
}

impl Reader for Invented {
    fn set_up(&self, _data: &Path, _stop: &AtomicBool) -> Result<(), String> {
        self.set_ups.fetch_add(1, Ordering::SeqCst);
        if self.broken.load(Ordering::SeqCst) {
            return Err("It needs the internet once.".into());
        }
        Ok(())
    }

    fn made_of(&self) -> String {
        self.made_of.lock().unwrap().clone()
    }

    fn read(&self, _data: &Path, asked: &Ask, stop: &AtomicBool) -> Result<Vec<u8>, String> {
        let &Ask {
            file,
            name,
            passwords,
            unlocked,
        } = asked;
        self.names.lock().unwrap().push(name.to_string());
        while self.hold.load(Ordering::SeqCst) && !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(5));
        }
        self.reads.fetch_add(1, Ordering::SeqCst);
        let mut text = fs::read_to_string(file).map_err(|e| e.to_string())?;
        if self.mended.load(Ordering::SeqCst) {
            text = text.replace("\"failed\"", "\"passed\"");
        }
        if text.starts_with("HANG") {
            for _ in 0..30 {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            return Err("Reading it took too long.".into());
        }
        // One answer the first time, the next one after, as a newer reader would give.
        if let Some(rest) = text.strip_prefix("TWICE\n") {
            let (first, second) = rest.split_once('\n').ok_or("broken")?;
            let again = self.twice.fetch_add(1, Ordering::SeqCst) > 0;
            return Ok(if again { second } else { first }.into());
        }
        if text.starts_with("CRASH") {
            return Err("The reader could not read it.".into());
        }
        assert!(!text.starts_with("PANIC"), "the reader panicked");
        if let Some(rest) = text.strip_prefix("WAIT\n") {
            while !self.open.load(Ordering::SeqCst) {
                if stop.load(Ordering::SeqCst) {
                    return Err("It was stopped.".into());
                }
                thread::sleep(Duration::from_millis(5));
            }
            return Ok(rest.into());
        }
        if let Some(rest) = text.strip_prefix("LOCKED ") {
            let (password, answer) = rest.split_once('\n').ok_or("broken")?;
            let Some(at) = passwords.iter().position(|p| p == password) else {
                return Ok(br#"{"version":2,"outcome":"locked"}"#.to_vec());
            };
            fs::write(unlocked, answer).map_err(|e| e.to_string())?;
            let mut answer: Value = serde_json::from_str(answer).map_err(|e| e.to_string())?;
            answer["unlocked_with"] = json!(at);
            return Ok(answer.to_string().into_bytes());
        }
        Ok(text.into_bytes())
    }
}

/// One row: date, text, rupees (below zero for money out), reference.
pub type Line<'a> = (&'a str, &'a str, i64, &'a str);

pub fn rows(lines: &[Line]) -> Vec<Value> {
    lines
        .iter()
        .map(|(date, text, rupees, reference)| {
            json!({
                "date": date,
                "description": text,
                "amount_paise": rupees.abs() * 100,
                "direction": if *rupees < 0 { "debit" } else { "credit" },
                "reference": if reference.is_empty() { Value::Null } else { json!(reference) },
            })
        })
        .collect()
}

pub fn section(
    issuer: &str,
    kind: &str,
    mask: &str,
    from: &str,
    to: &str,
    lines: &[Line],
) -> Value {
    json!({
        "account": {"issuer": issuer, "kind": kind, "mask": mask},
        "period": {"start": from, "end": to},
        "summary": {},
        "transactions": rows(lines),
        "checks": [{"name": "balance_chain", "outcome": "passed"}],
    })
}

pub fn answer(sections: Vec<Value>) -> String {
    json!({"version": 2, "outcome": "read", "kind": "statement", "statements": sections})
        .to_string()
}

/// A statement of Harbour Bank, the savings account most tests use.
pub fn harbour(from: &str, to: &str, lines: &[Line]) -> String {
    answer(vec![section(
        "Harbour Bank",
        "savings",
        "XXXXXXXX7788",
        from,
        to,
        lines,
    )])
}

pub fn payments_app(lines: &[Line]) -> String {
    exported(vec![label(None, lines)])
}

/// A payment app's export, with its sections.
pub fn exported(sections: Vec<Value>) -> String {
    json!({"version": 2, "outcome": "read", "kind": "payment_history", "statements": sections})
        .to_string()
}

/// What an export says of one account, under the label it prints for it.
pub fn label(mask: Option<&str>, lines: &[Line]) -> Value {
    json!({"account": {"mask": mask}, "transactions": rows(lines), "checks": []})
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let there = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &there);
        } else {
            fs::copy(entry.path(), there).unwrap();
        }
    }
}

pub struct World {
    pub dir: tempfile::TempDir,
    pub reader: Arc<Invented>,
    engine: Option<Engine>,
    uploads: AtomicUsize,
    /// Seconds the clock has been put forward.
    pub later: Arc<AtomicI64>,
    /// Another day than the usual one, where a test says so.
    day: Arc<Mutex<Option<String>>>,
    /// Makes the other modules there are beside Transactions.
    others: Box<dyn Fn() -> Vec<Box<dyn Module>>>,
    ai: Option<Arc<dyn AiRunner>>,
}

fn open(
    dir: &Path,
    reader: Arc<Invented>,
    later: Arc<AtomicI64>,
    day: Arc<Mutex<Option<String>>>,
    others: Vec<Box<dyn Module>>,
    ai: Option<Arc<dyn AiRunner>>,
) -> Engine {
    let clock = Clock {
        now: Arc::new(move || NOW + later.load(Ordering::SeqCst)),
        // Always the same day, but for a moment before it: that one's day, back into December.
        local: Arc::new(move |at| {
            if let Some(day) = day.lock().unwrap().as_ref() {
                return format!("{day}T10:20");
            }
            let back = ((NOW - at).max(0) + 86_399) / 86_400;
            format!("2026-12-{:02}T10:20", 26 - back.min(25))
        }),
    };
    let device = Device {
        version: "9.9.9".into(),
        sandbox: false,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let money = Money::new(Setup::with_reader(clock, reader));
    let mut modules: Vec<Box<dyn Module>> = vec![Box::new(money)];
    modules.extend(others);
    match ai {
        Some(ai) => Engine::with_ai(dir, modules, device, ai).unwrap(),
        None => Engine::new(dir, modules, device).unwrap(),
    }
}

impl World {
    pub fn new() -> Self {
        Self::beside("", Box::new(Vec::new))
    }

    /// With other modules beside it, and their settings.
    pub fn beside(settings: &str, others: Box<dyn Fn() -> Vec<Box<dyn Module>>>) -> Self {
        Self::build(settings, others, None)
    }

    /// With an AI the test answers.
    pub fn with_ai(ai: Arc<dyn AiRunner>) -> Self {
        Self::build("", Box::new(Vec::new), Some(ai))
    }

    fn build(
        settings: &str,
        others: Box<dyn Fn() -> Vec<Box<dyn Module>>>,
        ai: Option<Arc<dyn AiRunner>>,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("settings.toml"),
            format!("version = 1\n[money]\nenabled = true\n{settings}"),
        )
        .unwrap();
        let reader = Arc::new(Invented::default());
        let later = Arc::new(AtomicI64::new(0));
        let day = Arc::new(Mutex::new(None));
        let engine = open(
            dir.path(),
            reader.clone(),
            later.clone(),
            day.clone(),
            others(),
            ai.clone(),
        );
        Self {
            ai,
            dir,
            reader,
            engine: Some(engine),
            uploads: AtomicUsize::new(0),
            later,
            day,
            others,
        }
    }

    /// Makes what is kept as it was before a payment app's rows were transactions: its files
    /// counted with no account, and nothing of theirs held.
    pub fn as_before_app_payments(&mut self) {
        self.engine = None;
        let db = rusqlite::Connection::open(self.data().join("money.db")).unwrap();
        let things = |kind: &str| -> Vec<(String, Value)> {
            let mut all = db
                .prepare("SELECT id, data FROM thing WHERE kind = ?1")
                .unwrap();
            let rows = all.query_map([kind], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)));
            rows.unwrap()
                .map(Result::unwrap)
                .map(|(id, data)| (id, serde_json::from_str(&data).unwrap()))
                .collect()
        };
        let keep = |kind: &str, id: &str, data: &Value| {
            let sql = "UPDATE thing SET data = ?3 WHERE kind = ?1 AND id = ?2";
            db.execute(sql, [kind, id, &data.to_string()]).unwrap();
        };
        for (id, mut t) in things("transaction") {
            let printings = t["printings"].as_array_mut().unwrap();
            printings.retain(|p| p["app"] != true);
            if printings.is_empty() {
                db.execute(
                    "DELETE FROM thing WHERE kind = 'transaction' AND id = ?1",
                    [id],
                )
                .unwrap();
            } else {
                keep("transaction", &id, &t);
            }
        }
        for (id, mut s) in things("statement") {
            if s["answer"]["kind"] == "payment_history" {
                s["accounts"] = json!([]);
                if s["state"] == "account" {
                    s["state"] = json!("counted");
                }
                keep("statement", &id, &s);
            }
        }
        // Nor was there an account that only an app told of.
        let stated: Vec<Value> = things("statement")
            .into_iter()
            .filter(|(_, s)| s["answer"]["kind"] != "payment_history")
            .flat_map(|(_, s)| s["accounts"].as_array().cloned().unwrap_or_default())
            .collect();
        for (id, account) in things("account") {
            if !stated.contains(&account["id"]) {
                db.execute("DELETE FROM thing WHERE kind = 'account' AND id = ?1", [id])
                    .unwrap();
            }
        }
        db.execute("DELETE FROM meta WHERE key = 'payments_counted'", [])
            .unwrap();
    }

    /// Starts on a copy of the data `keep` left in a folder.
    pub fn on(kept: &Path) -> Self {
        let mut world = Self::new();
        world.engine = None;
        copy(kept, world.dir.path());
        world.restart();
        world
    }

    /// Quits and leaves a copy of the data in a folder.
    pub fn keep(mut self, folder: &Path) {
        self.engine = None;
        copy(self.dir.path(), folder);
    }

    /// From now on it is this day, such as `2027-01-01`.
    pub fn today(&mut self, day: &str) {
        *self.day.lock().unwrap() = Some(day.into());
    }

    pub fn engine(&self) -> &Engine {
        self.engine.as_ref().unwrap()
    }

    /// Quits and starts again, on the same data.
    pub fn restart(&mut self) {
        self.engine = None;
        let others = (self.others)();
        self.engine = Some(open(
            self.dir.path(),
            self.reader.clone(),
            self.later.clone(),
            self.day.clone(),
            others,
            self.ai.clone(),
        ));
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("modules").join("money")
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        let caller = Caller::here(self.engine());
        dispatch(self.engine(), &caller, method, params)
    }

    pub fn query(&self, name: &str, input: Value) -> Value {
        self.call(
            "module_query",
            json!({"module": "money", "name": name, "input": input}),
        )
        .unwrap_or_else(|e| panic!("{name}: {e} {:?}", e.details))
    }

    pub fn try_act(&self, name: &str, input: Value) -> Result<Value, AppError> {
        self.call(
            "module_act",
            json!({"module": "money", "name": name, "input": input}),
        )
    }

    pub fn act(&self, name: &str, input: Value) -> Value {
        self.try_act(name, input)
            .unwrap_or_else(|e| panic!("{name}: {e} {:?}", e.details))
    }

    pub fn undo(&self, outcome: &Value) -> Result<Value, AppError> {
        self.call("undo", json!({ "undo": outcome["undo"] }))
    }

    /// Sends a file in one part, without waiting for it to be read.
    pub fn send(&self, name: &str, content: &str) -> Result<Value, AppError> {
        let upload = self.uploads.fetch_add(1, Ordering::SeqCst);
        let parts: Vec<&[u8]> = content.as_bytes().chunks(500_000).collect();
        let mut last = Value::Null;
        for (n, part) in parts.iter().enumerate() {
            last = self.try_act(
                "add_file",
                json!({
                    "upload": format!("u{upload}"),
                    "name": name,
                    "part": n,
                    "parts": parts.len(),
                    "data": STANDARD.encode(part),
                }),
            )?;
        }
        Ok(last)
    }

    /// Adds a file and waits until it is dealt with.
    pub fn add(&self, name: &str, content: &str) {
        self.send(name, content).unwrap();
        self.settle();
    }

    pub fn settle(&self) {
        self.until("the queue to empty", || {
            let o = self.overview();
            o["reader"]["state"] == "ready"
                && o["reading"]["now"].is_null()
                && o["reading"]["waiting"] == 0
        });
    }

    #[allow(clippy::unused_self)] // Read as part of the world, like the rest.
    pub fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "waited too long for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn overview(&self) -> Value {
        self.query("overview", json!({}))
    }

    /// Analysis of one whole month.
    pub fn month(&self, month: &str) -> Value {
        let (year, number) = month.split_once('-').unwrap();
        let leap = year.parse::<u32>().unwrap() % 4 == 0;
        let days = match number {
            "02" if leap => 29,
            "02" => 28,
            "04" | "06" | "09" | "11" => 30,
            _ => 31,
        };
        let span = json!({"from": format!("{month}-01"), "to": format!("{month}-{days}")});
        self.query("analysis", json!({"kind": "custom", "span": span}))
    }

    pub fn list(&self, input: Value) -> Value {
        self.query("transactions", input)
    }

    /// Every row of the first page.
    pub fn rows(&self) -> Vec<Value> {
        self.list(json!({}))["days"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|d| d["rows"].as_array().unwrap().clone())
            .collect()
    }

    /// The row whose payee's name has `name` in it, whatever its case.
    pub fn row(&self, name: &str) -> Value {
        let name = name.to_lowercase();
        self.rows()
            .into_iter()
            .find(|r| {
                r["face"]["name"]
                    .as_str()
                    .unwrap()
                    .to_lowercase()
                    .contains(&name)
            })
            .unwrap_or_else(|| panic!("no row of {name}"))
    }

    pub fn stops(&self) -> Vec<Value> {
        self.overview()["stops"].as_array().unwrap().clone()
    }

    pub fn holdings(&self) -> Value {
        self.query("holdings", Value::Null)
    }

    pub fn activity(&self) -> Vec<Value> {
        self.call("activity_page", Value::Null).unwrap()["entries"]
            .as_array()
            .unwrap()
            .clone()
    }

    /// The newest entry with this title.
    pub fn entry(&self, title: &str) -> Value {
        self.activity()
            .into_iter()
            .find(|e| e["title"] == title)
            .unwrap_or_else(|| panic!("no entry {title}"))
    }

    /// Accepts every account of the one `account` stop, under the suggested names.
    pub fn accept(&self) -> Value {
        let id = self
            .stops()
            .into_iter()
            .find(|s| s["kind"] == "account")
            .expect("an account stop")["id"]
            .clone();
        let stop = self.query("stop", json!({ "id": id }));
        let accounts: Vec<Value> = stop["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| json!({"id": a["id"], "name": a["name"], "kind": a["kind"]}))
            .collect();
        self.act("accept_account", json!({"id": id, "accounts": accounts}))
    }

    /// Adds a file about accounts not here yet, and accepts them.
    pub fn first(&self, name: &str, content: &str) {
        self.add(name, content);
        self.accept();
    }
}

/// A section with the balances it prints: opening, closing and after each row, in rupees.
pub fn printed(
    mut section: Value,
    opening: Option<i64>,
    closing: Option<i64>,
    after: &[i64],
) -> Value {
    let paise = |r: i64| r * 100;
    section["summary"] = json!({
        "opening_paise": opening.map(paise),
        "closing_paise": closing.map(paise),
    });
    for (row, balance) in after.iter().enumerate() {
        section["transactions"][row]["balance_paise"] = json!(paise(*balance));
    }
    section
}
