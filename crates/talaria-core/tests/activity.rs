//! Activity, driven through `api::dispatch` with a made-up module.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::unnecessary_box_returns)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{
    AppError, Asker, Caller, Change, Device, Engine, ErrorCode, ItemRef, Manifest, Module,
    ModuleContext, Note, Now, Platform, SettingControl, SettingDef, api,
};

/// What the test can see of, and hold up in, the made-up module.
#[derive(Clone, Default)]
struct Probe {
    /// How often `act` and `undo` ran.
    ran: Arc<AtomicUsize>,
    /// Told when `wait` has started; `wait` returns when something arrives on the gate.
    entered: Arc<Mutex<Option<mpsc::Sender<()>>>>,
    gate: Arc<Mutex<Option<mpsc::Receiver<()>>>>,
    ctx: Arc<Mutex<Option<ModuleContext>>>,
    /// Who asked for the last action.
    asker: Arc<Mutex<Option<Asker>>>,
}

impl Probe {
    /// Makes `wait` block; returns (told when it is inside, lets it go).
    fn hold(&self) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered, inside) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        *self.entered.lock().unwrap() = Some(entered);
        *self.gate.lock().unwrap() = Some(gate);
        (inside, release)
    }

    fn ran(&self) -> usize {
        self.ran.load(Ordering::SeqCst)
    }

    fn note(&self, kind: &str, title: &str, detail: &str, failed: bool) {
        let ctx = self.ctx.lock().unwrap().clone().unwrap();
        ctx.record(Note {
            kind: kind.into(),
            title: title.into(),
            detail: detail.into(),
            item: None,
            failed,
        })
        .unwrap();
    }
}

struct Fake {
    id: &'static str,
    name: &'static str,
    survives: bool,
    probe: Probe,
    made: usize,
}

impl Module for Fake {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: self.id,
            name: self.name,
            description: "A module for tests",
            prerequisites: Vec::new(),
            settings: vec![SettingDef {
                key: "signature".into(),
                label: "Signature".into(),
                help: None,
                group: None,
                control: SettingControl::Text {
                    default: String::new(),
                    multiline: false,
                    placeholder: None,
                },
            }],
            contract: "abc",
            undo_survives_restart: self.survives,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        *self.probe.ctx.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        self.probe.ran.fetch_add(1, Ordering::SeqCst);
        let ctx = self.probe.ctx.lock().unwrap().clone();
        *self.probe.asker.lock().unwrap() = ctx.and_then(|c| c.asker());
        match name {
            "refuse" => return Err(AppError::validation("Not like that.")),
            "lost" => return Err(AppError::not_found("It is gone.")),
            "locked" => {
                return Err(AppError::new(
                    ErrorCode::Prerequisite,
                    "Something is missing.",
                ));
            }
            "no_ai" => return Err(AppError::new(ErrorCode::Ai, "AI is resting.")),
            "break" => return Err(AppError::new(ErrorCode::Io, "The disk is asleep.")),
            "spill" => return Err(AppError::io("The disk is full.", "zebra-detail")),
            "panic" => panic!("kaboom"),
            "wait" => {
                if let Some(entered) = self.probe.entered.lock().unwrap().take() {
                    entered.send(()).unwrap();
                }
                let gate = self.probe.gate.lock().unwrap().take();
                if let Some(gate) = gate {
                    // A dropped sender releases it too.
                    let _ = gate.recv();
                }
            }
            _ => {}
        }
        self.made += 1;
        let subject = input["subject"].as_str().unwrap_or("a thing").to_string();
        Ok(Change {
            message: format!("Did {subject}."),
            undo: Some(if name == "once" {
                "gone".into()
            } else {
                format!("t{}", self.made)
            }),
            title: "Did".into(),
            detail: subject,
            item: Some(ItemRef::new(self.id, "7")),
        })
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        self.probe.ran.fetch_add(1, Ordering::SeqCst);
        if token == "gone" {
            return Err(AppError::not_found("That can no longer be undone."));
        }
        Ok(Change {
            message: "Undone.".into(),
            undo: None,
            title: "Undone".into(),
            detail: String::new(),
            item: None,
        })
    }
}

