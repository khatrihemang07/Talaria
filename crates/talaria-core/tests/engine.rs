//! The engine, driven through `api::dispatch` with made-up modules.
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
    AppError, Caller, Change, Changes, ComingUp, Device, Engine, ErrorCode, Figure,
    HomeContribution, Manifest, Module, ModuleContext, Now, Platform, PrerequisiteDef,
    SettingControl, SettingDef, Timed, Touched, WaitingItem, api,
};

#[derive(Default)]
struct Fake {
    id: &'static str,
    needs: Option<&'static str>,
    fail_start: Arc<AtomicUsize>,
    waiting_at: &'static str,
    ctx: Option<ModuleContext>,
}

impl Module for Fake {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: self.id,
            name: self.id,
            description: "A module for tests",
            prerequisites: self
                .needs
                .map(|id| PrerequisiteDef {
                    id,
                    label: "A magic key",
                })
                .into_iter()
                .collect(),
            contract: "",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[],
            settings: vec![SettingDef {
                key: "loud".into(),
                label: "Loud".into(),
                help: None,
                group: None,
                control: SettingControl::Toggle { default: false },
            }],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        if self.fail_start.load(Ordering::SeqCst) > 0 {
            self.fail_start.fetch_sub(1, Ordering::SeqCst);
            return Err(AppError::new(ErrorCode::Io, "The disk is asleep."));
        }
        fs::write(ctx.data_dir().join("kept"), "x").unwrap();
        self.ctx = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        Ok(HomeContribution {
            waiting: vec![Timed {
                at: self.waiting_at.into(),
                value: WaitingItem {
                    item: talaria_core::ItemRef::new(self.id, "1"),
                    title: format!("{} waits", self.id),
                    subtitle: String::new(),
                    since: "today".into(),
                    action: "Go".into(),
                    quick_act: None,
                },
            }],
            figures: vec![Figure {
                value: "1".into(),
                unit: self.id.into(),
                detail: None,
                bar: None,
                link: None,
            }],
            coming_up: vec![ComingUp {
                date: if self.id == "alpha" {
                    "2027-01-02"
                } else {
                    "2027-01-01"
                }
                .into(),
                title: self.id.into(),
                item: None,
            }],
            ..HomeContribution::default()
        })
    }

    fn query(&self, name: &str, _input: Value) -> Result<Value, AppError> {
        match name {
            "boom" => panic!("kaboom"),
            "missing" => Err(AppError::not_found("No such thing.")),
            "settings" => Ok(serde_json::to_value(self.ctx.as_ref().unwrap().settings()).unwrap()),
            _ => Ok(json!(self.id)),
        }
    }

    fn act(&mut self, _name: &str, _input: Value) -> Result<Change, AppError> {
        self.ctx.as_ref().unwrap().changed();
        Ok(Change {
            message: "Done.".into(),
            undo: Some("t".into()),
            title: "Did".into(),
            detail: String::new(),
            item: None,
        })
    }
}

fn fake(id: &'static str) -> Box<Fake> {
    Box::new(Fake {
        id,
        waiting_at: "2026-01-01T09:00",
        ..Fake::default()
    })
}

fn open_with(dir: &Path, modules: Vec<Box<dyn Module>>) -> Engine {
    let device = Device {
        version: "9.9.9".into(),
        sandbox: true,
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
    Engine::new(dir, modules, device).unwrap()
}

fn open(dir: &Path) -> Engine {
    open_with(dir, vec![fake("alpha"), fake("beta")])
}

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

fn refuse(engine: &Engine, method: &str, params: Value) -> AppError {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap_err()
}

fn enable(engine: &Engine, id: &str) -> Value {
    call(
        engine,
        "module_set_enabled",
        json!({"id": id, "enabled": true}),
    )
}

fn statuses(engine: &Engine) -> Vec<Value> {
    call(engine, "modules_list", Value::Null)
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["status"]["state"].clone())
        .collect()
}

fn query(engine: &Engine, module: &str, name: &str) -> Result<Value, AppError> {
    api::dispatch(
        engine,
        &Caller::here(engine),
        "module_query",
        json!({"module": module, "name": name, "input": null}),
    )
}

