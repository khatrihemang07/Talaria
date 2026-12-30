//! Resume through the API, on an engine whose AI answers what a test says, by purpose.
// Test helpers may stop the test on the spot.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::needless_pass_by_value
)]
#![allow(missing_docs, clippy::new_without_default)]

mod activity;
mod found;
mod limits;
mod offer;
mod pages;
mod pitch;
mod readings;
mod repo;
mod rewrite;
mod telling;
mod truth;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talaria_core::{
    AiAnswer, AiFound, AiRequest, AiRunner, AiStop, AiTarget, AiUsage, AppError, Caller, Device,
    Engine, ErrorCode, Module, Now, Platform, api,
};
use talaria_resume::{Clock, Resume, Setup};

/// Saturday 26 December 2026, 10:20, on a clock without a time zone.
pub const NOW: i64 = 1_798_280_400;

fn local(seconds: i64) -> String {
    // Only the days around the sample day are needed.
    let start = 1_798_243_200 - 25 * 86_400;
    let since = seconds - start;
    format!(
        "2026-12-{:02}T{:02}:{:02}",
        since.div_euclid(86_400) + 1,
        since.rem_euclid(86_400) / 3600,
        since.rem_euclid(3600) / 60
    )
}

type Answer = Arc<dyn Fn(&AiRequest) -> Result<Value, AppError> + Send + Sync>;

/// An AI that answers by purpose and keeps what it was asked.
#[derive(Default)]
pub struct Ai {
    answers: Mutex<HashMap<&'static str, Answer>>,
    held: Mutex<HashMap<&'static str, Arc<AtomicBool>>>,
    pub asked: Mutex<Vec<AiRequest>>,
    /// What each answer says it cost, where a test says so.
    pub usd: Mutex<Option<f64>>,
}

impl Ai {
    pub fn on(
        &self,
        purpose: &'static str,
        answer: impl Fn(&AiRequest) -> Result<Value, AppError> + Send + Sync + 'static,
    ) {
        self.answers
            .lock()
            .unwrap()
            .insert(purpose, Arc::new(answer));
    }

    pub fn answer(&self, purpose: &'static str, value: Value) {
        self.on(purpose, move |_| Ok(value.clone()));
    }

    /// Answers of this purpose wait until the returned flag is set.
    pub fn hold(&self, purpose: &'static str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.held.lock().unwrap().insert(purpose, flag.clone());
        flag
    }

    pub fn requests(&self, purpose: &str) -> Vec<AiRequest> {
        let asked = self.asked.lock().unwrap();
        asked
            .iter()
            .filter(|r| r.purpose == purpose)
            .cloned()
            .collect()
    }
}

/// What a prompt holds between marks.
pub fn marked(request: &AiRequest, mark: &str) -> Option<String> {
    let (_, rest) = request.prompt.split_once(&format!("<{mark}>\n"))?;
    Some(rest.split_once(&format!("\n</{mark}>"))?.0.to_string())
}

pub fn read(request: &AiRequest, mark: &str) -> Value {
    serde_json::from_str(&marked(request, mark).unwrap_or_else(|| "null".into())).unwrap()
}

