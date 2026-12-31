//! AI connections, driven through `api::dispatch` and a made-up module's `ModuleContext`, with an
//! AI that the test answers by hand.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::unnecessary_box_returns)]

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{
    AiAccess, AiAnswer, AiBounds, AiFate, AiFound, AiReport, AiRequest, AiRunner, AiStop, AiTarget,
    AiTool, AiTrigger, AiUsage, AppError, Caller, Change, Device, Engine, ErrorCode, ItemRef,
    Manifest, Module, ModuleContext, Now, Platform, PrerequisiteDef, api,
};

const WAIT: Duration = Duration::from_secs(5);
const KEY: &str = "sk-invented-0000";
const ADDRESS: &str = "https://ai.example.com/v1";

enum Reply {
    Answer(&'static str),
    /// Answers or fails, having said this about the run.
    Said(Box<AiReport>, Option<ErrorCode>),
    Fail(&'static str),
    Panic,
}

struct Run {
    connection: String,
    target: AiTarget,
    request: AiRequest,
    reply: Sender<Reply>,
}

struct FakeAi {
    keys: Mutex<HashMap<String, String>>,
    started: Mutex<Sender<Run>>,
    refuse_keys: AtomicBool,
    /// Called once, just after a key is saved and before the settings are.
    on_key: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl AiRunner for FakeAi {
    fn tools(&self) -> bool {
        true
    }

    fn found(&self) -> Vec<AiFound> {
        vec![AiFound {
            tool: AiTool::Codex,
            signed_in: Some(true),
        }]
    }

    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        let mut target = target.clone();
        if let AiTarget::Endpoint { address, model } = &mut target {
            *address = address.trim().trim_end_matches('/').into();
            *model = model.trim().into();
            if !address.starts_with("https://") {
                return Err(AppError::validation("Use an https address."));
            }
            if model.is_empty() {
                return Err(AppError::validation("Enter a model."));
            }
        }
        Ok(target)
    }

    fn models(&self, address: &str, key: Option<&str>) -> Result<Vec<String>, AppError> {
        Ok(vec![address.into(), key.unwrap_or("no key").into()])
    }

    fn has_key(&self, connection: &str) -> bool {
        self.keys.lock().unwrap().contains_key(connection)
    }

    fn key(&self, connection: &str) -> Result<Option<String>, AppError> {
        Ok(self.keys.lock().unwrap().get(connection).cloned())
    }

    fn set_key(&self, connection: &str, key: Option<&str>) -> Result<(), AppError> {
        if self.refuse_keys.load(Ordering::SeqCst) {
            return Err(AppError::io("The key could not be saved.", "disk"));
        }
        let mut keys = self.keys.lock().unwrap();
        match key {
            Some(key) => keys.insert(connection.into(), key.into()),
            None => keys.remove(connection),
        };
        drop(keys);
        if let Some(then) = self.on_key.lock().unwrap().take() {
            then();
        }
        Ok(())
    }

    fn run(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.run_reporting(connection, target, request, stop, &mut AiReport::default())
    }

    fn run_reporting(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
        report: &mut AiReport,
    ) -> Result<AiAnswer, AppError> {
        let (reply, answer) = channel();
        let run = Run {
            connection: connection.into(),
            target: target.clone(),
            request: request.clone(),
            reply,
        };
        self.started.lock().unwrap().send(run).ok();
        loop {
            if stop.stopped() {
                return Err(AppError::new(ErrorCode::Ai, "Stopped."));
            }
            match answer.recv_timeout(Duration::from_millis(2)) {
                Ok(Reply::Answer(text)) => {
                    return Ok(AiAnswer {
                        record: None,
                        text: text.into(),
                        ..AiAnswer::default()
                    });
                }
                Ok(Reply::Said(said, failed)) => {
                    *report = *said;
                    return match failed {
                        Some(code) => Err(AppError::new(code, "It did not work.")),
                        None => Ok(AiAnswer {
                            text: "PRIVATE ANSWER".into(),
                            usage: report.usage.clone(),
                            ..AiAnswer::default()
                        }),
                    };
                }
                Ok(Reply::Fail(reason)) => return Err(AppError::new(ErrorCode::Ai, reason)),
                Ok(Reply::Panic) => panic!("the runner broke"),
                Err(_) => {}
            }
        }
    }
}

type Shared = Arc<Mutex<Option<ModuleContext>>>;
type Answer = Result<AiAnswer, AppError>;

struct Writer {
    id: &'static str,
    name: &'static str,
    needs_ai: bool,
    ctx: Shared,
    answers: Sender<Answer>,
}

impl Module for Writer {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: self.id,
            name: self.name,
            description: "A module for tests",
            prerequisites: self
                .needs_ai
                .then_some(PrerequisiteDef {
                    id: "ai_connection",
                    label: "An AI connection",
                })
                .into_iter()
                .collect(),
            settings: Vec::new(),
            contract: "",
            undo_survives_restart: false,
            ai_purposes: vec![
                talaria_core::AiPurpose {
                    id: "test",
                    label: "Tests",
                    light: false,
                },
                talaria_core::AiPurpose {
                    id: "sort",
                    label: "Sorting",
                    light: true,
                },
            ],
            quiet_acts: &[],
            offers: &[],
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

    fn query(&self, name: &str, _input: Value) -> Result<Value, AppError> {
        assert_ne!(name, "boom", "kaboom");
        Ok(json!(self.id))
    }

    /// Asks while the module's lock is held, as a real module would.
    fn act(&mut self, _name: &str, _input: Value) -> Result<Change, AppError> {
        let ctx = self.ctx.lock().unwrap().clone().unwrap();
        let answers = self.answers.clone();
        ctx.ai().ask(
            AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", "A reply."),
            {
                let ctx = ctx.clone();
                move |answer| {
                    ctx.changed();
                    answers.send(answer).ok();
                }
            },
        )?;
        Ok(Change {
            message: "Writing.".into(),
            undo: None,
            title: "Draft".into(),
            detail: String::new(),
            item: None,
        })
    }
}

struct World {
    dir: tempfile::TempDir,
    ai: Arc<FakeAi>,
    engine: Engine,
    runs: Receiver<Run>,
    writer: Shared,
    plain: Shared,
    answers: Receiver<Answer>,
    changes: Receiver<()>,
}

fn device(capabilities: &[&str]) -> Device {
    Device {
        version: "9.9.9".into(),
        sandbox: true,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: capabilities
            .iter()
            .map(|c| (*c).to_string())
            .collect::<BTreeSet<_>>(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    }
}

fn open_in(dir: tempfile::TempDir, ai: Option<Arc<FakeAi>>) -> World {
    let (started, runs) = channel();
    let ai = if let Some(ai) = ai {
        *ai.started.lock().unwrap() = started;
        ai
    } else {
        Arc::new(FakeAi {
            keys: Mutex::default(),
            started: Mutex::new(started),
            refuse_keys: AtomicBool::new(false),
            on_key: Mutex::default(),
        })
    };
    let (answered, answers) = channel();
    let writer = Shared::default();
    let plain = Shared::default();
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Writer {
            id: "writer",
            name: "Writer",
            needs_ai: true,
            ctx: writer.clone(),
            answers: answered.clone(),
        }),
        Box::new(Writer {
            id: "plain",
            name: "Plain",
            needs_ai: false,
            ctx: plain.clone(),
            answers: answered,
        }),
    ];
    let engine = Engine::with_ai(dir.path(), modules, device(&[]), ai.clone()).unwrap();
    let (notify, changes) = channel();
    engine.on_change(move |_| {
        notify.send(()).ok();
    });
    World {
        dir,
        ai,
        engine,
        runs,
        writer,
        plain,
        answers,
        changes,
    }
}

fn world() -> World {
    open_in(tempfile::tempdir().unwrap(), None)
}

impl World {
    fn restart(self) -> World {
        let World {
            dir, ai, engine, ..
        } = self;
        engine.shutdown();
        drop(engine);
        open_in(dir, Some(ai))
    }