#[test]
fn modules_are_off_until_turned_on() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    assert_eq!(statuses(&engine), ["off", "off"]);
    assert_eq!(call(&engine, "home", Value::Null)["waiting"], json!([]));
    assert_eq!(
        query(&engine, "alpha", "x").unwrap_err().code,
        ErrorCode::Validation
    );
    let info = call(&engine, "engine_info", Value::Null);
    assert_eq!(info["status"], json!({"state": "ready"}));
    assert_eq!(info["deviceName"], "Test Mac");
    assert_eq!(info["platform"], "macos");
    assert_eq!(info["notice"], Value::Null);
}

#[test]
fn unknown_methods_modules_and_parameters_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    assert_eq!(
        refuse(&engine, "nope", Value::Null).code,
        ErrorCode::NotFound
    );
    assert_eq!(
        refuse(&engine, "module_settings_get", json!({"id": "x"})).code,
        ErrorCode::NotFound
    );
    assert_eq!(
        refuse(&engine, "module_set_enabled", json!({"id": 1})).code,
        ErrorCode::Validation
    );
    assert_eq!(
        refuse(&engine, "home", json!({"extra": 1})).code,
        ErrorCode::Validation
    );
}

#[test]
fn an_unmet_prerequisite_blocks_with_a_readable_reason() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open_with(
        dir.path(),
        vec![Box::new(Fake {
            id: "Gate",
            needs: Some("key"),
            ..Fake::default()
        })],
    );
    let error = refuse(
        &engine,
        "module_set_enabled",
        json!({"id": "Gate", "enabled": true}),
    );
    assert_eq!(error.code, ErrorCode::Prerequisite);
    assert_eq!(error.message, "Gate needs a magic key.");
    let listed = call(&engine, "modules_list", Value::Null);
    assert_eq!(
        listed[0]["prerequisites"],
        json!([{"id": "key", "label": "A magic key", "met": false}])
    );
    assert_eq!(listed[0]["status"], json!({"state": "off"}));
}

#[test]
fn a_failing_start_is_contained_and_enabling_again_retries() {
    let dir = tempfile::tempdir().unwrap();
    let flaky = Box::new(Fake {
        id: "alpha",
        fail_start: Arc::new(1.into()),
        ..Fake::default()
    });
    let engine = open_with(dir.path(), vec![flaky, fake("beta")]);
    let listed = enable(&engine, "alpha");
    assert_eq!(
        listed[0]["status"],
        json!({"state": "failed", "reason": "The disk is asleep."})
    );
    enable(&engine, "beta");
    assert_eq!(query(&engine, "beta", "x").unwrap(), "beta");
    assert_eq!(
        enable(&engine, "alpha")[0]["status"],
        json!({"state": "on"})
    );
}

#[test]
fn a_panicking_query_fails_only_its_module() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    enable(&engine, "alpha");
    enable(&engine, "beta");
    assert_eq!(
        query(&engine, "alpha", "missing").unwrap_err().code,
        ErrorCode::NotFound
    );
    assert_eq!(statuses(&engine), ["on", "on"]);
    let error = query(&engine, "alpha", "boom").unwrap_err();
    assert_eq!(error.code, ErrorCode::ModuleFailed);
    assert_eq!(error.message, "alpha stopped unexpectedly.");
    assert_eq!(statuses(&engine), ["failed", "on"]);
    assert_eq!(query(&engine, "beta", "x").unwrap(), "beta");
    assert_eq!(
        call(&engine, "home", Value::Null)["waiting"][0]["title"],
        "beta waits"
    );
    enable(&engine, "alpha");
    assert_eq!(query(&engine, "alpha", "x").unwrap(), "alpha");
}

