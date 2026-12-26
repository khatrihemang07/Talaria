//! The whole module, as the app runs it: the engine, the queue, the desk, this reach and the
//! installed `claude`, on the practice pages. It costs money, so it runs only when
//! `TALARIA_REAL_AI=1`. `TALARIA_TRANSCRIPTS=<folder>` keeps what the sessions said.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::{Caller, Device, Engine, Now, Platform, api};

use super::tests::{RESUME, Site, program};
use crate::{Apply, Clock, Setup};

/// An engine with Auto Apply and one Claude connection.
fn engine(data: &Path, logs: &Path) -> Engine {
    let bin = data.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let home = std::env::var("HOME").unwrap();
    let claude = bin.join("claude");
    fs::write(
        &claude,
        format!(
            "#!/bin/bash\nset -o pipefail\n'{home}/.local/bin/claude' \"$@\" | /usr/bin/tee '{}'/$(/bin/date +%s)-$$.jsonl\n",
            logs.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let runner = talaria_ai::Runner::new(data.join("keys")).search_path(vec![
        bin,
        "/usr/bin".into(),
        "/bin".into(),
    ]);
    let started = Instant::now();
    let clock = Clock {
        now: Arc::new(move || 1_798_280_400 + i64::try_from(started.elapsed().as_secs()).unwrap()),
        local: Arc::new(|_| "2026-12-26T10:20".into()),
    };
    let setup = Setup::real(
        program(),
        clock,
        Arc::new(|_, line| println!("notification: {line}")),
        Arc::new(|_| Ok(RESUME.into())),
    );
    let device = Device {
        version: "0.0.0".into(),
        sandbox: true,
        device_name: "test".into(),
        capabilities: std::collections::BTreeSet::new(),
        platform: Platform::Macos,
        can_be_engine: true,
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    Engine::with_ai(
        data.join("data"),
        vec![Box::new(Apply::new(setup))],
        device,
        Arc::new(runner),
    )
    .unwrap()
}

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

fn act(engine: &Engine, name: &str, input: Value) -> Value {
    call(
        engine,
        "module_act",
        json!({"module": "apply", "name": name, "input": input}),
    )
}

fn query(engine: &Engine, name: &str, input: Value) -> Value {
    call(
        engine,
        "module_query",
        json!({"module": "apply", "name": name, "input": input}),
    )
}

/// An invented person, brought in as a user would.
fn profile(engine: &Engine) {
    let facts: Vec<Value> = [
        ("Full name", "Sam Example"),
        ("Email", "sam@example.com"),
        ("Phone", "+91 90000 00000"),
        ("Current city", "Pune, India"),
        ("Country", "India"),
        ("Date of birth", "2001-04-12"),
        ("Highest degree", "Bachelor's in Computer Science, 2023"),
        ("Years of professional experience", "2"),
        ("Notice period", "30 days"),
        ("Earliest start date", "1 March 2027"),
        ("Work permit", "Citizen of India, needs no sponsorship in India"),
    ]
    .iter()
    .map(|(name, value)| {
        json!({"name": name, "value": value, "group": "About", "company": null, "wordings": []})
    })
    .collect();
    let text = json!({
        "facts": facts,
        "gaps": [],
        "conflicts": [],
        "limits": {"maxYears": 3, "places": [], "remote": true, "graduationYear": 2023},
        "signUp": {"email": "sam@example.com", "password": "Invented-pw@9x"},
        "logins": [],
    })
    .to_string();
    act(engine, "import", json!({"text": text}));
    act(engine, "import_accept", Value::Null);
    let pdf = STANDARD.encode("%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\n%%EOF\n");
    act(
        engine,
        "resume_add",
        json!({"name": "Backend", "about": "backend engineer", "data": pdf}),
    );
}

/// Adds the pages' links and runs the queue until every job has left it. Gives each job as the
/// screen would show it, in the order of `pages`.
fn apply_to(pages: &[&str]) -> Option<Vec<Value>> {
    if std::env::var("TALARIA_REAL_AI").as_deref() != Ok("1") {
        println!("TALARIA_REAL_AI is not 1: no real session");
        return None;
    }
    let site = Site::new();
    let dir = tempfile::tempdir().unwrap();
    let logs = std::env::var("TALARIA_TRANSCRIPTS")
        .map_or_else(|_| dir.path().join("logs"), PathBuf::from)
        .join(pages.join("-"));
    fs::create_dir_all(&logs).unwrap();
    let engine = engine(dir.path(), &logs);
    call(
        &engine,
        "ai_connection_save",
        json!({"draft": {"name": "Claude", "target": {"kind": "tool", "tool": "claude", "model": "sonnet"}}}),
    );
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "apply", "enabled": true}),
    );
    act(&engine, "pause", Value::Null);
    profile(&engine);
    let mut ids = Vec::new();
    for page in pages {
        act(
            &engine,
            "add",
            json!({"links": site.page(&format!("{page}.html")), "review": false, "resume": null}),
        );
        let rows = query(&engine, "list", Value::Null)["rows"].clone();
        let id = rows
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| row["id"].as_str())
            .find(|id| !ids.iter().any(|known| known == id))
            .unwrap()
            .to_owned();
        ids.push(id);
    }
    act(&engine, "resume", Value::Null);

    let started = Instant::now();
    let jobs = ids
        .iter()
        .zip(pages)
        .map(|(id, page)| {
            loop {
                let job = query(&engine, "job", json!({"id": id}));
                let state = job["row"]["state"].as_str().unwrap();
                if state == "applied" || state == "stopped" {
                    println!(
                        "== {page}: {state} {} after {}s\n{}",
                        job["row"]["stop"],
                        started.elapsed().as_secs(),
                        json!({"confirmation": job["confirmation"], "answers": job["answers"],
                            "consents": job["consents"], "open": job["open"], "steps": job["steps"],
                            "pages": job["pages"].as_array().map(Vec::len)})
                    );
                    break job;
                }
                assert!(started.elapsed() < Duration::from_mins(20), "{job}");
                thread::sleep(Duration::from_millis(500));
            }
        })
        .collect();
    println!(
        "AI used: {}",
        call(&engine, "ai_usage", json!({"period": "all"}))
    );
    // Pages are closed by the queue before it goes to sleep.
    thread::sleep(Duration::from_secs(4));
    for job in &ids {
        close(&format!("apply-{job}"));
    }
    engine.shutdown();
    Some(jobs)
}