    fn try_call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        api::dispatch(&self.engine, &Caller::here(&self.engine), method, params)
    }

    fn call(&self, method: &str, params: Value) -> Value {
        self.try_call(method, params).unwrap()
    }

    fn refuse(&self, method: &str, params: Value) -> AppError {
        self.try_call(method, params).unwrap_err()
    }

    fn view(&self) -> Value {
        self.call("ai_view", Value::Null)
    }

    fn save(&self, draft: Value) -> Value {
        self.call("ai_connection_save", json!({ "draft": draft }))
    }

    /// Adds an endpoint and returns its id.
    fn add(&self, name: &str) -> String {
        let view = self.save(draft(name, ADDRESS, Some(KEY)));
        view["connections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name.trim())
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .into()
    }

    fn settings_file(&self) -> String {
        fs::read_to_string(self.dir.path().join("settings.toml")).unwrap()
    }

    fn activity(&self) -> Vec<(String, String)> {
        self.call("activity_page", Value::Null)["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["title"].as_str().unwrap().into(),
                    e["detail"].as_str().unwrap().into(),
                )
            })
            .collect()
    }
}

fn draft(name: &str, address: &str, key: Option<&str>) -> Value {
    json!({
        "id": null,
        "name": name,
        "target": {"kind": "endpoint", "address": address, "model": "small"},
        "key": key,
    })
}

fn tool(name: &str, tool: &str, token_file: Option<&str>) -> Value {
    json!({
        "id": null,
        "name": name,
        "target": {"kind": "tool", "tool": tool, "model": null, "token_file": token_file},
        "key": null,
    })
}

fn edit(id: &str, mut draft: Value) -> Value {
    draft["id"] = json!(id);
    draft
}

fn entries(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
        .collect()
}

#[test]
fn connections_are_listed_in_order_and_the_first_is_the_default() {
    let w = world();
    assert_eq!(
        w.view(),
        json!({"tools": true, "connections": [], "modules": [
            {"module": "writer", "choice": {"use": "default"}},
            {"module": "plain", "choice": {"use": "default"}},
        ]})
    );
    let first = w.add("  Home server ");
    let view = w.save(tool("Codex", "codex", None));
    let connections = view["connections"].as_array().unwrap();
    assert_eq!(connections.len(), 2);
    assert_eq!(
        connections[0],
        json!({
            "id": first, "name": "Home server", "hasKey": true, "isDefault": true,
            "status": {"state": "untested"}, "lightModel": null,
            "target": {"kind": "endpoint", "address": ADDRESS, "model": "small"},
        })
    );
    assert_eq!(connections[1]["name"], "Codex");
    assert_eq!(connections[1]["isDefault"], false);
    assert_eq!(connections[1]["hasKey"], false);
    assert_ne!(connections[1]["id"], first);
    assert!(!view.to_string().contains(KEY));
    assert!(!w.settings_file().contains(KEY));
    assert_eq!(w.ai.keys.lock().unwrap()[&first], KEY);
}

#[test]
fn a_connection_needs_a_usable_name_and_target() {
    let w = world();
    w.add("Home server");
    let long = "x".repeat(61);
    for bad in [
        draft("   ", ADDRESS, None),
        draft(&long, ADDRESS, None),
        draft("HOME SERVER", ADDRESS, None),
        draft("Other", "http://ai.example.com", None),
        tool("Other", "codex", Some("/invented/token")),
    ] {
        let error = w.refuse("ai_connection_save", json!({ "draft": bad }));
        assert_eq!(error.code, ErrorCode::Validation, "{bad}");
    }
    let gone = edit("ai-nothing", draft("Other", ADDRESS, None));
    let error = w.refuse("ai_connection_save", json!({ "draft": gone }));
    assert_eq!(error.code, ErrorCode::NotFound);
    w.save(tool("Claude", "claude", Some("/invented/token")));
    w.save(draft(&"y".repeat(60), ADDRESS, None));
    assert_eq!(w.activity().len(), 3, "refusals leave no entry");
}

#[test]
fn a_saved_key_cannot_be_sent_to_another_address() {
    let w = world();
    let id = w.add("Home server");
    let moved = "https://elsewhere.example.com/v1";
    let error = w.refuse(
        "ai_connection_save",
        json!({"draft": edit(&id, draft("Home server", moved, None))}),
    );
    assert_eq!(
        error.message,
        "Enter the API key again, because the address changed."
    );
    assert_eq!(w.ai.keys.lock().unwrap()[&id], KEY);

    // The same address written differently keeps it.
    w.save(edit(&id, draft("Renamed", &format!("{ADDRESS}/"), None)));
    assert_eq!(w.ai.keys.lock().unwrap()[&id], KEY);

    let models = |address: &str, key: Option<&str>, id: Option<&str>| {
        w.call(
            "ai_models",
            json!({"address": address, "key": key, "id": id}),
        )[1]
        .clone()
    };
    assert_eq!(models(ADDRESS, None, Some(&id)), KEY);
    assert_eq!(models(&format!("{ADDRESS}/"), None, Some(&id)), KEY);
    assert_eq!(models(moved, None, Some(&id)), "no key");
    assert_eq!(models(moved, Some("typed"), Some(&id)), "typed");
    assert_eq!(models(ADDRESS, None, None), "no key");

    let view = w.save(edit(&id, draft("Renamed", moved, Some(""))));
    assert_eq!(view["connections"][0]["hasKey"], false);
    w.save(edit(&id, draft("Renamed", moved, Some("sk-new"))));
    let view = w.save(edit(&id, tool("Renamed", "codex", None)));
    assert_eq!(view["connections"][0]["hasKey"], false);
    assert!(w.ai.keys.lock().unwrap().is_empty());
}

#[test]
fn nothing_is_asked_while_an_address_and_its_key_change() {
    let (w, id) = World::writing();
    let ai = w.ctx().ai();
    let (tell, told) = channel();
    *w.ai.on_key.lock().unwrap() = Some(Box::new(move || {
        let asked = ai.ask(
            AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", "A reply."),
            |_| (),
        );
        tell.send(asked.unwrap_err().message).unwrap();
    }));
    w.save(edit(
        &id,
        draft("Work", "https://new.example.com/v1", Some("sk-new")),
    ));
    assert_eq!(
        told.recv_timeout(WAIT).unwrap(),
        "This connection is being changed. Try again in a moment."
    );
    w.nothing_starts();
    w.ctx().ai().ready().unwrap();
}

#[test]
fn a_key_and_the_settings_change_together() {
    let w = world();
    let id = w.add("Home server");
    // Settings can no longer be written.
    fs::create_dir(w.dir.path().join("settings.toml.tmp")).unwrap();
    let change = edit(&id, draft("Home server", ADDRESS, Some("sk-new")));
    let error = w.refuse("ai_connection_save", json!({ "draft": change }));
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(w.ai.keys.lock().unwrap()[&id], KEY);
    let added = draft("Second", ADDRESS, Some("sk-other"));
    w.refuse("ai_connection_save", json!({ "draft": added }));
    assert_eq!(w.ai.keys.lock().unwrap().len(), 1);
    w.refuse("ai_connection_remove", json!({ "id": id }));
    assert_eq!(w.ai.keys.lock().unwrap()[&id], KEY);
    fs::remove_dir(w.dir.path().join("settings.toml.tmp")).unwrap();

    // And with keys that cannot be saved, nothing is added.
    w.ai.refuse_keys.store(true, Ordering::SeqCst);
    w.refuse("ai_connection_save", json!({ "draft": added }));
    assert_eq!(w.view()["connections"].as_array().unwrap().len(), 1);
}