#[test]
fn enabled_modules_and_settings_survive_a_restart_and_disabling() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    assert!(engine.first_launch());
    enable(&engine, "alpha");
    call(
        &engine,
        "module_setting_set",
        json!({"id": "alpha", "key": "loud", "value": true}),
    );
    call(
        &engine,
        "settings_set",
        json!({"patch": {"sidebarWidth": 300, "theme": "dark"}}),
    );
    engine.shutdown();

    let engine = open(dir.path());
    assert!(!engine.first_launch());
    assert_eq!(statuses(&engine), ["on", "off"]);
    let core = call(&engine, "settings_get", Value::Null);
    assert_eq!(core["sidebarWidth"], 300);
    assert_eq!(core["theme"], "dark");
    assert_eq!(core["scene"], "follow");
    assert_eq!(
        query(&engine, "alpha", "settings").unwrap(),
        json!({"loud": true})
    );

    call(
        &engine,
        "module_set_enabled",
        json!({"id": "alpha", "enabled": false}),
    );
    assert_eq!(
        call(&engine, "module_settings_get", json!({"id": "alpha"})),
        json!({"loud": true})
    );
    assert!(dir.path().join("modules/alpha/kept").exists());
    assert_eq!(statuses(&open(dir.path())), ["off", "off"]);
}

#[test]
fn removing_data_clears_folder_and_settings_and_leaves_it_off() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    enable(&engine, "alpha");
    call(
        &engine,
        "module_setting_set",
        json!({"id": "alpha", "key": "loud", "value": true}),
    );
    let outcome = call(&engine, "module_data_remove", json!({"id": "alpha"}));
    assert_eq!(
        outcome,
        json!({"message": "alpha data removed.", "undo": null})
    );
    assert_eq!(statuses(&engine), ["off", "off"]);
    assert!(!dir.path().join("modules/alpha").exists());
    assert_eq!(
        call(&engine, "module_settings_get", json!({"id": "alpha"})),
        json!({"loud": false})
    );
}

#[test]
fn settings_saved_without_a_usable_text_size_load_as_standard() {
    for core in [
        "theme = \"dark\"\n",
        "theme = \"dark\"\ntextSize = \"enormous\"\n",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        fs::write(&file, format!("version = 1\n[core]\n{core}")).unwrap();
        let engine = open(dir.path());
        let settings = call(&engine, "settings_get", Value::Null);
        assert_eq!(settings["textSize"], "standard", "{core}");
        assert_eq!(settings["theme"], "dark", "{core}");
    }
}

#[test]
fn the_text_size_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let patch = json!({"patch": {"textSize": "extra_large"}});
    call(&open(dir.path()), "settings_set", patch);
    let settings = call(&open(dir.path()), "settings_get", Value::Null);
    assert_eq!(settings["textSize"], "extra_large");
}

#[test]
fn invalid_settings_are_refused_and_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    for patch in [
        json!({"sidebarWidth": 199}),
        json!({"sidebarWidth": 341}),
        json!({"theme": "purple"}),
        json!({"nope": 1}),
        json!({"theme": "dark", "sidebarWidth": 9}),
    ] {
        let error = refuse(&engine, "settings_set", json!({"patch": patch}));
        assert_eq!(error.code, ErrorCode::Validation, "{patch}");
    }
    assert_eq!(
        call(&engine, "settings_get", Value::Null)["theme"],
        "system"
    );
    for (key, value) in [("loud", json!("yes")), ("quiet", json!(true))] {
        let params = json!({"id": "alpha", "key": key, "value": value});
        assert_eq!(
            refuse(&engine, "module_setting_set", params).code,
            ErrorCode::Validation
        );
    }
    call(
        &engine,
        "settings_set",
        json!({"patch": {"sidebarWidth": 200}}),
    );
    call(
        &engine,
        "settings_set",
        json!({"patch": {"sidebarWidth": 340}}),
    );
}

#[test]
fn a_damaged_settings_file_is_set_aside_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("settings.toml"), "not = [toml").unwrap();
    let engine = open(dir.path());
    assert!(!engine.first_launch());
    // Nor is the next launch a first one, even if nothing was changed in between.
    assert!(!open(dir.path()).first_launch());
    let notice = call(&engine, "engine_info", Value::Null)["notice"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(notice.contains("settings.damaged-"), "{notice}");
    let kept: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.starts_with("settings.damaged-"))
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        fs::read_to_string(dir.path().join(&kept[0])).unwrap(),
        "not = [toml"
    );
    call(
        &engine,
        "settings_set",
        json!({"patch": {"theme": "light"}}),
    );
}

