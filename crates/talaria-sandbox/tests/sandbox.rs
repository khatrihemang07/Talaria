//! The sample modules, driven through `api::dispatch`.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{AppError, Caller, Engine, ErrorCode, Platform, api};
use talaria_sandbox::SampleAi;

fn open_with(dir: &Path, pace: Duration) -> Engine {
    let ai = Arc::new(SampleAi::new(pace));
    talaria_sandbox::engine(dir, Platform::Macos, "0.1.0", "Test Mac", ai).unwrap()
}

fn open(dir: &Path) -> Engine {
    open_with(dir, Duration::ZERO)
}

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

fn query(engine: &Engine, module: &str, name: &str, input: Value) -> Value {
    call(
        engine,
        "module_query",
        json!({"module": module, "name": name, "input": input}),
    )
}

fn try_act(engine: &Engine, module: &str, name: &str, input: Value) -> Result<Value, AppError> {
    api::dispatch(
        engine,
        &Caller::here(engine),
        "module_act",
        json!({"module": module, "name": name, "input": input}),
    )
}

fn act(engine: &Engine, module: &str, name: &str, input: Value) -> Value {
    try_act(engine, module, name, input).unwrap()
}

fn undo(engine: &Engine, outcome: &Value) {
    call(engine, "undo", json!({"undo": outcome["undo"]}));
}

fn home(engine: &Engine) -> Value {
    call(engine, "home", Value::Null)
}

fn each<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v[key].as_str().unwrap())
        .collect()
}

fn figure(home: &Value, module: &str) -> Value {
    home["figures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["module"] == module)
        .unwrap()["figure"]
        .clone()
}

/// Everything a module shows, to prove that undo puts it all back.
fn snapshot(engine: &Engine) -> Value {
    let mut home = home(engine);
    home["activity"] = Value::Null;
    json!([
        home,
        query(engine, "mail", "list", Value::Null),
        query(engine, "apply", "list", Value::Null),
        query(engine, "money", "list", Value::Null),
    ])
}

#[test]
fn first_launch_turns_on_three_modules_and_only_then() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let modules = call(&engine, "modules_list", Value::Null);
    assert_eq!(each(&modules, "id"), ["mail", "apply", "money", "resume"]);
    let states: Vec<_> = modules
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["status"]["state"].clone())
        .collect();
    assert_eq!(states, ["on", "on", "on", "off"]);
    assert_eq!(call(&engine, "engine_info", Value::Null)["sandbox"], true);
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "mail", "enabled": false}),
    );
    let again = open(dir.path());
    assert_eq!(
        call(&again, "modules_list", Value::Null)[0]["status"]["state"],
        "off"
    );
}

#[test]
fn home_shows_the_approved_sample_day() {
    let dir = tempfile::tempdir().unwrap();
    let home = home(&open(dir.path()));
    assert_eq!(home["now"], json!({"date": "2026-12-26", "time": "10:20"}));
    assert_eq!(
        each(&home["waiting"], "title"),
        [
            "Approve application",
            "Reply to Priya Raman",
            "Categorise payment"
        ]
    );
    assert_eq!(each(&home["waiting"], "since"), ["2 h", "38 min", "today"]);
    assert_eq!(home["waiting"][2]["subtitle"], "Kestrel Coffee, 6.40");
    assert_eq!(figure(&home, "mail")["value"], "4");
    assert_eq!(
        figure(&home, "mail")["detail"],
        "From Priya Raman, Jonas Weld, Lumen Energy and 1 more"
    );
    assert_eq!(figure(&home, "apply")["value"], "12");
    assert_eq!(
        each(&figure(&home, "apply")["bar"]["segments"], "display"),
        ["1", "3", "8"]
    );
    assert_eq!(
        figure(&home, "apply")["link"]["label"],
        "Fieldnote wants to meet"
    );
    let money = figure(&home, "money");
    assert_eq!(money["value"], "1,284.60");
    assert_eq!(money["unit"], "of 1,800.00");
    assert_eq!(money["detail"], "515.40 left in December");
    assert_eq!(
        each(&money["bar"]["segments"], "display"),
        ["820.00", "236.20", "134.40", "94.00"]
    );
    assert_eq!(home["fresh"][0]["heading"], "New mail");
    assert_eq!(
        each(&home["fresh"][0]["rows"], "title"),
        ["Jonas Weld", "Lumen Energy", "Aiko Mori"]
    );
    assert_eq!(
        each(&home["comingUp"], "date"),
        ["2026-12-29", "2026-12-30", "2027-01-01", "2027-01-04"]
    );
    assert_eq!(
        home["comingUp"][0]["title"],
        "Interview slot with Priya Raman"
    );
    assert_eq!(
        each(&home["activity"], "at"),
        ["2026-12-24T18:40", "2026-12-23T11:30", "2026-12-18T16:05"]
    );
}