#[test]
fn removing_a_connection_moves_the_default_and_its_modules() {
    let w = world();
    let first = w.add("Home server");
    let second = w.add("Spare");
    w.call(
        "ai_module_set",
        json!({"module": "writer", "choice": {"use": "connection", "id": first}}),
    );
    w.call(
        "ai_module_set",
        json!({"module": "plain", "choice": {"use": "off"}}),
    );
    let outcome = w.call("ai_connection_remove", json!({ "id": first }));
    assert_eq!(
        outcome,
        json!({"message": "Home server removed. Spare is now the default.", "undo": null})
    );
    let view = w.view();
    assert_eq!(view["connections"].as_array().unwrap().len(), 1);
    assert_eq!(view["connections"][0]["isDefault"], true);
    assert_eq!(view["modules"][0]["choice"], json!({"use": "default"}));
    assert_eq!(view["modules"][1]["choice"], json!({"use": "off"}));
    assert!(!w.ai.keys.lock().unwrap().contains_key(&first));
    let outcome = w.call("ai_connection_remove", json!({ "id": second }));
    assert_eq!(outcome["message"], "Spare removed.");
    let error = w.refuse("ai_connection_remove", json!({ "id": second }));
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn defaults_and_module_choices_refuse_what_is_not_there() {
    let w = world();
    let id = w.add("Home server");
    let second = w.add("Spare");
    let view = w.call("ai_default_set", json!({ "id": second }));
    assert_eq!(view["connections"][0]["isDefault"], false);
    assert_eq!(view["connections"][1]["isDefault"], true);
    for (method, params) in [
        ("ai_default_set", json!({"id": "ai-nothing"})),
        ("ai_connection_test", json!({"id": "ai-nothing"})),
        (
            "ai_module_set",
            json!({"module": "writer", "choice": {"use": "connection", "id": "ai-nothing"}}),
        ),
        (
            "ai_module_set",
            json!({"module": "nothing", "choice": {"use": "connection", "id": id}}),
        ),
    ] {
        assert_eq!(
            w.refuse(method, params).code,
            ErrorCode::NotFound,
            "{method}"
        );
    }
}

#[test]
fn changes_are_in_activity_by_name_and_happen_once() {
    let w = world();
    let phone = |request: &str| Caller {
        device_id: Some("phone".into()),
        device: "Test Phone".into(),
        request: Some(request.into()),
    };
    let twice = |request: &str, method: &str, params: Value| {
        let first = api::dispatch(&w.engine, &phone(request), method, params.clone()).unwrap();
        let again = api::dispatch(&w.engine, &phone(request), method, params).unwrap();
        assert_eq!(first, again, "{method}");
        first
    };
    let view = twice(
        "1",
        "ai_connection_save",
        json!({"draft": tool("Claude", "claude", Some("/invented/token"))}),
    );
    let first = view["connections"][0]["id"].as_str().unwrap().to_string();
    let second = w.add("Home server");
    twice("2", "ai_default_set", json!({ "id": second }));
    twice(
        "3",
        "ai_module_set",
        json!({"module": "writer", "choice": {"use": "off"}}),
    );
    w.save(edit(&second, draft("Home server", ADDRESS, None)));
    let removed = twice("4", "ai_connection_remove", json!({ "id": second }));
    assert_eq!(
        removed["message"],
        "Home server removed. Claude is now the default."
    );
    assert_eq!(w.view()["connections"][0]["id"], first);
    assert_eq!(
        w.activity(),
        entries(&[
            ("AI connection removed", "Home server"),
            ("AI connection changed", "Home server"),
            ("Writer settings", "AI changed"),
            ("Default AI connection changed", "Home server"),
            ("AI connection added", "Home server"),
            ("AI connection added", "Claude"),
        ])
    );
    let seen = w.call("activity_page", Value::Null).to_string();
    for secret in [KEY, ADDRESS, "/invented/token", "small"] {
        assert!(!seen.contains(secret), "{secret}");
    }
}

#[test]
fn a_restart_keeps_connections_and_choices() {
    let w = world();
    w.add("Home server");
    let second = w.save(tool("Claude", "claude", Some("/invented/token")))["connections"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    w.call("ai_default_set", json!({ "id": second }));
    w.call(
        "ai_module_set",
        json!({"module": "writer", "choice": {"use": "off"}}),
    );
    let before = w.view();
    let w = w.restart();
    assert_eq!(w.view(), before);
}

#[test]
fn damaged_entries_are_skipped_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("settings.toml"),
        r#"
version = 1
[ai]
default = "gone"
connections = [
  7,
  { name = "No id", kind = "tool", tool = "codex" },
  { id = "a", name = "Unknown kind", kind = "telepathy" },
  { id = "b", name = "Good", kind = "tool", tool = "codex", colour = "green" },
  { id = "b", name = "Twice", kind = "tool", tool = "codex" },
]
[ai.modules]
writer = 3
"#,
    )
    .unwrap();
    let w = open_in(dir, None);
    let view = w.view();
    assert_eq!(view["connections"].as_array().unwrap().len(), 1);
    assert_eq!(view["connections"][0]["name"], "Good");
    assert_eq!(view["connections"][0]["isDefault"], true);
    assert_eq!(view["modules"][0]["choice"], json!({"use": "default"}));
    w.save(edit("b", tool("Better", "codex", None)));
    let kept = w.settings_file();
    assert!(kept.contains("telepathy"), "{kept}");
    assert!(kept.contains("green"), "{kept}");
    assert_eq!(w.call("engine_info", Value::Null)["notice"], Value::Null);
}

impl World {
    fn turn(&self, module: &str, on: bool) -> Result<Value, AppError> {
        self.try_call("module_set_enabled", json!({"id": module, "enabled": on}))
    }

    /// Adds a connection and turns the module that needs one on.
    fn writing() -> (Self, String) {
        let w = world();
        let id = w.add("Home server");
        w.turn("writer", true).unwrap();
        (w, id)
    }

    fn ctx(&self) -> ModuleContext {
        self.writer.lock().unwrap().clone().unwrap()
    }

    /// Asks as the writer module; the answer arrives on the returned channel.
    fn ask(&self, prompt: &str) -> (AiStop, Receiver<Answer>) {
        let (answered, answer) = channel();
        let stop = self
            .ctx()
            .ai()
            .ask(
                AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", prompt),
                move |result| {
                    // A test that does not wait for it drops the other end.
                    answered.send(result).ok();
                },
            )
            .unwrap();
        (stop, answer)
    }

    fn started(&self) -> Run {
        self.runs.recv_timeout(WAIT).unwrap()
    }

    fn nothing_starts(&self) {
        assert!(self.runs.recv_timeout(Duration::from_millis(100)).is_err());
    }

    /// Waits for the interface to be told until a connection's status is `state`.
    fn until(&self, id: &str, state: &str) -> Value {
        loop {
            let view = self.view();
            let found = view["connections"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["id"] == id)
                .unwrap()["status"]
                .clone();
            if found["state"] == state {
                return found;
            }
            self.changes.recv_timeout(WAIT).unwrap();
        }
    }

    fn status(&self, id: &str) -> Value {
        let view = self.view();
        let connections = view["connections"].as_array().unwrap();
        let connection = connections.iter().find(|c| c["id"] == id).unwrap();
        connection["status"]["state"].clone()
    }
}