#[test]
fn a_newer_settings_file_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let newer = "version = 2\n[core]\ntheme = \"dark\"\n";
    fs::write(dir.path().join("settings.toml"), newer).unwrap();
    let engine = open(dir.path());
    assert!(call(&engine, "engine_info", Value::Null)["notice"].is_string());
    assert_eq!(call(&engine, "settings_get", Value::Null)["theme"], "dark");
    for (method, params) in [
        ("settings_set", json!({"patch": {"theme": "light"}})),
        (
            "module_set_enabled",
            json!({"id": "alpha", "enabled": true}),
        ),
        ("module_data_remove", json!({"id": "alpha"})),
    ] {
        assert_eq!(
            refuse(&engine, method, params).code,
            ErrorCode::Io,
            "{method}"
        );
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("settings.toml")).unwrap(),
        newer
    );
}

#[test]
fn unknown_keys_and_tables_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[core]\nfuture = 7\n[alpha]\nmystery = \"m\"\n[gone]\nenabled = true\n",
    )
    .unwrap();
    let engine = open(dir.path());
    call(
        &engine,
        "settings_set",
        json!({"patch": {"theme": "light"}}),
    );
    enable(&engine, "alpha");
    let text = fs::read_to_string(dir.path().join("settings.toml")).unwrap();
    for kept in [
        "future = 7",
        "mystery = \"m\"",
        "[gone]",
        "theme = \"light\"",
    ] {
        assert!(text.contains(kept), "{kept} missing from {text}");
    }
}

#[test]
fn home_merges_modules_in_time_and_user_order() {
    let dir = tempfile::tempdir().unwrap();
    let later = Box::new(Fake {
        id: "alpha",
        waiting_at: "2026-01-02T09:00",
        ..Fake::default()
    });
    let engine = open_with(dir.path(), vec![later, fake("beta")]);
    enable(&engine, "alpha");
    enable(&engine, "beta");
    let home = call(&engine, "home", Value::Null);
    assert_eq!(home["now"], json!({"date": "2026-12-26", "time": "10:20"}));
    assert_eq!(home["waiting"][0]["title"], "beta waits");
    assert_eq!(home["waiting"][1]["title"], "alpha waits");
    assert_eq!(home["figures"][0]["module"], "alpha");
    assert_eq!(home["comingUp"][0]["title"], "beta");
    call(
        &engine,
        "settings_set",
        json!({"patch": {"figuresOrder": ["beta"]}}),
    );
    let home = call(&engine, "home", Value::Null);
    assert_eq!(home["figures"][0]["module"], "beta");
    assert_eq!(home["figures"][1]["module"], "alpha");
}

#[test]
fn a_change_reaches_the_listener_which_may_call_back() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(dir.path()));
    enable(&engine, "alpha");
    let heard = Arc::new(AtomicUsize::new(0));
    let (count, weak) = (heard.clone(), Arc::downgrade(&engine));
    engine.on_change(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        if let Some(engine) = weak.upgrade() {
            api::dispatch(&engine, &Caller::here(&engine), "home", Value::Null).unwrap();
        }
    });
    let outcome = call(
        &engine,
        "module_act",
        json!({"module": "alpha", "name": "go", "input": {}}),
    );
    assert_eq!(outcome["undo"], json!({"module": "alpha", "token": "t"}));
    assert!(heard.load(Ordering::SeqCst) >= 1);
}