fn fake(id: &'static str, name: &'static str, probe: &Probe) -> Box<Fake> {
    Box::new(Fake {
        id,
        name,
        survives: false,
        probe: probe.clone(),
        made: 0,
    })
}

fn device(date: &'static str) -> Device {
    Device {
        version: "9.9.9".into(),
        sandbox: false,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(move || Now {
            date: date.into(),
            time: "10:20".into(),
        }),
    }
}

fn open_on(dir: &Path, date: &'static str, probe: &Probe) -> Engine {
    let modules: Vec<Box<dyn Module>> = vec![
        fake("alpha", "Alpha", probe),
        fake("beta", "Beta", &Probe::default()),
    ];
    Engine::new(dir, modules, device(date)).unwrap()
}

fn open(dir: &Path, probe: &Probe) -> Engine {
    open_on(dir, "2026-12-26", probe)
}

fn phone(request: &str) -> Caller {
    Caller {
        device_id: Some("d1".into()),
        device: "Test Phone".into(),
        request: Some(request.into()),
    }
}

fn run(engine: &Engine, caller: &Caller, method: &str, params: Value) -> Result<Value, AppError> {
    api::dispatch(engine, caller, method, params)
}

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    run(engine, &Caller::here(engine), method, params).unwrap()
}

fn params(name: &str, subject: &str) -> Value {
    json!({"module": "alpha", "name": name, "input": {"subject": subject}})
}

fn act(engine: &Engine, caller: &Caller, name: &str) -> Result<Value, AppError> {
    run(engine, caller, "module_act", params(name, "a thing"))
}

fn enable(engine: &Engine, id: &str) {
    call(
        engine,
        "module_set_enabled",
        json!({"id": id, "enabled": true}),
    );
}

/// A new folder with both modules on, and no entries about that.
fn ready(probe: &Probe) -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[alpha]\nenabled = true\n[beta]\nenabled = true\n",
    )
    .unwrap();
    let engine = open(dir.path(), probe);
    (dir, engine)
}

fn page(engine: &Engine, filter: Value) -> Value {
    call(engine, "activity_page", filter)
}

fn entries(engine: &Engine) -> Vec<Value> {
    page(engine, Value::Null)["entries"]
        .as_array()
        .unwrap()
        .clone()
}

/// One line per entry, newest first.
fn lines(engine: &Engine) -> Vec<String> {
    entries(engine)
        .iter()
        .map(|e| {
            format!(
                "{} | {} | {}",
                e["title"].as_str().unwrap(),
                e["detail"].as_str().unwrap(),
                e["state"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn every_changing_method_leaves_one_entry_with_its_device() {
    let probe = Probe::default();
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path(), &probe);
    enable(&engine, "alpha");
    call(
        &engine,
        "settings_set",
        json!({"patch": {"scene": "dusk", "menuBarIcon": true, "theme": "dark"}}),
    );
    call(
        &engine,
        "module_setting_set",
        json!({"id": "alpha", "key": "signature", "value": "Sam"}),
    );
    run(
        &engine,
        &phone("r1"),
        "module_act",
        params("go", "the post"),
    )
    .unwrap();
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "alpha", "enabled": false}),
    );
    assert_eq!(
        lines(&engine),
        [
            "Alpha | Turned off | done",
            "Did | the post | done",
            "Alpha settings | Signature changed | done",
            "Talaria settings | Menu bar icon changed, Landscape changed | done",
            "Alpha | Turned on | done",
        ]
    );
    let all = entries(&engine);
    assert_eq!(all[1]["device"], "Test Phone");
    assert_eq!(all[1]["here"], false);
    assert_eq!(all[1]["module"], "alpha");
    assert_eq!(all[1]["item"], json!({"module": "alpha", "id": "7"}));
    assert_eq!(all[1]["at"], "2026-12-26T10:20");
    assert_eq!(all[1]["count"], 1);
    assert_eq!(all[1]["undoneAt"], Value::Null);
    assert_eq!(all[2]["device"], "Test Mac");
    assert_eq!(all[2]["here"], true);
    assert_eq!(all[3]["module"], Value::Null);
}

#[test]
fn reading_and_layout_leave_no_entry() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    for patch in [
        json!({"sidebarWidth": 300}),
        json!({"sidebarCollapsed": true, "figuresCollapsed": true}),
        json!({"theme": "dark"}),
        json!({"textSize": "large"}),
    ] {
        call(&engine, "settings_set", json!({"patch": patch}));
    }
    for method in ["engine_info", "modules_list", "settings_get", "home"] {
        call(&engine, method, Value::Null);
    }
    assert_eq!(entries(&engine), Vec::<Value>::new());
}