fn reply(run: &Run, reply: Reply) {
    run.reply.send(reply).unwrap();
}

fn answer(answers: &Receiver<Answer>) -> Answer {
    let answer = answers.recv_timeout(WAIT).unwrap();
    // Called exactly once: the sender is gone with `done`.
    assert!(answers.recv_timeout(WAIT).is_err());
    answer
}

fn reason(answers: &Receiver<Answer>) -> String {
    answer(answers).unwrap_err().message
}

fn met(w: &World) -> Value {
    w.call("modules_list", Value::Null)[0]["prerequisites"][0]["met"].clone()
}

#[test]
fn a_module_that_needs_ai_waits_for_a_connection() {
    let w = world();
    assert_eq!(met(&w), false);
    let error = w.turn("writer", true).unwrap_err();
    assert_eq!(error.message, "Writer needs an AI connection.");
    let id = w.add("Home server");
    assert_eq!(met(&w), true);
    w.turn("writer", true).unwrap();
    w.call("ai_connection_remove", json!({ "id": id }));
    assert_eq!(met(&w), false);
    w.turn("writer", true).unwrap();

    let w = w.restart();
    assert_eq!(
        w.call("modules_list", Value::Null)[0]["status"]["state"],
        "on"
    );
    let error = w.ctx().ai().ready().unwrap_err();
    assert_eq!(error.code, ErrorCode::Prerequisite);
    assert_eq!(error.message, "Add an AI connection in Settings, AI.");
}

#[test]
fn a_host_may_still_say_it_has_a_connection() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Shared::default();
    let module = Writer {
        id: "writer",
        name: "Writer",
        needs_ai: true,
        ctx: ctx.clone(),
        answers: channel().0,
    };
    let device = device(&["ai_connection"]);
    let engine = Engine::new(dir.path(), vec![Box::new(module)], device).unwrap();
    let call = |method: &str, params: Value| {
        api::dispatch(&engine, &Caller::here(&engine), method, params)
    };
    call(
        "module_set_enabled",
        json!({"id": "writer", "enabled": true}),
    )
    .unwrap();

    // Without a runner there is no AI to be had.
    assert_eq!(call("ai_view", Value::Null).unwrap()["tools"], false);
    let ai = ctx.lock().unwrap().clone().unwrap().ai();
    assert_eq!(ai.ready().unwrap_err().code, ErrorCode::Prerequisite);
    let draft = draft("Home server", ADDRESS, None);
    let error = call("ai_connection_save", json!({ "draft": draft })).unwrap_err();
    assert_eq!(error.code, ErrorCode::Prerequisite);
}

#[test]
fn asking_returns_at_once_and_holds_nothing_up() {
    let (w, id) = World::writing();
    w.call(
        "module_act",
        json!({"module": "writer", "name": "ask", "input": null}),
    );
    let run = w.started();
    assert_eq!(run.connection, id);
    assert_eq!(run.request.prompt, "A reply.");
    // To only answer, the runner gives it an empty folder of its own.
    assert_eq!(run.request.folder, None);

    w.call("home", Value::Null);
    let query = json!({"module": "writer", "name": "any", "input": null});
    assert_eq!(w.call("module_query", query), "writer");
    w.ctx().ai().ready().unwrap();

    w.changes.try_iter().for_each(drop);
    reply(&run, Reply::Answer("Dear Ada"));
    assert_eq!(
        w.answers.recv_timeout(WAIT).unwrap().unwrap().text,
        "Dear Ada"
    );
    w.changes.recv_timeout(WAIT).unwrap();
    assert_eq!(w.status(&id), "working");
}

#[test]
fn a_named_folder_is_created() {
    let (w, _) = World::writing();
    let folder = w.dir.path().join("made").join("here");
    let mut request = AiRequest::new(talaria_core::AiAccess::Full, "test", "Write.", "A reply.");
    request.folder = Some(folder.clone());
    w.ctx().ai().ask(request, drop).unwrap();
    assert_eq!(w.started().request.folder, Some(folder.clone()));
    assert!(folder.is_dir());
}

#[test]
fn a_failure_says_why_and_goes_nowhere_else() {
    let (w, id) = World::writing();
    w.add("Spare");
    let (_, answers) = w.ask("one");
    reply(&w.started(), Reply::Fail("The usage limit is reached."));
    assert_eq!(reason(&answers), "The usage limit is reached.");
    w.nothing_starts();
    assert_eq!(
        w.until(&id, "failed")["reason"],
        "The usage limit is reached."
    );

    let (_, answers) = w.ask("two");
    reply(&w.started(), Reply::Panic);
    assert_eq!(answer(&answers).unwrap_err().code, ErrorCode::Ai);
    let (_, answers) = w.ask("three");
    reply(&w.started(), Reply::Answer("yes"));
    answer(&answers).unwrap();
    w.until(&id, "working");
}

#[test]
fn two_run_at_once_and_the_rest_wait_their_turn() {
    let (w, _) = World::writing();
    let (_, one) = w.ask("one");
    let first = w.started();
    let (_, _two) = w.ask("two");
    let second = w.started();
    let (stop_three, three) = w.ask("three");
    let (_, _four) = w.ask("four");
    let (_, _five) = w.ask("five");
    w.nothing_starts();

    // A waiting request that is stopped ends without running.
    stop_three.stop();
    assert_eq!(reason(&three), "The request was stopped.");

    reply(&first, Reply::Answer("yes"));
    answer(&one).unwrap();
    assert_eq!(w.started().request.prompt, "four");
    w.nothing_starts();
    reply(&second, Reply::Answer("yes"));
    assert_eq!(w.started().request.prompt, "five");
}

/// A long piece of work has a place of its own.
#[test]
fn a_request_with_full_access_neither_holds_the_others_up_nor_waits_behind_them() {
    let (w, _) = World::writing();
    let full = |prompt: &str| {
        let (answered, answer) = channel();
        let request = AiRequest::new(AiAccess::Full, "test", "Fill.", prompt);
        let ask = w.ctx().ai().ask(request, move |result| {
            answered.send(result).ok();
        });
        (ask.unwrap(), answer)
    };
    let (_, application) = full("one application");
    let long = w.started();
    let (_stop, _another) = full("another application");
    w.nothing_starts();

    // Both places for answers are still free, and a third waits as before.
    let (_, one) = w.ask("one");
    let first = w.started();
    assert_eq!(first.request.prompt, "one");
    let (_, _two) = w.ask("two");
    assert_eq!(w.started().request.prompt, "two");
    let (_, _three) = w.ask("three");
    w.nothing_starts();

    // The application that ends makes room for the next one, not for an answer.
    reply(&long, Reply::Answer("sent"));
    answer(&application).unwrap();
    assert_eq!(w.started().request.prompt, "another application");
    w.nothing_starts();
    reply(&first, Reply::Answer("yes"));
    answer(&one).unwrap();
    assert_eq!(w.started().request.prompt, "three");
}

#[test]
fn a_request_that_may_only_answer_has_nothing_to_be_held_to() {
    let (w, _) = World::writing();
    let mut request = asking();
    request.bounds = Some(AiBounds::default());
    let refused = w.ctx().ai().ask(request, drop).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
    w.nothing_starts();
}

#[test]
fn a_done_that_panics_frees_its_turn() {
    let (w, _) = World::writing();
    for prompt in ["one", "two"] {
        let request = AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", prompt);
        w.ctx()
            .ai()
            .ask(request, |_| panic!("the module broke"))
            .unwrap();
        reply(&w.started(), Reply::Answer("yes"));
    }
    w.ask("three");
    w.ask("four");
    w.started();
    w.started();
}