fn open_phone(dir: &Path) -> Engine {
    let device = Device {
        version: "9.9.9".into(),
        sandbox: false,
        device_name: "Test Phone".into(),
        platform: Platform::Android,
        can_be_engine: false,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    Engine::new(dir, vec![fake("alpha")], device).unwrap()
}

#[test]
fn a_device_that_cannot_be_the_engine_opens_but_runs_no_module() {
    let dir = tempfile::tempdir().unwrap();
    // Even a module recorded as on is not started.
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[alpha]\nenabled = true\n",
    )
    .unwrap();
    let phone = open_phone(dir.path());
    let info = call(&phone, "engine_info", Value::Null);
    assert_eq!(info["status"], json!({"state": "no_engine"}));
    assert_eq!(info["platform"], "android");
    assert_eq!(statuses(&phone), ["off"]);
    let home = call(&phone, "home", Value::Null);
    for list in ["waiting", "figures", "fresh", "comingUp", "activity"] {
        assert_eq!(home[list], json!([]), "{list}");
    }
    let act = json!({"module": "alpha", "name": "go", "input": null});
    for (method, params) in [
        (
            "module_set_enabled",
            json!({"id": "alpha", "enabled": true}),
        ),
        ("module_query", act.clone()),
        ("module_act", act),
        ("undo", json!({"undo": {"module": "alpha", "token": "t"}})),
    ] {
        let error = refuse(&phone, method, params);
        assert_eq!(error.code, ErrorCode::Prerequisite, "{method}");
        assert!(
            error.message.contains("not connected to an engine"),
            "{method}"
        );
    }
    call(&phone, "settings_set", json!({"patch": {"theme": "dark"}}));
    assert_eq!(
        call(&open_phone(dir.path()), "settings_get", Value::Null)["theme"],
        "dark"
    );
}

/// Says something changed from its own thread while it is being read.
struct Chatty {
    ask: Option<mpsc::Sender<()>>,
    said: Arc<Mutex<mpsc::Receiver<()>>>,
    hear: mpsc::Sender<()>,
}

impl Module for Chatty {
    fn manifest(&self) -> Manifest {
        Fake {
            id: "chatty",
            ..Fake::default()
        }
        .manifest()
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        let (ask, asked) = mpsc::channel::<()>();
        let done = self.hear.clone();
        std::thread::spawn(move || {
            for () in asked {
                ctx.changed();
                if done.send(()).is_err() {
                    break;
                }
            }
        });
        self.ask = Some(ask);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        self.ask = None;
        Ok(())
    }

    fn query(&self, _name: &str, _input: Value) -> Result<Value, AppError> {
        if let Some(ask) = &self.ask {
            ask.send(()).unwrap();
        }
        // Returns while the thread may still be signalling.
        let _ = self.said.lock().unwrap().try_recv();
        Ok(Value::Null)
    }
}

#[test]
fn no_change_signalled_from_a_module_thread_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let (hear, said) = mpsc::channel();
    let said = Arc::new(Mutex::new(said));
    let chatty = Chatty {
        ask: None,
        said: said.clone(),
        hear,
    };
    let engine = open_with(dir.path(), vec![Box::new(chatty)]);
    enable(&engine, "chatty");
    let heard = Arc::new(AtomicUsize::new(0));
    let count = heard.clone();
    engine.on_change(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    for round in 1..=20_000 {
        query(&engine, "chatty", "x").unwrap();
        // The query may already have taken the acknowledgement.
        let _ = said
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_micros(200));
        let mut waited = 0;
        while heard.load(Ordering::SeqCst) < round {
            std::thread::sleep(Duration::from_millis(1));
            waited += 1;
            assert!(waited < 1000, "change {round} was lost");
        }
    }
}

#[test]
fn data_that_cannot_be_deleted_still_leaves_the_module_off() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    enable(&engine, "alpha");
    call(
        &engine,
        "module_setting_set",
        json!({"id": "alpha", "key": "loud", "value": true}),
    );
    // A file where the folder should be cannot be removed as a folder.
    let folder = dir.path().join("modules/alpha");
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "in the way").unwrap();
    let heard = Arc::new(AtomicUsize::new(0));
    let count = heard.clone();
    engine.on_change(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let error = refuse(&engine, "module_data_remove", json!({"id": "alpha"}));
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(
        error.message,
        "alpha is off, but its data could not be removed."
    );
    assert!(heard.load(Ordering::SeqCst) >= 1);
    assert_eq!(statuses(&engine), ["off", "off"]);
    assert_eq!(statuses(&open(dir.path())), ["off", "off"]);
}