#[test]
fn mail_is_listed_and_read_with_a_draft_in_each_tone() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let list = query(&engine, "mail", "list", Value::Null);
    assert_eq!(list["unread"], 4);
    assert_eq!(list["mails"].as_array().unwrap().len(), 8);
    assert_eq!(
        query(&engine, "mail", "list", json!({"filter": "unread"}))["mails"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let mail = query(&engine, "mail", "read", json!({"id": "m1"}));
    assert_eq!(mail["to"], "sam@example.com");
    assert_eq!(mail["body"][4], "Priya");
    assert_eq!(mail["draft"]["tone"], "neutral");
    assert_eq!(
        mail["draft"]["brief"],
        "Hi Priya,\n\nTuesday at 14:00 works.\n\nSam"
    );
    assert!(
        mail["draft"]["warm"]
            .as_str()
            .unwrap()
            .contains("Looking forward to it")
    );
    let params = json!({"id": "mail", "key": "drafting", "value": false});
    call(&engine, "module_setting_set", params);
    assert_eq!(
        query(&engine, "mail", "read", json!({"id": "m1"}))["draft"],
        Value::Null
    );
}

#[test]
fn replying_names_the_interview_time_and_can_be_undone() {
    for time in ["14:00", "16:30"] {
        let dir = tempfile::tempdir().unwrap();
        let engine = open(dir.path());
        let before = snapshot(&engine);
        let text = format!("Tuesday at {time} works.");
        let outcome = act(&engine, "mail", "reply", json!({"id": "m1", "text": text}));
        assert_eq!(outcome["message"], "Reply to Priya Raman sent.");
        let after = home(&engine);
        assert_eq!(
            after["comingUp"][0]["title"],
            format!("Interview with Priya Raman, {time}")
        );
        assert_eq!(after["waiting"].as_array().unwrap().len(), 2);
        assert_eq!(figure(&after, "mail")["value"], "3");
        assert_eq!(after["activity"][0]["title"], "Replied");
        assert_eq!(after["activity"][0]["undo"], outcome["undo"]);
        undo(&engine, &outcome);
        assert_eq!(snapshot(&engine), before);
        let twice = api::dispatch(
            &engine,
            &Caller::here(&engine),
            "undo",
            json!({"undo": outcome["undo"]}),
        );
        assert_eq!(twice.unwrap_err().code, ErrorCode::NotFound);
    }
}

#[test]
fn every_other_action_takes_effect_and_can_be_undone() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let before = snapshot(&engine);
    for (module, name, input) in [
        ("mail", "archive", json!({"id": "m1"})),
        ("mail", "no_reply_needed", json!({"id": "m1"})),
        (
            "mail",
            "send",
            json!({"to": "jo@example.com", "subject": "Hi", "body": "Hello"}),
        ),
        ("apply", "approve", json!({"id": "a1", "note": "Edited."})),
        ("apply", "skip", json!({"id": "a1"})),
        ("apply", "find", json!({"role": "Product engineer, remote"})),
        (
            "money",
            "categorise",
            json!({"id": "t1", "category": "Eating out"}),
        ),
        (
            "money",
            "categorise",
            json!({"id": "t2", "category": "Rent"}),
        ),
        (
            "money",
            "add",
            json!({"payee": "Kiosk", "amount": 2.5, "category": "Transport"}),
        ),
    ] {
        let outcome = act(&engine, module, name, input);
        assert!(outcome["undo"]["token"].is_string(), "{module} {name}");
        assert_eq!(
            home(&engine)["activity"][0]["undo"],
            outcome["undo"],
            "{module} {name}"
        );
        undo(&engine, &outcome);
        assert_eq!(snapshot(&engine), before, "{module} {name}");
        let newest = home(&engine)["activity"][0].clone();
        assert_eq!(newest["undo"], Value::Null, "{module} {name}");
        assert_eq!(newest["undoneAt"], "2026-12-26T10:20", "{module} {name}");
    }
}