#[test]
fn a_refused_change_leaves_no_entry() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    for (name, code) in [
        ("refuse", ErrorCode::Validation),
        ("lost", ErrorCode::NotFound),
        ("locked", ErrorCode::Prerequisite),
    ] {
        assert_eq!(act(&engine, &here, name).unwrap_err().code, code);
    }
    for (method, params) in [
        ("settings_set", json!({"patch": {"scene": "noon"}})),
        (
            "module_setting_set",
            json!({"id": "alpha", "key": "signature", "value": true}),
        ),
        (
            "module_set_enabled",
            json!({"id": "gamma", "enabled": true}),
        ),
        ("devices_list", Value::Null),
        ("device_remove", json!({"id": "d1"})),
    ] {
        assert!(run(&engine, &here, method, params).is_err(), "{method}");
    }
    assert_eq!(entries(&engine), Vec::<Value>::new());
    let refused = run(&engine, &here, "devices_list", Value::Null).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Prerequisite);
    assert_eq!(refused.message, "Devices are not available here.");
}

#[test]
fn a_failure_of_ai_is_kept_but_is_not_the_modules() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    let failed = act(&engine, &here, "no_ai").unwrap_err();
    assert_eq!(failed.code, ErrorCode::Ai);
    assert_eq!(lines(&engine), ["No ai | AI is resting. | failed"]);
    act(&engine, &here, "add").unwrap();
}

#[test]
fn failures_and_panics_are_kept() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    act(&engine, &here, "break").unwrap_err();
    enable(&engine, "alpha");
    act(&engine, &here, "panic").unwrap_err();
    assert_eq!(
        lines(&engine),
        [
            "Panic | Alpha stopped unexpectedly. | failed",
            "Alpha | Turned on | done",
            "Break | The disk is asleep. | failed",
        ]
    );
    assert_eq!(entries(&engine)[0]["undo"], Value::Null);
}

#[test]
fn a_change_cut_short_is_unconfirmed_at_the_next_launch() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    let (inside, release) = probe.hold();
    // Never returns, as when the Mac loses power in the middle of a change.
    std::thread::spawn(move || act(&engine, &phone("r1"), "wait"));
    inside.recv().unwrap();

    let after = Probe::default();
    let engine = open(dir.path(), &after);
    assert_eq!(lines(&engine), ["Wait | Alpha | unconfirmed"]);
    let error = act(&engine, &phone("r1"), "wait").unwrap_err();
    assert_eq!(error.code, ErrorCode::Unconfirmed);
    assert_eq!(
        error.message,
        "Your Mac did not confirm this. Check before trying again."
    );
    assert_eq!(after.ran(), 0);
    std::mem::forget(release);
}

#[test]
fn the_same_number_runs_once_even_after_a_restart() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    let first = act(&engine, &phone("r1"), "go").unwrap();
    assert_eq!(first["undo"], json!({"module": "alpha", "token": "t1"}));
    assert_eq!(act(&engine, &phone("r1"), "go").unwrap(), first);
    assert_eq!(probe.ran(), 1);

    let engine = open(dir.path(), &probe);
    assert_eq!(act(&engine, &phone("r1"), "go").unwrap(), first);
    assert_eq!(probe.ran(), 1);
    assert_eq!(entries(&engine).len(), 1);

    let other = Caller {
        device_id: Some("d2".into()),
        ..phone("r1")
    };
    act(&engine, &other, "go").unwrap();
    assert_eq!(probe.ran(), 2);
    assert_eq!(entries(&engine).len(), 2);
}