#[test]
fn readiness_says_what_to_do() {
    let (w, id) = World::writing();
    let choose = |choice: Value| {
        w.call(
            "ai_module_set",
            json!({"module": "writer", "choice": choice}),
        );
    };
    choose(json!({"use": "off"}));
    let ai = w.ctx().ai();
    let off = "AI is off for Writer. Turn it on in Settings, AI.";
    assert_eq!(ai.ready().unwrap_err().message, off);
    let (answered, answers) = channel::<Answer>();
    let error = ai
        .ask(
            AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", "A reply."),
            move |result| {
                answered.send(result).unwrap();
            },
        )
        .unwrap_err();
    assert_eq!(error.message, off);
    assert!(answers.recv_timeout(WAIT).is_err(), "never called");
    choose(json!({"use": "connection", "id": id}));
    ai.ready().unwrap();
}

#[test]
fn a_module_that_stops_takes_its_requests_with_it() {
    let (w, id) = World::writing();
    let stopped = |how: &dyn Fn()| {
        w.turn("writer", true).unwrap();
        let ai = w.ctx().ai();
        let (_, one) = w.ask("one");
        let (_, two) = w.ask("two");
        let (_, waiting) = w.ask("three");
        w.started();
        w.started();
        how();
        for answers in [one, two, waiting] {
            assert_eq!(answer(&answers).unwrap_err().code, ErrorCode::Ai);
        }
        w.nothing_starts();
        assert!(ai.ready().is_err(), "an old handle asks no more");
    };
    stopped(&|| {
        w.turn("writer", false).unwrap();
    });
    stopped(&|| {
        w.call("module_data_remove", json!({"id": "writer"}));
    });
    stopped(&|| {
        let boom = json!({"module": "writer", "name": "boom", "input": null});
        w.refuse("module_query", boom);
    });
    assert_eq!(
        w.status(&id),
        "untested",
        "stopping is not the connection's fault"
    );
}

#[test]
fn turning_ai_off_for_a_module_stops_its_request() {
    let (w, _) = World::writing();
    let (_stop, answers) = w.ask("A long one.");
    w.started();
    let off = json!({"module": "writer", "choice": {"use": "off"}});
    w.call("ai_module_set", off);
    assert_eq!(reason(&answers), "Stopped.");
}

#[test]
fn quitting_ends_every_request_before_it_returns() {
    let (w, _) = World::writing();
    let (_, one) = w.ask("one");
    w.started();
    let ai = w.ctx().ai();
    w.engine.shutdown();
    one.try_recv().unwrap().unwrap_err();
    assert!(
        ai.ask(
            AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", "late"),
            drop
        )
        .is_err()
    );
}

#[test]
fn removing_or_moving_a_connection_stops_its_requests() {
    let (w, id) = World::writing();
    let (_, answers) = w.ask("one");
    w.started();
    w.save(edit(
        &id,
        draft("Home server", "https://new.example.com/v1", Some(KEY)),
    ));
    answer(&answers).unwrap_err();
    let (_, answers) = w.ask("two");
    w.started();
    w.call("ai_connection_remove", json!({ "id": id }));
    answer(&answers).unwrap_err();
}

#[test]
fn a_test_runs_on_its_own_and_only_once() {
    let w = world();
    let id = w.add("Home server");
    let view = w.call("ai_connection_test", json!({ "id": id }));
    assert_eq!(
        view["connections"][0]["status"],
        json!({"state": "testing"})
    );
    let run = w.started();
    w.call("ai_connection_test", json!({ "id": id }));
    w.nothing_starts();
    assert_eq!(run.request.prompt, "Reply with the single word: ready");
    assert_eq!(run.request.time_limit, Duration::from_mins(1));
    assert_eq!(run.request.access, talaria_core::AiAccess::Answer);
    assert_eq!(run.request.folder, None);
    assert!(matches!(run.target, AiTarget::Endpoint { .. }));

    w.changes.try_iter().for_each(drop);
    reply(&run, Reply::Answer("ready"));
    w.changes.recv_timeout(WAIT).unwrap();
    assert_eq!(w.status(&id), "working");
    assert_eq!(
        w.activity(),
        entries(&[("AI connection added", "Home server")])
    );

    for (said, why) in [
        (Reply::Answer("  "), "It gave an empty answer."),
        (Reply::Fail("The key was refused."), "The key was refused."),
    ] {
        w.call("ai_connection_test", json!({ "id": id }));
        reply(&w.started(), said);
        assert_eq!(w.until(&id, "failed")["reason"], why);
    }
    // Saving starts again from untested.
    w.save(edit(&id, draft("Renamed", ADDRESS, None)));
    assert_eq!(w.status(&id), "untested");
}

#[test]
fn a_test_of_what_has_since_changed_is_dropped() {
    let w = world();
    let id = w.add("Home server");
    w.call("ai_connection_test", json!({ "id": id }));
    let old = w.started();
    w.save(edit(&id, draft("Renamed", ADDRESS, None)));
    old.reply.send(Reply::Answer("ready")).ok();
    assert_eq!(w.status(&id), "untested");
    w.call("ai_connection_test", json!({ "id": id }));
    w.started();
    w.call("ai_connection_remove", json!({ "id": id }));
    assert_eq!(w.view()["connections"], json!([]));
}

#[test]
fn tests_wait_in_the_same_line() {
    let (w, id) = World::writing();
    let (_, one) = w.ask("one");
    let first = w.started();
    w.ask("two");
    w.started();
    w.call("ai_connection_test", json!({ "id": id }));
    w.nothing_starts();
    assert_eq!(w.status(&id), "testing");
    reply(&first, Reply::Answer("yes"));
    answer(&one).unwrap();
    assert_eq!(w.started().request.time_limit, Duration::from_mins(1));
}

#[test]
fn found_tools_come_from_the_host() {
    let w = world();
    assert_eq!(
        w.call("ai_found", Value::Null),
        json!([{"tool": "codex", "signedIn": true}])
    );
}

#[test]
fn full_access_works_in_the_modules_folder() {
    let (w, _) = World::writing();
    let request = AiRequest::new(talaria_core::AiAccess::Full, "test", "Write.", "A reply.");
    w.ctx().ai().ask(request, drop).unwrap();
    let folder = w.dir.path().join("modules").join("writer");
    assert_eq!(w.started().request.folder, Some(folder));
}

#[test]
fn a_request_to_only_answer_cannot_name_a_folder() {
    let (w, _) = World::writing();
    let folder = w.dir.path().join("made");
    let mut request = AiRequest::new(talaria_core::AiAccess::Answer, "test", "Write.", "A reply.");
    request.folder = Some(folder.clone());
    let error = w.ctx().ai().ask(request, drop).unwrap_err();
    assert_eq!(error.code, ErrorCode::Validation);
    w.nothing_starts();
    assert!(!folder.exists());
}