#[test]
fn approving_keeps_the_edited_note_and_counts_thirteen_sent() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let detail = query(&engine, "apply", "detail", json!({"id": "a1"}));
    assert_eq!(detail["gap"], "Asks for Go, which is not on your resume");
    assert_eq!(detail["resume"], "Product engineering");
    assert_eq!(query(&engine, "apply", "list", Value::Null)["sent"], 12);
    let outcome = act(
        &engine,
        "apply",
        "approve",
        json!({"id": "a1", "note": "Shorter."}),
    );
    assert_eq!(
        outcome["message"],
        "Approved. Application to Northwind queued to send."
    );
    assert_eq!(query(&engine, "apply", "list", Value::Null)["sent"], 13);
    assert_eq!(figure(&home(&engine), "apply")["value"], "13");
    let detail = query(&engine, "apply", "detail", json!({"id": "a1"}));
    assert_eq!(detail["note"], "Shorter.");
    assert_eq!(detail["status"], "applied");
    let waiting = query(
        &engine,
        "apply",
        "list",
        json!({"status": "needs_approval"}),
    );
    assert_eq!(waiting["applications"], json!([]));
    assert_eq!(
        try_act(&engine, "apply", "approve", json!({"id": "a1"}))
            .unwrap_err()
            .code,
        ErrorCode::Validation
    );
}

#[test]
fn filing_the_coffee_brings_the_total_to_1291() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    assert_eq!(
        query(&engine, "money", "list", Value::Null)["spent"],
        1284.6
    );
    let quick = home(&engine)["waiting"][2]["quickAct"].clone();
    assert_eq!(home(&engine)["waiting"][2]["action"], "File as Eating out");
    act(
        &engine,
        "money",
        quick["name"].as_str().unwrap(),
        quick["input"].clone(),
    );
    let list = query(&engine, "money", "list", Value::Null);
    assert_eq!(list["spent"], 1291.0);
    assert_eq!(
        list["categories"][2],
        json!({"name": "Eating out", "total": 140.8})
    );
    assert_eq!(figure(&home(&engine), "money")["value"], "1,291.00");
    assert_eq!(
        query(&engine, "money", "detail", json!({"id": "t1"}))["category"],
        "Eating out"
    );
}

#[test]
fn the_monthly_limit_is_a_checked_setting() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let set = |v: &str| {
        let params = json!({"id": "money", "key": "limit", "value": v});
        api::dispatch(
            &engine,
            &Caller::here(&engine),
            "module_setting_set",
            params,
        )
    };
    assert_eq!(set("lots").unwrap_err().code, ErrorCode::Validation);
    assert_eq!(set("0").unwrap_err().code, ErrorCode::Validation);
    set("1000").unwrap();
    assert_eq!(
        figure(&home(&engine), "money")["detail"],
        "284.60 over in December"
    );
}

#[test]
fn resume_versions_and_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "resume", "enabled": true}),
    );
    let list = query(&engine, "resume", "list", Value::Null);
    assert_eq!(
        each(&list["versions"], "name"),
        ["General", "Product engineering"]
    );
    assert_eq!(list["versions"][0]["usedBy"], 8);
    assert_eq!(list["versions"][1]["isDefault"], true);
    let detail = query(&engine, "resume", "detail", json!({"id": "r1"}));
    assert_eq!(detail["paper"]["title"], "Software engineer");
    let outcome = act(&engine, "resume", "use_for_new", json!({"id": "r1"}));
    assert_eq!(
        figure(&home(&engine), "resume")["detail"],
        "General is used for new applications"
    );
    undo(&engine, &outcome);
    assert_eq!(query(&engine, "resume", "list", Value::Null), list);
}