/// Long enough for anything that is going to happen; a hang fails here.
const SOON: Duration = Duration::from_secs(5);

/// Runs `work` on its own thread and hands back where its result arrives.
fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> mpsc::Receiver<T> {
    let (send, result) = mpsc::channel();
    std::thread::spawn(move || send.send(work()));
    result
}

#[test]
fn the_same_number_waits_for_the_one_still_running() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let engine = Arc::new(engine);
    let (inside, release) = probe.hold();
    let ask = || {
        let engine = engine.clone();
        start(move || act(&engine, &phone("r1"), "wait").unwrap())
    };
    let first = ask();
    inside.recv_timeout(SOON).unwrap();
    let second = ask();
    // The second must still be waiting.
    assert!(second.recv_timeout(Duration::from_millis(100)).is_err());
    release.send(()).unwrap();
    assert_eq!(
        first.recv_timeout(SOON).unwrap(),
        second.recv_timeout(SOON).unwrap()
    );
    assert_eq!(probe.ran(), 1);
}

#[test]
fn a_panic_in_the_hosts_own_change_is_kept_as_failed_and_frees_whoever_waits() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let engine = Arc::new(engine);
    let note = || Note {
        kind: "device".into(),
        title: "Removed".into(),
        detail: "Test Phone".into(),
        ..Note::default()
    };
    let (entered, inside) = mpsc::channel();
    let (release, gate) = mpsc::channel::<()>();
    let first = {
        let engine = engine.clone();
        start(move || {
            let work = || -> Result<(), AppError> {
                entered.send(()).unwrap();
                gate.recv_timeout(SOON).unwrap();
                panic!("kaboom")
            };
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.recorded(&phone("r1"), note(), work)
            }))
            .is_err()
        })
    };
    inside.recv_timeout(SOON).unwrap();
    let second = {
        let engine = engine.clone();
        start(move || engine.recorded(&phone("r1"), note(), || Ok(())))
    };
    assert!(second.recv_timeout(Duration::from_millis(100)).is_err());
    release.send(()).unwrap();
    assert!(first.recv_timeout(SOON).unwrap());
    // Never told it worked.
    let error = second.recv_timeout(SOON).unwrap().unwrap_err();
    assert_eq!(error.code, ErrorCode::Internal);
    assert_eq!(lines(&engine), ["Removed | Test Phone | failed"]);
}

#[test]
fn an_errors_technical_detail_is_never_stored() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    let error = act(&engine, &phone("r1"), "spill").unwrap_err();
    assert_eq!(error.details.as_deref(), Some("zebra-detail"));
    let again = act(&engine, &phone("r1"), "spill").unwrap_err();
    assert_eq!(again.message, "The disk is full.");
    assert_eq!(again.details, None);
    assert!(stored(dir.path(), "The disk is full."));
    assert!(!stored(dir.path(), "zebra"));
}

#[test]
fn a_slow_change_does_not_hold_up_another_module() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let (inside, release) = probe.hold();
    std::thread::scope(|scope| {
        let slow = scope.spawn(|| act(&engine, &phone("r1"), "wait").unwrap());
        inside.recv().unwrap();
        let params = json!({"module": "beta", "name": "go", "input": {}});
        run(&engine, &phone("r2"), "module_act", params).unwrap();
        assert!(!slow.is_finished());
        release.send(()).unwrap();
    });
}

#[test]
fn a_refusal_can_be_run_again_and_a_failure_is_not() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    act(&engine, &phone("r1"), "refuse").unwrap_err();
    act(&engine, &phone("r1"), "refuse").unwrap_err();
    assert_eq!(probe.ran(), 2);

    let failed = act(&engine, &phone("r2"), "break").unwrap_err();
    let again = act(&engine, &phone("r2"), "break").unwrap_err();
    assert_eq!((again.code, again.message), (failed.code, failed.message));
    assert_eq!(probe.ran(), 3);
}