#[test]
fn a_test_only_answers_whatever_the_tool() {
    let w = world();
    for (name, asked) in [("Codex", "codex"), ("Command", "command_code")] {
        let view = w.save(tool(name, asked, None));
        let id = view["connections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap()["id"]
            .clone();
        w.call("ai_connection_test", json!({ "id": id }));
        let run = w.started();
        assert_eq!(run.request.access, AiAccess::Answer, "{name}");
        assert_eq!(run.request.folder, None, "{name}");
        reply(&run, Reply::Answer("ready"));
        w.until(run.connection.as_str(), "working");
    }
}

// The record of requests, `ai.db`.

impl World {
    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.dir.path().join("ai.db")).unwrap()
    }

    /// One column set of one row, as text.
    fn row(&self, id: i64, columns: &str) -> Vec<Option<String>> {
        let db = self.db();
        let count = columns.split(',').count();
        let casts: Vec<_> = columns
            .split(',')
            .map(|c| format!("CAST({c} AS TEXT)"))
            .collect();
        db.query_row(
            &format!("SELECT {} FROM request WHERE id = ?1", casts.join(",")),
            [id],
            |row| (0..count).map(|i| row.get(i)).collect(),
        )
        .unwrap()
    }

    /// Asks `request` as the writer module, answers with `said` and returns the record's number.
    fn recorded(&self, request: AiRequest, said: Reply) -> i64 {
        let (answered, answers) = channel();
        self.ctx()
            .ai()
            .ask(request, move |result| {
                answered.send(result).ok();
            })
            .unwrap();
        reply(&self.started(), said);
        let _ = answers.recv_timeout(WAIT).unwrap();
        self.db()
            .query_row("SELECT max(id) FROM request", [], |row| row.get(0))
            .unwrap()
    }

    fn usage(&self, period: &str) -> Value {
        self.call("ai_usage", json!({ "period": period }))
    }

    fn requests(&self, before: Option<i64>) -> Value {
        match before {
            Some(before) => self.call("ai_requests", json!({ "before": before })),
            None => self.call("ai_requests", Value::Null),
        }
    }
}

fn asking() -> AiRequest {
    AiRequest::new(
        AiAccess::Answer,
        "test",
        "PRIVATE INSTRUCTIONS",
        "PRIVATE PROMPT",
    )
}

fn texts(values: &[&str]) -> Vec<Option<String>> {
    values
        .iter()
        .map(|v| (!v.is_empty()).then(|| (*v).to_string()))
        .collect()
}

fn report() -> AiReport {
    AiReport {
        version: Some("2.1.0".into()),
        model: Some("large-2".into()),
        first_output: Some(std::time::SystemTime::now()),
        usage: Some(AiUsage {
            input_tokens: Some(115),
            fresh_input_tokens: Some(10),
            cache_read_tokens: Some(100),
            cache_write_tokens: Some(5),
            output_tokens: Some(3),
            reasoning_tokens: None,
            usd: Some(0.25),
            estimated: false,
            raw: Some(json!({
                "input_tokens": 10,
                "service_tier": "standard",
                "note": "PRIVATE words from the service",
                "ada@example.com": 1,
                "nested": [{"output_tokens": 3}],
            })),
        }),
        ..AiReport::default()
    }
}

#[test]
fn a_request_is_recorded_when_asked_and_completed_at_the_end() {
    let (w, id) = World::writing();
    let mut request = asking();
    request.job = Some("job-7".into());
    request.attempt = 2;
    request.trigger = AiTrigger::Module;
    request.item = Some(ItemRef {
        module: "writer".into(),
        id: "c-42".into(),
    });
    request.prompt_version = 3;
    request.facts.insert("mails", 4.0);
    let (answered, answers) = channel();
    w.ctx()
        .ai()
        .ask(request, move |result| {
            answered.send(result).ok();
        })
        .unwrap();
    let run = w.started();
    let columns = "module, purpose, job, attempt, trigger_by, item_module, item_id, connection_id, \
                   connection, service, model_asked, access, prompt_version, asked_local, facts, \
                   outcome, ended_at";
    assert_eq!(
        w.row(1, columns),
        texts(&[
            "writer",
            "test",
            "job-7",
            "2",
            "module",
            "writer",
            "c-42",
            &id,
            "Home server",
            "endpoint",
            "small",
            "answer",
            "3",
            "2026-12-26T10:20",
            r#"{"mails":4.0}"#,
            "",
            "",
        ])
    );

    reply(&run, Reply::Said(Box::new(report()), None));
    let answer = answers.recv_timeout(WAIT).unwrap().unwrap();
    assert_eq!(answer.record, Some(1));
    let columns = "outcome, tool_version, model, fresh_input, cache_read, cache_write, output, \
                   reasoning, usd, usd_reported";
    assert_eq!(
        w.row(1, columns),
        texts(&[
            "done", "2.1.0", "large-2", "10", "100", "5", "3", "", "0.25", "1"
        ])
    );
    // Only numbers and short codes of what the service said.
    let raw: Value = serde_json::from_str(w.row(1, "raw")[0].as_deref().unwrap()).unwrap();
    assert_eq!(
        raw,
        json!({"input_tokens": 10, "service_tier": "standard", "nested": [{"output_tokens": 3}]})
    );
    for time in w.row(1, "asked_at, started_at, first_output_at, ended_at") {
        let time = time.unwrap();
        assert_eq!(time.len(), "2026-12-26T10:20:00.000Z".len(), "{time}");
        assert!(time.ends_with('Z'), "{time}");
    }

    w.engine.shutdown();
    let stored: Vec<u8> = ["ai.db", "ai.db-wal"]
        .iter()
        .flat_map(|name| fs::read(w.dir.path().join(name)).unwrap_or_default())
        .collect();
    let stored = String::from_utf8_lossy(&stored);
    for secret in ["PRIVATE", "ada@example", ADDRESS, "ai.example.com", KEY] {
        assert!(!stored.contains(secret), "{secret} was stored");
    }
}

#[test]
fn a_worked_out_cost_is_counted_and_marked() {
    let (w, _) = World::writing();
    let mut estimated = report();
    estimated.failure = Some("timed_out");
    if let Some(usage) = &mut estimated.usage {
        usage.estimated = true;
    }
    let record = w.recorded(
        asking(),
        Reply::Said(Box::new(estimated), Some(ErrorCode::Ai)),
    );
    assert_eq!(
        w.row(record, "usd, usd_reported, fresh_input"),
        texts(&["0.25", "0", "10"])
    );
    let usage = w.usage("all");
    let total = &usage["total"];
    assert_eq!(
        (&total["usd"], &total["usdWorkedOut"], &total["noCost"]),
        (&json!(0.25), &json!(0.25), &json!(0))
    );
    assert_eq!(usage["unpriced"], json!([]));
    let listed = w.requests(None)["requests"][0].clone();
    assert_eq!(
        (&listed["usd"], &listed["workedOut"]),
        (&json!(0.25), &json!(true))
    );
}

/// The interface divides the cost by those that have one, so a running request is not among them.
#[test]
fn only_requests_with_a_cost_are_counted_as_priced() {
    let (w, _) = World::writing();
    w.recorded(asking(), answered("large-2", Some(1.0), false));
    w.ask("A reply.");
    w.started();
    let total = w.usage("all")["total"].clone();
    assert_eq!(
        (&total["requests"], &total["priced"], &total["noCost"]),
        (&json!(2), &json!(1), &json!(0))
    );
}

/// One answer of this model, with this cost, and whether Talaria worked it out.
fn answered(model: &str, usd: Option<f64>, estimated: bool) -> Reply {
    let mut said = report();
    said.model = Some(model.into());
    if let Some(usage) = &mut said.usage {
        usage.usd = usd;
        usage.estimated = estimated;
        usage.reasoning_tokens = estimated.then_some(2);
    }
    Reply::Said(Box::new(said), None)
}