impl AiRunner for Ai {
    fn tools(&self) -> bool {
        true
    }
    fn found(&self) -> Vec<AiFound> {
        Vec::new()
    }
    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        Ok(target.clone())
    }
    fn models(&self, _: &str, _: Option<&str>) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }
    fn has_key(&self, _: &str) -> bool {
        false
    }
    fn key(&self, _: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    fn set_key(&self, _: &str, _: Option<&str>) -> Result<(), AppError> {
        Ok(())
    }
    fn run(
        &self,
        _: &str,
        _: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.asked.lock().unwrap().push(request.clone());
        let held = self.held.lock().unwrap().get(request.purpose).cloned();
        while held.as_ref().is_some_and(|h| !h.load(Ordering::SeqCst)) {
            if stop.stopped() {
                return Err(AppError::new(ErrorCode::Ai, "The request was stopped."));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let answer = self.answers.lock().unwrap().get(request.purpose).cloned();
        let value = match answer {
            Some(answer) => answer(request)?,
            None => usual(request),
        };
        Ok(AiAnswer {
            text: value.to_string(),
            value: Some(value),
            usage: self.usd.lock().unwrap().map(|usd| AiUsage {
                usd: Some(usd),
                ..AiUsage::default()
            }),
            ..AiAnswer::default()
        })
    }
}

/// A telling's answer with nothing in it.
pub fn nothing() -> Value {
    json!({"entries": [], "highlights": [], "skills": [], "outdated": []})
}

pub fn entry(id: &str, kind: &str, name: &str) -> Value {
    json!({"id": id, "kind": kind, "name": name, "role": "", "place": "", "start": null,
        "end": null, "current": false, "link": ""})
}

pub fn highlight(entry: &str, title: &str, did: &str, with: &[&str], result: &str) -> Value {
    json!({"id": null, "entry": entry, "title": title, "before": "", "did": did, "with": with,
        "result": result, "details": [], "reads_as": did, "question": null, "estimate": null})
}

pub fn wants(list: &[(&str, bool)]) -> Value {
    let wants: Vec<Value> = list
        .iter()
        .map(|(word, named)| json!({"text": word, "must": true, "word": word, "named": named}))
        .collect();
    json!({"company": "Maplewood", "title": "Backend Engineer",
        "does": "Sells garden tools", "problem": "Keep imports running", "wants": wants})
}

pub fn said(text: &str, names: &[&str]) -> Value {
    json!({"text": text, "names": names})
}

pub fn row(label: &str, names: &[&str]) -> Value {
    json!({"label": label, "label_names": [], "names": names})
}

pub fn edit(line: &Value, text: Option<&str>, names: &[&str]) -> Value {
    json!({"line": line, "highlight": null, "text": text, "names": names})
}

pub fn edits(edits: Vec<Value>) -> Value {
    json!({"edits": edits, "stretched": [], "missing": []})
}

/// One point of a pitch, resting on these highlights.
pub fn point(highlights: &[&Value], order: usize) -> Value {
    json!({"point": "What was done", "highlights": highlights, "want": null, "order": order})
}

/// A pitch of these points under each entry.
pub fn outlined(entries: Vec<(&Value, Vec<Value>)>) -> Value {
    let outline: Vec<Value> = entries
        .into_iter()
        .map(|(entry, points)| json!({"entry": entry, "points": points}))
        .collect();
    json!({"reasons": ["Has done it before"], "outline": outline, "left_out": "Nothing."})
}

/// A point for each highlight, in the order of the record.
pub fn pitch(request: &AiRequest) -> Value {
    let record = read(request, "record");
    let mut order = 0;
    let entries = record.as_array().unwrap().iter().map(|e| {
        let points = e["highlights"].as_array().unwrap().iter().map(|h| {
            order += 1;
            point(&[&h["id"]], order)
        });
        (&e["id"], points.collect())
    });
    outlined(entries.collect())
}

/// A page with a line for each point, in the words of its first highlight.
pub fn draft(request: &AiRequest) -> Value {
    let outline = read(request, "outline");
    let lines: Vec<Value> = outline
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let did = p["highlights"][0]["did"].as_str().unwrap();
            json!({"id": p["id"], "text": did, "short": did, "names": []})
        })
        .collect();
    json!({"headline": said("Software Engineer", &[]),
        "summary": said("Builds services that hold up.", &[]),
        "skills": [], "tech": [], "lines": lines, "stretched": [], "wants": [], "gaps": []})
}

/// A rewrite that changes nothing but these lines.
pub fn rewritten(lines: Vec<Value>) -> Value {
    json!({"headline": said("", &[]), "summary": said("", &[]), "skills": [], "tech": [],
        "stretched": [], "lines": lines})
}

/// A line as a rewrite gives it, the same long and short.
pub fn again(id: &str, text: &str, names: &[&str]) -> Value {
    json!({"id": id, "text": text, "short": text, "names": names})
}

/// What someone new makes of a page: nothing to fault.
pub fn cold(missing: &[&str]) -> Value {
    json!({"call": true, "why": "Has done it", "lines": [], "same": [], "missing": missing})
}

/// A check that bears out all but these claims, each a line's id and words of it.
pub fn truth(unsupported: &[(&str, &str)]) -> Value {
    let claims: Vec<Value> = unsupported
        .iter()
        .map(|(id, words)| json!({"id": id, "words": words}))
        .collect();
    json!({ "unsupported": claims })
}

/// Whether a reading is the one by someone new, who is given the page.
pub fn is_cold(request: &AiRequest) -> bool {
    marked(request, "page").is_some()
}

fn usual(request: &AiRequest) -> Value {
    match request.purpose {
        "wants" => wants(&[("Go", true), ("Reliability", false), ("Ownership", false)]),
        "pitch" => pitch(request),
        "write" => draft(request),
        "judge" if is_cold(request) => cold(&[]),
        "judge" => truth(&[]),
        "change" => edits(vec![]),
        // Nothing is rewritten, unless a test says so.
        "fill" => rewritten(vec![]),
        _ => nothing(),
    }
}