/// A stopped job keeps its page; a test does not.
fn close(space: &str) {
    let folder = super::serve::Folder::new().unwrap();
    let space = super::commands::space_name(space);
    let config = json!({"cmd": "close", "space": space, "create": false});
    let _ = super::ego::Ego::find().unwrap().round(
        config,
        folder.path(),
        &crate::reach::Halt::default(),
    );
}

fn states(jobs: &[Value]) -> Vec<String> {
    jobs.iter()
        .map(|job| job["row"]["stop"].as_str().unwrap_or("applied").to_owned())
        .collect()
}

#[test]
#[ignore = "drives ego-browser and the installed claude"]
fn the_whole_module_applies_past_errors_tabs_and_accounts() {
    if let Some(jobs) = apply_to(&["errors", "tab", "signup"]) {
        assert_eq!(states(&jobs), ["applied", "applied", "applied"]);
    }
}

#[test]
#[ignore = "drives ego-browser and the installed claude"]
fn the_whole_module_fills_what_it_can_and_asks_for_the_rest() {
    // Three to a run: a fourth job at one site would wait for the user to pick.
    if let Some(jobs) = apply_to(&["twopage", "pay", "frame"]) {
        assert_eq!(states(&jobs), ["applied", "questions", "applied"]);
    }
}

#[test]
#[ignore = "drives ego-browser and the installed claude"]
fn the_whole_module_takes_the_pages_word_and_works_fiddly_controls() {
    if let Some(jobs) = apply_to(&["applied", "date", "dropdown"]) {
        assert_eq!(states(&jobs), ["already_applied", "applied", "applied"]);
    }
}