#[test]
fn usage_is_grouped_by_model_connection_and_day_and_each_adds_up() {
    let (w, _) = World::writing();
    w.recorded(asking(), answered("large-2", Some(0.25), false));
    w.recorded(asking(), answered("medium-1", Some(0.75), true));
    w.recorded(asking(), answered("mystery-9", None, false));
    w.recorded(asking(), Reply::Fail("No."));
    let other = w.save(tool("Codex", "codex", None));
    let other = other["connections"][1]["id"].clone();
    w.call("ai_connection_test", json!({ "id": other }));
    reply(&w.started(), answered("large-2", Some(0.25), false));
    w.until(other.as_str().unwrap(), "working");
    // An earlier day, when the connection had another name.
    w.db()
        .execute(
            "UPDATE request SET asked_local = '2026-12-20T09:00', connection = 'Old name'
             WHERE id = 1",
            [],
        )
        .unwrap();

    let usage = w.usage("month");
    let total = json!({
        "requests": 5, "failed": 1, "tokensIn": 460.0, "tokensOut": 12.0, "fresh": 40.0,
        "cacheRead": 400.0, "cacheWritten": 20.0, "thinking": 2.0, "usd": 1.25,
        "usdWorkedOut": 0.75, "noCost": 2, "priced": 3,
    });
    assert_eq!(usage["total"], total);
    let of = |list: &str, what: &str| -> Vec<Value> {
        let all = usage[list].as_array().unwrap();
        all.iter().map(|one| one[what].clone()).collect()
    };
    let figures = |list: &str, figure: &str| -> Vec<Value> {
        let all = usage[list].as_array().unwrap();
        all.iter().map(|one| one["total"][figure].clone()).collect()
    };
    // Dearest first, and those of no known cost last, by name.
    assert_eq!(
        of("models", "name"),
        ["medium-1", "large-2", "mystery-9", "small"].map(Value::from)
    );
    assert_eq!(
        figures("models", "usd"),
        [json!(0.75), json!(0.5), json!(null), json!(null)]
    );
    assert_eq!(figures("models", "requests"), [1, 2, 1, 1].map(Value::from));
    assert_eq!(
        of("connections", "name"),
        ["Home server", "Codex"].map(Value::from)
    );
    assert_eq!(figures("connections", "usd"), [1.0, 0.25].map(Value::from));
    assert_eq!(figures("connections", "requests"), [4, 1].map(Value::from));
    assert_eq!(
        of("days", "date"),
        ["2026-12-20", "2026-12-26", "2026-12-26"].map(Value::from)
    );
    assert_eq!(
        of("days", "module"),
        [json!("writer"), json!("writer"), json!(null)]
    );
    assert_eq!(
        of("days", "name"),
        ["Writer", "Writer", "Talaria"].map(Value::from)
    );
    assert_eq!(figures("days", "usd"), [0.25, 0.75, 0.25].map(Value::from));
    assert_eq!(figures("days", "requests"), [1, 3, 1].map(Value::from));
    assert_eq!(usage["unpriced"], json!(["mystery-9"]));
}

#[test]
fn words_are_not_kept_where_codes_belong() {
    let (w, _) = World::writing();
    let mut request = asking();
    request.job = Some("A letter to Ada".into());
    request.item = Some(ItemRef {
        module: "writer".into(),
        id: "ada@example.com".into(),
    });
    request.facts.insert("Ada Lovelace", 1.0);
    let record = w.recorded(request, Reply::Answer("ready"));
    assert_eq!(
        w.row(record, "job, item_module, item_id, facts"),
        texts(&["", "", "", "{}"])
    );
}

#[test]
fn how_a_request_ended_is_kept() {
    let (w, _) = World::writing();
    let failed = AiReport {
        failure: Some("usage_limit"),
        code: Some(429),
        ..AiReport::default()
    };
    let record = w.recorded(asking(), Reply::Said(Box::new(failed), Some(ErrorCode::Ai)));
    assert_eq!(
        w.row(record, "outcome, code, usd, usd_reported, fresh_input"),
        texts(&["usage_limit", "429", "", "0", ""])
    );
    let record = w.recorded(asking(), Reply::Fail("No."));
    assert_eq!(w.row(record, "outcome"), texts(&["failed"]));
    let record = w.recorded(asking(), Reply::Panic);
    assert_eq!(w.row(record, "outcome"), texts(&["crashed"]));

    let (stop, answers) = w.ask("A reply.");
    w.started();
    stop.stop();
    answer(&answers).unwrap_err();
    assert_eq!(w.row(4, "outcome"), texts(&["stopped"]));

    // Stopped while waiting for its turn: it never started.
    let _first = w.ask("one");
    let _second = w.ask("two");
    w.started();
    w.started();
    let (stop, answers) = w.ask("three");
    stop.stop();
    answer(&answers).unwrap_err();
    assert_eq!(w.row(7, "outcome, started_at"), texts(&["stopped", ""]));
}

#[test]
fn what_is_still_open_at_launch_was_interrupted() {
    let (w, _) = World::writing();
    w.recorded(asking(), Reply::Answer("ready"));
    w.db()
        .execute("UPDATE request SET outcome = NULL, ended_at = NULL", [])
        .unwrap();
    assert_eq!(w.requests(None)["requests"][0]["outcome"], "running");
    let w = w.restart();
    assert_eq!(w.row(1, "outcome"), texts(&["interrupted"]));
}

#[test]
fn what_cannot_be_recorded_is_not_asked() {
    let (w, id) = World::writing();
    w.db().execute("DROP TABLE request", []).unwrap();
    let error = w.ctx().ai().ask(asking(), drop).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(
        error.message,
        "Talaria could not record this, so nothing was sent to AI."
    );
    w.nothing_starts();
    let test = w.try_call("ai_connection_test", json!({ "id": id }));
    assert_eq!(test.unwrap_err().code, ErrorCode::Io);
    w.nothing_starts();
    assert_eq!(w.status(&id), "untested");
}

#[test]
fn a_record_that_cannot_be_read_is_kept_aside_and_replaced() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("ai.db"),
        "not a database, but long enough to be read as one",
    )
    .unwrap();
    let w = open_in(dir, None);
    let notice = w.call("engine_info", Value::Null)["notice"].clone();
    assert!(notice.as_str().unwrap().contains("ai.damaged-"), "{notice}");
    assert_eq!(w.requests(None)["requests"], json!([]));
}

#[test]
fn a_purpose_the_module_does_not_have_is_refused() {
    let (w, _) = World::writing();
    let request = AiRequest::new(AiAccess::Answer, "other", "Write.", "A reply.");
    let error = w.ctx().ai().ask(request, drop).unwrap_err();
    assert_eq!(error.code, ErrorCode::Validation);
    w.nothing_starts();
    assert_eq!(w.requests(None)["requests"], json!([]));
}

#[test]
fn the_record_says_from_which_device_it_was_asked() {
    let (w, _) = World::writing();
    let caller = Caller {
        device_id: Some("d-1".into()),
        device: "Ada's phone".into(),
        request: None,
    };
    let act = json!({"module": "writer", "name": "ask", "input": null});
    api::dispatch(&w.engine, &caller, "module_act", act).unwrap();
    w.started();
    assert_eq!(
        w.row(1, "device_id, device, trigger_by"),
        texts(&["d-1", "Ada's phone", "user"])
    );
    // Asked by the module on its own, there is no device.
    w.ask("A reply.");
    w.started();
    assert_eq!(w.row(2, "device_id, device"), texts(&["", ""]));
}

#[test]
fn a_module_says_what_became_of_its_own_answers() {
    let (w, _) = World::writing();
    w.turn("plain", true).unwrap();
    let record = w.recorded(asking(), Reply::Answer("ready"));
    let other = w.plain.lock().unwrap().clone().unwrap().ai();
    other.fate(record, AiFate::Dropped);
    assert_eq!(w.row(record, "fate, edited"), texts(&["", ""]));
    w.ctx().ai().fate(record, AiFate::Edited(40));
    assert_eq!(w.row(record, "fate, edited"), texts(&["edited", "40"]));
    w.ctx().ai().fate(record, AiFate::Used);
    assert_eq!(w.row(record, "fate, edited"), texts(&["used", ""]));
    w.ctx().ai().fate(record, AiFate::Dropped);
    assert_eq!(w.row(record, "fate, edited"), texts(&["dropped", ""]));
}