#[test]
fn a_stored_result_is_kept_for_seven_days() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    let first = act(&engine, &phone("r1"), "go").unwrap();
    let week = open_on(dir.path(), "2027-01-02", &probe);
    assert_eq!(act(&week, &phone("r1"), "go").unwrap(), first);
    let later = open_on(dir.path(), "2027-01-03", &probe);
    let error = act(&later, &phone("r1"), "go").unwrap_err();
    assert_eq!(error.code, ErrorCode::Unconfirmed);
    assert_eq!(probe.ran(), 1);
}

#[test]
fn undo_marks_the_original_and_leaves_no_entry_of_its_own() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let done = act(&engine, &Caller::here(&engine), "go").unwrap();
    assert_eq!(entries(&engine)[0]["undo"], done["undo"]);
    let undo = json!({"undo": done["undo"]});
    let first = run(&engine, &phone("u1"), "undo", undo.clone()).unwrap();
    assert_eq!(first["message"], "Undone.");
    assert_eq!(run(&engine, &phone("u1"), "undo", undo).unwrap(), first);
    assert_eq!(probe.ran(), 2);
    assert_eq!(lines(&engine), ["Did | a thing | done"]);
    assert_eq!(entries(&engine)[0]["undoneAt"], "2026-12-26T10:20");
    assert_eq!(entries(&engine)[0]["undo"], Value::Null);
}

#[test]
fn an_undo_that_is_no_longer_possible_clears_the_offer() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    let done = act(&engine, &here, "once").unwrap();
    let error = run(&engine, &here, "undo", json!({"undo": done["undo"]})).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(lines(&engine), ["Did | a thing | done"]);
    assert_eq!(entries(&engine)[0]["undo"], Value::Null);
    assert_eq!(entries(&engine)[0]["undoneAt"], Value::Null);
}

#[test]
fn tokens_are_dropped_when_a_module_starts_unless_they_survive() {
    for survives in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let start = || {
            let module = Fake {
                survives,
                ..*fake("alpha", "Alpha", &Probe::default())
            };
            Engine::new(dir.path(), vec![Box::new(module)], device("2026-12-26")).unwrap()
        };
        let engine = start();
        enable(&engine, "alpha");
        act(&engine, &Caller::here(&engine), "go").unwrap();
        let engine = start();
        assert_eq!(
            entries(&engine)[0]["undo"].is_object(),
            survives,
            "{survives}"
        );
    }
}

#[test]
fn removing_a_modules_data_removes_its_entries_and_leaves_one() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    act(&engine, &Caller::here(&engine), "go").unwrap();
    let params = json!({"module": "beta", "name": "go", "input": {}});
    call(&engine, "module_act", params);
    let first = call(&engine, "module_data_remove", json!({"id": "alpha"}));
    assert_eq!(first["message"], "Alpha data removed.");
    assert_eq!(
        lines(&engine),
        ["Alpha | Data removed | done", "Did | a thing | done"]
    );
    assert_eq!(entries(&engine)[1]["module"], "beta");
}

#[test]
fn what_a_module_does_by_itself_is_kept_and_repeated_failures_are_counted() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    probe.note("fetch", "Could not check for mail", "No network.", true);
    probe.note("fetch", "Could not check for mail", "Timed out.", true);
    probe.note("fetch", "Could not check for mail", "Timed out.", true);
    assert_eq!(
        lines(&engine),
        ["Could not check for mail | Timed out. | failed"]
    );
    let entry = entries(&engine)[0].clone();
    assert_eq!(entry["count"], 3);
    assert_eq!(entry["module"], "alpha");
    assert_eq!(entry["kind"], "fetch");
    assert_eq!(entry["here"], true);
    assert_eq!(entry["device"], "Test Mac");
    // Something else in between starts a new count.
    probe.note("fetch", "Checked for mail", "2 new", false);
    probe.note("fetch", "Checked for mail", "2 new", false);
    probe.note("fetch", "Could not check for mail", "Timed out.", true);
    let counts: Vec<_> = entries(&engine)
        .iter()
        .map(|e| e["count"].clone())
        .collect();
    assert_eq!(counts, [1, 1, 1, 3]);
}