#[test]
fn bad_input_is_refused_without_failing_the_module() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    for (module, name, input) in [
        ("mail", "reply", json!({"id": "m1", "text": "  "})),
        (
            "mail",
            "send",
            json!({"to": "nobody", "subject": "", "body": "x"}),
        ),
        (
            "money",
            "add",
            json!({"payee": "x", "amount": 0, "category": "Rent"}),
        ),
        (
            "money",
            "categorise",
            json!({"id": "t1", "category": "Nope"}),
        ),
        ("apply", "skip", json!({"id": "a2"})),
    ] {
        let error = try_act(&engine, module, name, input).unwrap_err();
        assert_eq!(error.code, ErrorCode::Validation, "{module} {name}");
    }
    let missing = try_act(&engine, "mail", "archive", json!({"id": "m99"})).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    assert_eq!(
        call(&engine, "modules_list", Value::Null)[0]["status"]["state"],
        "on"
    );
}

#[test]
fn turning_off_keeps_changes_and_removing_data_starts_the_samples_afresh() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let toggle = |enabled: bool| {
        call(
            &engine,
            "module_set_enabled",
            json!({"id": "money", "enabled": enabled}),
        )
    };
    act(
        &engine,
        "money",
        "categorise",
        json!({"id": "t1", "category": "Eating out"}),
    );
    toggle(false);
    assert_eq!(home(&engine)["waiting"].as_array().unwrap().len(), 2);
    toggle(true);
    assert_eq!(
        query(&engine, "money", "list", Value::Null)["spent"],
        1291.0
    );
    call(&engine, "module_data_remove", json!({"id": "money"}));
    toggle(true);
    assert_eq!(
        query(&engine, "money", "list", Value::Null)["spent"],
        1284.6
    );
}

#[test]
fn amounts_are_bounded_and_written_plainly() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let add = |amount: f64| {
        let input = json!({"payee": "Corner Market", "amount": amount, "category": "Groceries"});
        let params = json!({"module": "money", "name": "add", "input": input});
        api::dispatch(&engine, &Caller::here(&engine), "module_act", params).map_err(|e| e.message)
    };
    assert_eq!(
        add(1_000_000.01).unwrap_err(),
        "Enter 1,000,000.00 or less."
    );
    assert_eq!(add(1.005).unwrap_err(), "Use no more than two decimals.");
    assert_eq!(add(0.0).unwrap_err(), "Enter an amount above zero.");
    assert!(add(1_000_000.0).is_ok());

    let limit = |value: &str| {
        let params = json!({"id": "money", "key": "limit", "value": value});
        api::dispatch(
            &engine,
            &Caller::here(&engine),
            "module_setting_set",
            params,
        )
        .map_err(|e| e.message)
    };
    for text in ["1e3", "abc", "12.345", "inf"] {
        assert_eq!(
            limit(text).unwrap_err(),
            "Write the limit as a number, such as 1800 or 1800.50.",
            "{text}"
        );
    }
    for text in ["0", "-5"] {
        assert_eq!(
            limit(text).unwrap_err(),
            "Enter a limit above zero.",
            "{text}"
        );
    }
    assert_eq!(limit("1000001").unwrap_err(), "Enter 1,000,000.00 or less.");
    assert!(limit("1800.50").is_ok());
}

#[test]
fn a_mail_account_cannot_be_emptied() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let params = json!({"id": "mail", "key": "account", "value": "  "});
    let refused = api::dispatch(
        &engine,
        &Caller::here(&engine),
        "module_setting_set",
        params,
    )
    .unwrap_err();
    assert_eq!(refused.message, "Enter the address of the mail account.");
}

/// The bytes of every Activity file.
fn activity_files(dir: &Path) -> String {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().contains("activity."))
        .map(|p| String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned())
        .collect()
}

#[test]
fn a_reply_is_recorded_without_its_text() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let caller = Caller {
        device_id: Some("d1".into()),
        device: "Test Phone".into(),
        request: Some("r1".into()),
    };
    let input = json!({"id": "m1", "text": "Tuesday at 14:00 suits the zebra."});
    let params = json!({"module": "mail", "name": "reply", "input": input});
    api::dispatch(&engine, &caller, "module_act", params).unwrap();
    let signature = json!({"id": "mail", "key": "signature", "value": "Sam the giraffe"});
    api::dispatch(&engine, &caller_2(), "module_setting_set", signature).unwrap();
    let files = activity_files(dir.path());
    assert!(files.contains("Priya Raman, Interview on Tuesday?"));
    assert!(!files.contains("zebra"));
    assert!(!files.contains("giraffe"));
}