#[test]
fn unknown_top_level_values_are_kept_but_a_known_section_of_the_wrong_type_is_damage() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    fs::write(
        &file,
        "version = 1\nnote = \"hi\"\nflag = true\nlist = [1]\n[core]\ntheme = \"dark\"\n",
    )
    .unwrap();
    let engine = open(dir.path());
    assert_eq!(
        call(&engine, "engine_info", Value::Null)["notice"],
        Value::Null
    );
    call(
        &engine,
        "settings_set",
        json!({"patch": {"sidebarWidth": 300}}),
    );
    let text = fs::read_to_string(&file).unwrap();
    for kept in [
        "note = \"hi\"",
        "flag = true",
        "list = [1]",
        "theme = \"dark\"",
    ] {
        assert!(text.contains(kept), "{kept} missing from {text}");
    }
    for damaged in [
        "version = 1\ncore = 5\n",
        "version = 1\nalpha = \"on\"\n",
        "note = \"hi\"\n",
    ] {
        fs::write(&file, damaged).unwrap();
        let notice = call(&open(dir.path()), "engine_info", Value::Null)["notice"].clone();
        assert!(notice.is_string(), "{damaged}");
    }
}

/// Keeps what the listener is told, and hands it over.
fn heard(engine: &Engine) -> impl Fn() -> Vec<Touched> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    engine.on_change(move |touched| kept.lock().unwrap().push(touched));
    move || std::mem::take(&mut *told.lock().unwrap())
}

#[test]
fn a_change_says_whose_data_it_touched() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let heard = heard(&engine);

    enable(&engine, "alpha");
    assert_eq!(heard(), [Touched::Everything]);

    // The module says so itself, and the engine once the action is stored.
    let act = json!({"module": "alpha", "name": "go", "input": {}});
    let outcome = call(&engine, "module_act", act);
    assert_eq!(heard(), [Touched::Module("alpha"); 2]);
    // Also when it cannot be: the entry of it is in Activity.
    refuse(&engine, "undo", json!({"undo": outcome["undo"]}));
    assert_eq!(heard(), [Touched::Module("alpha")]);

    call(&engine, "settings_set", json!({"patch": {"theme": "dark"}}));
    assert_eq!(heard(), [Touched::Everything]);
    call(
        &engine,
        "module_setting_set",
        json!({"id": "alpha", "key": "loud", "value": true}),
    );
    assert_eq!(heard(), [Touched::Everything]);
    call(&engine, "module_data_remove", json!({"id": "alpha"}));
    assert_eq!(heard(), [Touched::Everything]);
}

#[test]
fn a_module_that_fails_may_have_changed_anything() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    enable(&engine, "alpha");
    let heard = heard(&engine);
    query(&engine, "alpha", "boom").unwrap_err();
    assert_eq!(heard(), [Touched::Everything]);
}

#[test]
fn changes_heard_together_add_up() {
    let mut changes = Changes::default();
    assert!(changes.is_empty());
    changes.merge(&Touched::Module("mail").into());
    changes.merge(&Touched::Module("apply").into());
    changes.merge(&Touched::Module("mail").into());
    assert_eq!(
        serde_json::to_value(&changes).unwrap(),
        json!({"modules": ["apply", "mail"]})
    );
    changes.merge(&Touched::Everything.into());
    changes.merge(&Touched::Module("mail").into());
    assert_eq!(
        serde_json::to_value(&changes).unwrap(),
        json!({"modules": null})
    );
}

/// Takes as long to start as the test likes, and says when it was asked to.
struct Slow {
    id: &'static str,
    entered: mpsc::Sender<&'static str>,
    go: mpsc::Receiver<()>,
}

impl Module for Slow {
    fn manifest(&self) -> Manifest {
        fake(self.id).manifest()
    }