#[test]
fn removing_a_modules_data_keeps_its_requests_without_their_items() {
    let (w, _) = World::writing();
    let mut request = asking();
    request.job = Some("job-7".into());
    request.item = Some(ItemRef {
        module: "writer".into(),
        id: "c-42".into(),
    });
    let record = w.recorded(request, Reply::Answer("ready"));
    w.call("module_data_remove", json!({"id": "writer"}));
    assert_eq!(
        w.row(record, "module, job, item_module, item_id, outcome"),
        texts(&["writer", "", "", "", "done"])
    );
}

#[test]
fn usage_is_totalled_by_module_and_purpose_for_the_month_or_all_time() {
    let (w, id) = World::writing();
    w.recorded(asking(), Reply::Said(Box::new(report()), None));
    w.recorded(asking(), Reply::Fail("No."));
    let old = w.recorded(asking(), Reply::Said(Box::new(report()), None));
    w.call("ai_connection_test", json!({ "id": id }));
    reply(&w.started(), Reply::Answer("ready"));
    w.until(&id, "working");
    let db = w.db();
    db.execute(
        "UPDATE request SET asked_local = '2026-11-30T09:00' WHERE id = ?1",
        [old],
    )
    .unwrap();
    // Two seconds and four, so that the typical time can be seen.
    db.execute_batch(
        "UPDATE request SET started_at = '2026-12-26T10:20:00.000Z',
                            ended_at = '2026-12-26T10:20:02.000Z';
         UPDATE request SET ended_at = '2026-12-26T10:20:04.000Z' WHERE id = 3;",
    )
    .unwrap();

    let month = w.usage("month");
    assert_eq!(
        month["total"],
        json!({"requests": 3, "failed": 1, "tokensIn": 115.0, "tokensOut": 3.0, "fresh": 10.0,
               "cacheRead": 100.0, "cacheWritten": 5.0, "thinking": null,
               "usd": 0.25, "usdWorkedOut": 0.0, "noCost": 2, "priced": 1})
    );
    let all = w.usage("all");
    assert_eq!(
        all["total"],
        json!({"requests": 4, "failed": 1, "tokensIn": 230.0, "tokensOut": 6.0, "fresh": 20.0,
               "cacheRead": 200.0, "cacheWritten": 10.0, "thinking": null,
               "usd": 0.5, "usdWorkedOut": 0.0, "noCost": 2, "priced": 2})
    );
    assert_eq!(
        all["rows"],
        json!([
            {"module": "writer", "name": "Writer", "purpose": "test", "label": "Tests",
             "total": {"requests": 3, "failed": 1, "tokensIn": 230.0, "tokensOut": 6.0,
                       "fresh": 20.0, "cacheRead": 200.0, "cacheWritten": 10.0, "thinking": null,
                       "usd": 0.5, "usdWorkedOut": 0.0, "noCost": 1, "priced": 2},
             "medianSeconds": 3.0},
            {"module": null, "name": "Talaria", "purpose": "connection_test",
             "label": "Connection tests",
             "total": {"requests": 1, "failed": 0, "tokensIn": null, "tokensOut": null,
                       "fresh": null, "cacheRead": null, "cacheWritten": null, "thinking": null,
                       "usd": null, "usdWorkedOut": 0.0, "noCost": 1, "priced": 0},
             "medianSeconds": 2.0},
        ])
    );
    let error = w.refuse("ai_usage", json!({"period": "week"}));
    assert_eq!(error.code, ErrorCode::Validation);
}

#[test]
fn requests_are_listed_newest_first_a_page_at_a_time() {
    let (w, _) = World::writing();
    let first = w.recorded(asking(), Reply::Said(Box::new(report()), None));
    let db = w.db();
    for _ in 0..50 {
        db.execute(
            "INSERT INTO request (module, purpose, attempt, trigger_by, connection_id, connection,
                 service, model_asked, access, prompt_version, asked_at, asked_local, outcome)
             SELECT module, purpose, 1, 'user', connection_id, connection, service, model_asked,
                 access, 1, asked_at, asked_local, 'timed_out' FROM request WHERE id = ?1",
            [first],
        )
        .unwrap();
    }
    let page = w.requests(None);
    assert_eq!(page["requests"].as_array().unwrap().len(), 50);
    assert_eq!(page["requests"][0]["id"], 51);
    assert_eq!(page["requests"][0]["outcome"], "timed_out");
    assert_eq!(page["next"], 2);
    let page = w.requests(Some(2));
    assert_eq!(page["next"], Value::Null);
    let mut row = page["requests"][0].clone();
    assert!(row["seconds"].is_number());
    row["seconds"] = Value::Null;
    assert_eq!(
        row,
        json!({"id": 1, "at": "2026-12-26T10:20", "name": "Writer", "label": "Tests",
               "connection": "Home server", "model": "large-2", "outcome": "done",
               "tokensIn": 115.0, "tokensOut": 3.0, "usd": 0.25, "workedOut": false,
               "seconds": null,
               "fate": null, "edited": null})
    );
    assert_eq!(w.activity().len(), 2, "reading records nothing");
}

impl World {
    /// The model asked for one request of this purpose.
    fn model_asked(&self, purpose: &'static str) -> Option<String> {
        let request = AiRequest::new(talaria_core::AiAccess::Answer, purpose, "Do.", "This.");
        self.ctx().ai().ask(request, drop).unwrap();
        let run = self.started();
        reply(&run, Reply::Answer("done"));
        match run.target {
            AiTarget::Endpoint { model, .. } => Some(model),
            AiTarget::Tool { model, .. } => model,
        }
    }
}

#[test]
fn light_work_is_asked_of_a_connections_model_for_it() {
    let (w, id) = World::writing();
    assert_eq!(w.model_asked("sort").as_deref(), Some("small"));
    let named = |id: &str, light: Value| {
        let mut draft = edit(id, draft("Home server", ADDRESS, None));
        draft["light_model"] = light;
        draft
    };
    let view = w.save(named(&id, json!("tiny")));
    assert_eq!(view["connections"][0]["lightModel"], "tiny");
    assert_eq!(w.model_asked("sort").as_deref(), Some("tiny"));
    assert_eq!(w.model_asked("test").as_deref(), Some("small"));
    // An edit that says nothing about it keeps it, and an empty one removes it.
    w.save(edit(&id, draft("Home server", ADDRESS, None)));
    assert_eq!(w.model_asked("sort").as_deref(), Some("tiny"));
    let view = w.save(named(&id, json!("")));
    assert_eq!(view["connections"][0]["lightModel"], Value::Null);
    assert_eq!(w.model_asked("sort").as_deref(), Some("small"));
}

#[test]
fn claude_does_light_work_with_its_small_model_unless_told_otherwise() {
    let w = world();
    let view = w.save(tool("Claude", "claude", None));
    let id = view["connections"][0]["id"].as_str().unwrap().to_owned();
    w.turn("writer", true).unwrap();
    assert_eq!(w.model_asked("test"), None);
    assert_eq!(w.model_asked("sort").as_deref(), Some("haiku"));
    // The record keeps what was really asked.
    let asked = w.call("ai_requests", json!({ "before": null }));
    assert_eq!(asked["requests"][0]["model"], "haiku");
    let mut draft = edit(&id, tool("Claude", "claude", None));
    draft["light_model"] = json!("sonnet");
    w.save(draft);
    assert_eq!(w.model_asked("sort").as_deref(), Some("sonnet"));
}