fn caller_2() -> Caller {
    Caller {
        device_id: Some("d1".into()),
        device: "Test Phone".into(),
        request: Some("r2".into()),
    }
}

#[test]
fn sample_activity_starts_afresh_with_the_samples() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    act(&engine, "mail", "archive", json!({"id": "m1"}));
    drop(engine);
    let again = open(dir.path());
    let page = call(&again, "activity_page", Value::Null);
    assert_eq!(
        each(&page["entries"], "title"),
        ["Corner Market", "Applied", "Interview"]
    );
}

fn writing(engine: &Engine) -> Value {
    query(engine, "mail", "read", json!({"id": "m1"}))["writing"].clone()
}

fn connect(engine: &Engine, model: Option<&str>) {
    let target = json!({"kind": "tool", "tool": "claude", "model": model, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    call(engine, "ai_connection_save", json!({ "draft": draft }));
}

/// Waits for the change that says an answer came.
fn told(engine: &Engine) -> mpsc::Receiver<()> {
    let (tell, changes) = mpsc::channel();
    engine.on_change(move || {
        let _ = tell.send(());
    });
    changes
}

fn until_written(engine: &Engine, changes: &mpsc::Receiver<()>) -> Value {
    loop {
        let now = writing(engine);
        if now["state"] != "busy" {
            return now;
        }
        changes.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}

#[test]
fn a_reply_is_written_by_ai_once_there_is_a_connection() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let ask = json!({"id": "m1", "tone": "warm"});
    assert_eq!(writing(&engine)["state"], "off");
    let refused = try_act(&engine, "mail", "write_reply", ask.clone()).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Prerequisite);

    connect(&engine, None);
    let changes = told(&engine);
    assert_eq!(writing(&engine)["state"], "ready");
    act(&engine, "mail", "write_reply", ask);
    let written = until_written(&engine, &changes);
    assert_eq!(written["state"], "ready");
    let written = &query(&engine, "mail", "read", json!({"id": "m1"}))["written"];
    assert_eq!(written["tone"], "warm");
    assert!(written["text"].as_str().unwrap().starts_with("Hello,"));
    assert_eq!(
        query(&engine, "mail", "read", json!({"id": "m1"}))["replied"],
        false,
        "nothing is sent"
    );
}

#[test]
fn a_reply_that_cannot_be_written_says_why_and_can_be_asked_for_again() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    connect(&engine, Some("fail"));
    let changes = told(&engine);
    for _ in 0..2 {
        act(
            &engine,
            "mail",
            "write_reply",
            json!({"id": "m1", "tone": "brief"}),
        );
        let failed = until_written(&engine, &changes);
        assert_eq!(failed["state"], "failed");
        assert!(failed["reason"].as_str().unwrap().contains("always fails"));
    }
    let off = json!({"module": "mail", "choice": {"use": "off"}});
    call(&engine, "ai_module_set", off);
    assert_eq!(writing(&engine)["state"], "off", "nothing to try again");
    let back = json!({"module": "mail", "choice": {"use": "default"}});
    call(&engine, "ai_module_set", back);
    assert_eq!(writing(&engine)["state"], "ready", "a fresh start");
}

#[test]
fn mail_stays_usable_while_a_reply_is_written_and_writing_can_be_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open_with(dir.path(), Duration::from_mins(1));
    connect(&engine, None);
    let ask = json!({"id": "m1", "tone": "brief"});
    act(&engine, "mail", "write_reply", ask.clone());
    assert_eq!(writing(&engine)["state"], "busy");
    assert_eq!(
        try_act(&engine, "mail", "write_reply", ask)
            .unwrap_err()
            .message,
        "A reply is already being written."
    );
    act(&engine, "mail", "archive", json!({"id": "m2"}));
    act(&engine, "mail", "stop_writing", json!({"id": "m1"}));
    assert_eq!(writing(&engine)["state"], "ready");

    act(
        &engine,
        "mail",
        "write_reply",
        json!({"id": "m1", "tone": "warm"}),
    );
    act(
        &engine,
        "mail",
        "reply",
        json!({"id": "m1", "text": "On my way."}),
    );
    assert_eq!(
        writing(&engine)["state"],
        "ready",
        "answered, so no longer written"
    );
    engine.shutdown();
}