#[test]
fn the_host_can_note_and_record_what_it_does() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let note = |title: &str| Note {
        kind: "device".into(),
        title: title.into(),
        detail: "Test Phone".into(),
        item: None,
        failed: false,
    };
    engine.note(&Caller::here(&engine), note("Paired")).unwrap();
    let mut ran = 0;
    for _ in 0..2 {
        engine
            .recorded(&phone("r1"), note("Removed"), || {
                ran += 1;
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(ran, 1);
    let refused = engine.recorded(&phone("r2"), note("Never"), || {
        Err(AppError::not_found("No such device."))
    });
    assert_eq!(refused.unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(
        lines(&engine),
        ["Removed | Test Phone | done", "Paired | Test Phone | done"]
    );
    assert_eq!(entries(&engine)[0]["module"], Value::Null);
}

#[test]
fn pages_hold_fifty_newest_first_and_can_be_filtered() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    for n in 1..=60 {
        probe.note("fetch", &format!("Entry {n}"), "plain", false);
    }
    act(&engine, &phone("r1"), "go").unwrap();
    let note = Note {
        kind: "device".into(),
        title: "50% off_peak".into(),
        ..Note::default()
    };
    engine.note(&Caller::here(&engine), note).unwrap();

    let first = page(&engine, Value::Null);
    let rows = first["entries"].as_array().unwrap();
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0]["title"], "50% off_peak");
    assert_eq!(rows[2]["title"], "Entry 60");
    assert_eq!(rows[49]["title"], "Entry 13");
    assert_eq!(first["next"], rows[49]["id"]);
    assert_eq!(first["modules"], json!(["alpha", "talaria"]));
    assert_eq!(first["devices"], json!(["Test Mac", "Test Phone"]));
    let second = page(&engine, json!({"before": first["next"]}));
    assert_eq!(second["entries"].as_array().unwrap().len(), 12);
    assert_eq!(second["entries"][0]["title"], "Entry 12");
    assert_eq!(second["next"], Value::Null);

    let titles = |filter: Value| -> Vec<String> {
        page(&engine, filter)["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(titles(json!({"module": "talaria"})), ["50% off_peak"]);
    assert_eq!(titles(json!({"device": "Test Phone"})), ["Did"]);
    assert_eq!(titles(json!({"words": "%"})), ["50% off_peak"]);
    assert_eq!(titles(json!({"words": "_"})), ["50% off_peak"]);
    // Title, detail, module name and device, in any case.
    assert_eq!(titles(json!({"words": "DID thing alpha phone"})), ["Did"]);
    assert_eq!(titles(json!({"words": "talaria"})), ["50% off_peak"]);
    assert_eq!(
        titles(json!({"words": "did nothing"})),
        Vec::<String>::new()
    );
    assert_eq!(
        titles(json!({"module": "alpha", "words": "7"})),
        [
            "Entry 57", "Entry 47", "Entry 37", "Entry 27", "Entry 17", "Entry 7"
        ]
    );
}

#[test]
fn home_shows_the_newest_five() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    for n in 1..=7 {
        probe.note("fetch", &format!("Entry {n}"), "", false);
    }
    let home = call(&engine, "home", Value::Null);
    let titles: Vec<_> = home["activity"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].clone())
        .collect();
    assert_eq!(
        titles,
        ["Entry 7", "Entry 6", "Entry 5", "Entry 4", "Entry 3"]
    );
}

#[test]
fn a_database_that_cannot_be_opened_is_set_aside_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("activity.db"),
        "not a database ".repeat(100),
    )
    .unwrap();
    let engine = open(dir.path(), &Probe::default());
    let notice = call(&engine, "engine_info", Value::Null)["notice"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(notice.contains("activity.damaged-"), "{notice}");
    let kept = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.starts_with("activity.damaged-"))
        .count();
    assert_eq!(kept, 1);
    enable(&engine, "alpha");
    assert_eq!(lines(&engine), ["Alpha | Turned on | done"]);
}