pub struct World {
    pub dir: tempfile::TempDir,
    pub ai: Arc<Ai>,
    pub now: Arc<AtomicI64>,
    engine: Option<Engine>,
    others: fn() -> Vec<Box<dyn Module>>,
    /// How long the offer may take to tailor, and in all.
    hurry: Option<(Duration, Duration)>,
}

pub fn open(
    data: &Path,
    home: PathBuf,
    ai: Arc<Ai>,
    now: Arc<AtomicI64>,
    others: Vec<Box<dyn Module>>,
    hurry: Option<(Duration, Duration)>,
) -> Engine {
    let device = Device {
        version: "0".into(),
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
    let clock = Clock {
        now: Arc::new(move || now.load(Ordering::SeqCst)),
        local: Arc::new(local),
    };
    let setup = Setup::real(
        clock,
        Arc::new(|path: &Path| {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(text.replacen("%PDF", "", 1))
        }),
    )
    .home(home);
    let setup = match hurry {
        Some((tailor, all)) => setup.offer_time(tailor, all),
        None => setup,
    };
    let mut modules: Vec<Box<dyn Module>> = vec![Box::new(Resume::new(setup))];
    modules.extend(others);
    Engine::with_ai(data, modules, device, ai).unwrap()
}

/// Looks again until there is something to see.
pub fn until<T>(mut look: impl FnMut() -> Option<T>) -> T {
    // Generous: drawing a long page is slow in a debug build on a busy machine.
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some(seen) = look() {
            return seen;
        }
        assert!(Instant::now() < end, "nothing happened");
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl World {
    /// Resume turned on, with no AI connection.
    pub fn without_ai() -> Self {
        Self::with(Vec::new)
    }

    pub fn hurried(others: fn() -> Vec<Box<dyn Module>>, tailor: Duration, all: Duration) -> Self {
        let mut world = Self::with(others);
        world.hurry = Some((tailor, all));
        world.restart();
        world
    }

    pub fn with(others: fn() -> Vec<Box<dyn Module>>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        let mut world = Self {
            dir,
            ai: Arc::default(),
            now: Arc::new(AtomicI64::new(NOW)),
            engine: None,
            others,
            hurry: None,
        };
        world.start();
        world.call(
            "module_set_enabled",
            json!({"id": "resume", "enabled": true}),
        );
        world
    }

    pub fn new() -> Self {
        let world = Self::without_ai();
        world.connect();
        world
    }

    pub fn connect(&self) {
        let draft = json!({"id": null, "name": "Claude", "key": null,
            "target": {"kind": "tool", "tool": "claude", "model": null, "token_file": null}});
        self.call("ai_connection_save", json!({"draft": draft}));
    }

    /// With a name and two highlights of two entries, made by hand.
    pub fn filled() -> Self {
        let world = Self::new();
        world.act(
            "about_save",
            json!({"name": "Sam Carter", "title": "Software Engineer", "place": "Pune",
                "email": "sam@example.com", "phone": "", "links": ["github.com/sam-example"]}),
        );
        let job = world.entry("job", "Maplewood", Some("2025-06"));
        world.add(
            &job,
            "Invoice import",
            "Rewrote the invoice import in Go, cutting it from 40 minutes to 6",
            &["Go", "Postgres"],
        );
        let project = world.entry("project", "Orchard", None);
        world.add(
            &project,
            "Search",
            "Built search over 2,000 recipes with C++",
            &["C++"],
        );
        world
    }

    pub fn start(&mut self) {
        let home = self.dir.path().join("home");
        self.engine = Some(open(
            self.dir.path(),
            home,
            self.ai.clone(),
            self.now.clone(),
            (self.others)(),
            self.hurry,
        ));
    }

    /// Quits or crashes, and starts again on the same data.
    pub fn restart(&mut self) {
        self.engine = None;
        self.start();
    }

    pub fn engine(&self) -> &Engine {
        self.engine.as_ref().unwrap()
    }

    pub fn try_call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        api::dispatch(self.engine(), &Caller::here(self.engine()), method, params)
    }

    pub fn call(&self, method: &str, params: Value) -> Value {
        self.try_call(method, params).unwrap()
    }

    pub fn try_act(&self, name: &str, input: Value) -> Result<Value, AppError> {
        self.call_act("resume", name, input)
    }

    pub fn call_act(&self, module: &str, name: &str, input: Value) -> Result<Value, AppError> {
        self.try_call(
            "module_act",
            json!({"module": module, "name": name, "input": input}),
        )
    }

    pub fn act(&self, name: &str, input: Value) -> Value {
        self.try_act(name, input).unwrap()
    }

    pub fn id_act(&self, name: &str, id: &str) -> Value {
        self.act(name, json!({"id": id}))
    }

    pub fn undo(&self, outcome: &Value) -> Value {
        self.call("undo", json!({"undo": outcome["undo"]}))
    }

    pub fn query(&self, name: &str, input: Value) -> Value {
        self.call(
            "module_query",
            json!({"module": "resume", "name": name, "input": input}),
        )
    }

    pub fn overview(&self) -> Value {
        self.query("overview", Value::Null)
    }

    pub fn entry(&self, kind: &str, name: &str, start: Option<&str>) -> String {
        let outcome = self.act(
            "entry_save",
            json!({"id": null, "kind": kind, "name": name, "role": "Engineer", "place": "",
                "start": start, "end": null, "current": start.is_some(), "link": "", "repo": null}),
        );
        assert_eq!(outcome["message"], "Saved.");
        let entries = self.overview()["entries"].clone();
        let found = entries
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name);
        found.unwrap()["id"].as_str().unwrap().to_string()
    }

    pub fn add(&self, entry: &str, title: &str, did: &str, with: &[&str]) -> String {
        self.act(
            "highlight_save",
            json!({"id": null, "entry": entry, "title": title, "before": "", "did": did,
                "with": with, "result": "", "details": []}),
        );
        let found = self.highlights(entry);
        let found = found.iter().find(|h| h["title"] == title).unwrap();
        found["id"].as_str().unwrap().to_string()
    }

    pub fn highlights(&self, entry: &str) -> Vec<Value> {
        let entry = self.query("entry", json!({"id": entry}));
        entry["highlights"].as_array().unwrap().clone()
    }

    pub fn tellings(&self) -> Vec<Value> {
        let all = self.query("tellings", json!({"entry": null, "before": null}));
        all["tellings"].as_array().unwrap().clone()
    }

    /// The last telling, once it is no longer being worked on.
    pub fn told(&self) -> Value {
        until(|| self.tellings().pop().filter(|t| t["state"] != "working"))
    }

    pub fn tell(&self, text: &str) -> (Value, Value) {
        let outcome = self.act(
            "tell",
            json!({"text": text, "entry": null, "highlight": null, "gap": null, "repo": null,
                "file": null}),
        );
        (outcome, self.told())
    }

    pub fn page(&self, id: &str) -> Value {
        self.query("page", json!({"id": id}))
    }

    /// The page once it is no longer being made.
    pub fn made(&self, id: &str) -> Value {
        until(|| Some(self.page(id)).filter(|p| p["state"] != "making"))
    }

    /// Makes the general resume of the first kind of role and returns it.
    pub fn general(&self) -> (String, Value) {
        let role = self.overview()["general"][0]["id"].clone();
        self.act("make", json!({"id": role}));
        let id = self.overview()["general"][0]["page"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let page = self.made(&id);
        (id, page)
    }

    pub fn tailor(&self, posting: &str) -> (String, Value) {
        self.act(
            "tailor",
            json!({"company": "", "title": "", "posting": posting}),
        );
        let id = self.overview()["tailored"][0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let page = self.made(&id);
        (id, page)
    }

    /// Every line's box on the first page, by the line's id.
    pub fn boxed(&self, id: &str) -> Vec<String> {
        let drawing = self.query("drawing", json!({"id": id}));
        let boxes = drawing["boxes"].as_array().unwrap();
        boxes
            .iter()
            .map(|b| b["line"].as_str().unwrap().to_string())
            .collect()
    }

    /// The PDF kept beside the database.
    pub fn kept_pdf(&self, id: &str) -> PathBuf {
        self.dir
            .path()
            .join("modules/resume/pages")
            .join(format!("{id}.pdf"))
    }

    /// Waits for a change asked in words to be written.
    pub fn changed(&self, id: &str) -> Value {
        until(|| Some(self.page(id)["change"].clone()).filter(|c| c["working"] == false))
    }

    pub fn activity(&self) -> Vec<Value> {
        let page = self.call("activity_page", json!({}));
        page["entries"].as_array().unwrap().clone()
    }

    /// Waits for an entry of this title.
    pub fn recorded(&self, title: &str) -> Value {
        until(|| self.activity().into_iter().find(|e| e["title"] == title))
    }
}

/// Every text of a page's lines.
pub fn lines(page: &Value) -> Vec<String> {
    page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .map(|l| l["text"].as_str().unwrap().to_string())
        .collect()
}