    fn start(&mut self, _ctx: ModuleContext) -> Result<(), AppError> {
        self.entered.send(self.id).unwrap();
        self.go.recv_timeout(Duration::from_secs(10)).unwrap();
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn query(&self, _name: &str, _input: Value) -> Result<Value, AppError> {
        Ok(json!(self.id))
    }
}

/// An engine with `ids` turned on and no module started yet.
fn unstarted(
    dir: &Path,
    ids: &[&'static str],
) -> (
    Arc<Engine>,
    mpsc::Receiver<&'static str>,
    Vec<mpsc::Sender<()>>,
) {
    let mut on = String::from("version = 1\n");
    for id in ids {
        on.extend(["[", id, "]\nenabled = true\n"]);
    }
    fs::write(dir.join("settings.toml"), on).unwrap();
    let (entered, starts) = mpsc::channel();
    let mut release = Vec::new();
    let modules = ids
        .iter()
        .map(|&id| {
            let (go, wait) = mpsc::channel();
            release.push(go);
            let entered = entered.clone();
            Box::new(Slow {
                id,
                entered,
                go: wait,
            }) as Box<dyn Module>
        })
        .collect();
    let device = Device {
        version: "9.9.9".into(),
        sandbox: true,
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
    let engine = Engine::open(dir, modules, device).unwrap();
    (Arc::new(engine), starts, release)
}

fn start_behind(engine: &Arc<Engine>) -> std::thread::JoinHandle<()> {
    let engine = engine.clone();
    std::thread::spawn(move || engine.start_modules())
}

const SOON: Duration = Duration::from_secs(5);

#[test]
fn settings_do_not_wait_for_the_modules_and_what_needs_them_does() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, starts, release) = unstarted(dir.path(), &["alpha"]);
    let heard = heard(&engine);
    let starting = start_behind(&engine);
    starts.recv_timeout(SOON).unwrap();

    assert!(!engine.started());
    call(&engine, "engine_info", Value::Null);
    call(&engine, "settings_get", Value::Null);
    call(&engine, "settings_set", json!({"patch": {"theme": "dark"}}));
    call(&engine, "activity_page", Value::Null);
    call(&engine, "module_settings_get", json!({"id": "alpha"}));

    let (answered, answer) = mpsc::channel();
    let asking = engine.clone();
    std::thread::spawn(move || answered.send(query(&asking, "alpha", "x")).unwrap());
    assert!(
        answer.recv_timeout(Duration::from_millis(100)).is_err(),
        "it did not wait"
    );
    heard();
    release[0].send(()).unwrap();
    assert_eq!(answer.recv_timeout(SOON).unwrap().unwrap(), json!("alpha"));
    starting.join().unwrap();
    assert!(engine.started());
    assert_eq!(statuses(&engine), ["on"]);
    assert_eq!(heard(), [Touched::Everything]);
}

#[test]
fn modules_start_side_by_side() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, starts, release) = unstarted(dir.path(), &["alpha", "beta"]);
    let starting = start_behind(&engine);
    // Both are asked before either has finished.
    let mut asked = [
        starts.recv_timeout(SOON).unwrap(),
        starts.recv_timeout(SOON).unwrap(),
    ];
    asked.sort_unstable();
    assert_eq!(asked, ["alpha", "beta"]);
    for go in release {
        go.send(()).unwrap();
    }
    starting.join().unwrap();
    assert_eq!(statuses(&engine), ["on", "on"]);
}

#[test]
fn a_module_that_panics_as_it_starts_is_failed_and_holds_up_nobody() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, _starts, release) = unstarted(dir.path(), &["alpha", "beta"]);
    let mut release = release.into_iter();
    // Its start panics on finding nobody to let it go.
    drop(release.next());
    release.next().unwrap().send(()).unwrap();
    engine.start_modules();
    assert_eq!(statuses(&engine), ["failed", "on"]);
}

#[test]
fn quitting_while_the_modules_start_stops_them_all() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, starts, release) = unstarted(dir.path(), &["alpha"]);
    let starting = start_behind(&engine);
    starts.recv_timeout(SOON).unwrap();
    let quitting = engine.clone();
    let quit = std::thread::spawn(move || quitting.shutdown());
    release[0].send(()).unwrap();
    quit.join().unwrap();
    starting.join().unwrap();
    assert_eq!(statuses(&engine), ["off"]);
}

#[test]
fn an_engine_quit_before_it_started_starts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, starts, _release) = unstarted(dir.path(), &["alpha"]);
    engine.shutdown();
    engine.start_modules();
    assert!(starts.try_recv().is_err());
    assert_eq!(statuses(&engine), ["off"]);
}