#[test]
fn a_database_from_a_newer_talaria_is_set_aside_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let newer = rusqlite::Connection::open(dir.path().join("activity.db")).unwrap();
    newer
        .execute_batch("CREATE TABLE later (x); PRAGMA user_version = 2")
        .unwrap();
    drop(newer);
    let engine = open(dir.path(), &Probe::default());
    let notice = call(&engine, "engine_info", Value::Null)["notice"]
        .as_str()
        .unwrap()
        .to_string();
    let name = notice
        .split_whitespace()
        .find(|w| w.starts_with("activity.damaged-"))
        .unwrap()
        .trim_end_matches('.');
    let kept = rusqlite::Connection::open(dir.path().join(name)).unwrap();
    let version: i64 = kept
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);
    assert_eq!(entries(&engine), Vec::<Value>::new());
}

#[test]
fn a_page_can_start_from_an_entry_that_has_since_been_removed() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    let shell = |title: &str| {
        let note = Note {
            kind: "device".into(),
            title: title.into(),
            ..Note::default()
        };
        engine.note(&here, note).unwrap();
    };
    shell("First");
    shell("Second");
    probe.note("fetch", "Of the module", "", false);
    let cursor = entries(&engine)[0]["id"].clone();
    shell("Third");
    call(&engine, "module_data_remove", json!({"id": "alpha"}));
    let older = page(&engine, json!({"before": cursor}));
    let titles: Vec<_> = older["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].clone())
        .collect();
    assert_eq!(titles, ["Second", "First"]);
}

#[test]
fn a_change_that_cannot_be_recorded_is_not_made() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    // Another writer holds the database.
    let other = rusqlite::Connection::open(dir.path().join("activity.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let here = Caller::here(&engine);
    for (method, params) in [
        ("module_act", params("go", "x")),
        ("settings_set", json!({"patch": {"scene": "dusk"}})),
        (
            "module_set_enabled",
            json!({"id": "alpha", "enabled": false}),
        ),
        ("module_data_remove", json!({"id": "alpha"})),
    ] {
        let error = run(&engine, &here, method, params).unwrap_err();
        assert_eq!(error.code, ErrorCode::Io, "{method}");
        assert_eq!(
            error.message,
            "Talaria could not record this, so nothing was changed."
        );
    }
    assert_eq!(probe.ran(), 0);
    assert_eq!(
        call(&engine, "settings_get", Value::Null)["scene"],
        "follow"
    );
    assert_eq!(
        call(&engine, "modules_list", Value::Null)[0]["status"],
        json!({"state": "on"})
    );
    // Layout is not recorded, so it still works.
    call(&engine, "settings_set", json!({"patch": {"theme": "dark"}}));
}

/// Whether any activity file holds `text`.
fn stored(dir: &Path, text: &str) -> bool {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("activity."))
        })
        .any(|p| {
            fs::read(p)
                .unwrap()
                .windows(text.len())
                .any(|w| w == text.as_bytes())
        })
}

#[test]
fn a_settings_value_is_never_stored() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    let set = json!({"id": "alpha", "key": "signature", "value": "zebra-signature"});
    run(&engine, &phone("r1"), "module_setting_set", set.clone()).unwrap();
    let again = run(&engine, &phone("r1"), "module_setting_set", set).unwrap();
    assert_eq!(again, json!({"signature": "zebra-signature"}));
    let patch = json!({"patch": {"figuresOrder": ["zebra-order"]}});
    run(&engine, &phone("r2"), "settings_set", patch).unwrap();
    assert!(stored(dir.path(), "Signature changed"));
    assert!(!stored(dir.path(), "zebra"));
}

#[test]
fn a_module_can_reword_its_own_entry_and_withdraw_the_undo_it_offered() {
    let probe = Probe::default();
    let (_dir, engine) = ready(&probe);
    let here = Caller::here(&engine);
    act(&engine, &here, "send").unwrap();
    let other = json!({"module": "beta", "name": "send", "input": {"subject": "x"}});
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "beta", "enabled": true}),
    );
    call(&engine, "module_act", other);
    let ctx = probe.ctx.lock().unwrap().clone().unwrap();
    let mine = || {
        entries(&engine)
            .into_iter()
            .find(|e| e["module"] == "alpha" && e["kind"] == "action")
            .unwrap()
    };
    let offered = mine()["undo"].clone();

    assert!(ctx.amend("t1", Some("Doing"), false).unwrap());
    assert_eq!(
        (mine()["title"].clone(), mine()["undo"].clone()),
        (json!("Doing"), Value::Null)
    );
    // Withdrawn, not forgotten: it can still be reworded, or offered again.
    assert!(ctx.amend("t1", None, true).unwrap());
    assert_eq!(
        (mine()["title"].clone(), mine()["undo"].clone()),
        (json!("Doing"), offered.clone())
    );
    assert!(!ctx.amend("t9", Some("No such entry"), false).unwrap());
    let beta = entries(&engine)
        .into_iter()
        .find(|e| e["module"] == "beta")
        .unwrap();
    assert_eq!(
        beta["title"], "Did",
        "another module's entry is not its own"
    );
    assert!(!beta["undo"].is_null());
    // An entry already undone is history.
    call(&engine, "undo", json!({ "undo": offered }));
    assert!(!ctx.amend("t1", Some("Again"), true).unwrap());
}

#[test]
fn what_a_module_did_by_itself_can_offer_undo() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[alpha]\nenabled = true\n",
    )
    .unwrap();
    let probe = Probe::default();
    let open = || {
        let mut module = fake("alpha", "Alpha", &probe);
        module.survives = true;
        Engine::new(dir.path(), vec![module], device("2026-12-26")).unwrap()
    };
    let engine = open();
    let ctx = probe.ctx.lock().unwrap().clone().unwrap();
    for (title, token) in [("Counted", "s1"), ("Counted again", "s2")] {
        ctx.record_undoable(
            Note {
                kind: "count".into(),
                title: title.into(),
                detail: "a file".into(),
                item: None,
                failed: false,
            },
            token,
        )
        .unwrap();
    }
    let offered = |engine: &Engine, title: &str| {
        entries(engine)
            .into_iter()
            .find(|e| e["title"] == title)
            .unwrap()["undo"]
            .clone()
    };
    assert_eq!(
        offered(&engine, "Counted"),
        json!({"module": "alpha", "token": "s1"})
    );
    // From a phone, and after a restart.
    let undo = json!({ "undo": offered(&engine, "Counted") });
    run(&engine, &phone("r1"), "undo", undo).unwrap();
    assert_eq!(probe.ran(), 1);
    assert!(offered(&engine, "Counted").is_null());
    drop(engine);
    let engine = open();
    let undo = json!({ "undo": offered(&engine, "Counted again") });
    call(&engine, "undo", undo);
    assert_eq!(probe.ran(), 2);
}

#[test]
fn what_follows_from_a_devices_action_is_recorded_as_that_devices() {
    let probe = Probe::default();
    let (dir, engine) = ready(&probe);
    act(&engine, &phone("r1"), "go").unwrap();
    // Kept as the module keeps its own things, and read back after a restart.
    let asker = probe.asker.lock().unwrap().clone().unwrap();
    let kept = serde_json::to_string(&asker).unwrap();
    let ctx = probe.ctx.lock().unwrap().clone().unwrap();
    assert_eq!(ctx.asker(), None, "only while it is being asked");
    drop(engine);
    let engine = open(dir.path(), &probe);
    let ctx = probe.ctx.lock().unwrap().clone().unwrap();
    let asker: Asker = serde_json::from_str(&kept).unwrap();
    let note = |title: &str| Note {
        kind: "count".into(),
        title: title.into(),
        detail: "a file".into(),
        item: None,
        failed: false,
    };
    ctx.record_for(&asker, note("Followed"), Some("s9"))
        .unwrap();
    ctx.record(note("By itself")).unwrap();
    let entry = |title: &str| {
        entries(&engine)
            .into_iter()
            .find(|e| e["title"] == title)
            .unwrap()
    };
    let followed = entry("Followed");
    assert_eq!(
        (&followed["device"], &followed["here"]),
        (&json!("Test Phone"), &json!(false))
    );
    assert_eq!(followed["undo"], json!({"module": "alpha", "token": "s9"}));
    assert_eq!(entry("By itself")["here"], true);
}
