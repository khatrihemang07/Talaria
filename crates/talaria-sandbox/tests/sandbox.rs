//! The sample modules, driven through `api::dispatch`.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{
    AiAccess, AiReport, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AppError, Caller, Engine,
    ErrorCode, Platform, api,
};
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

/// Looks again until there is something to see.
fn until<T>(mut look: impl FnMut() -> Option<T>) -> T {
    let end = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(seen) = look() {
            return seen;
        }
        assert!(std::time::Instant::now() < end, "nothing happened");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The waiting item of a module, when it has one.
fn waiting<'a>(home: &'a Value, module: &str) -> Option<&'a Value> {
    home["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["item"]["module"] == module)
}

/// Auto Apply's list without the job that runs, which goes on by itself.
fn jobs(engine: &Engine) -> Value {
    let mut list = query(engine, "apply", "list", Value::Null);
    list["now"] = Value::Null;
    let rows = list["rows"].as_array_mut().unwrap();
    rows.retain(|r| r["state"] != "running");
    list
}

/// Everything a module shows, to prove that undo puts it all back.
fn snapshot(engine: &Engine) -> Value {
    let mut home = home(engine);
    home["activity"] = Value::Null;
    json!([
        home,
        query(engine, "mail", "list", Value::Null),
        jobs(engine),
        query(engine, "money", "list", Value::Null),
    ])
}

#[test]
fn first_launch_turns_on_every_module_and_only_then() {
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
    assert_eq!(states, ["on", "on", "on", "on"]);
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
    let titles = each(&home["waiting"], "title");
    assert!(titles.contains(&"Answer 3 questions"), "{titles:?}");
    assert!(
        titles.contains(&"Product Engineer at Northwind"),
        "{titles:?}"
    );
    assert_eq!(
        waiting(&home, "money").unwrap()["subtitle"],
        "Kestrel Coffee, 6.40"
    );
    assert_eq!(figure(&home, "mail")["value"], "12");
    assert_eq!(figure(&home, "mail")["unit"], "need you");
    assert_eq!(
        figure(&home, "mail")["detail"],
        "From Priya Raman, Saffron Tree Cards, Swiftparcel and 9 more"
    );
    assert_eq!(figure(&home, "apply")["value"], "7");
    assert_eq!(figure(&home, "apply")["unit"], "applied this week");
    let money = figure(&home, "money");
    assert_eq!(money["value"], "1,284.60");
    assert_eq!(money["unit"], "of 1,800.00");
    assert_eq!(money["detail"], "515.40 left in December");
    assert_eq!(
        each(&money["bar"]["segments"], "display"),
        ["820.00", "236.20", "134.40", "94.00"]
    );
    assert_eq!(home["fresh"][0]["heading"], "Needs you");
    assert_eq!(
        each(&home["fresh"][0]["rows"], "title"),
        ["Priya Raman", "Saffron Tree Cards", "Swiftparcel"]
    );
    let coming = home["comingUp"].to_string();
    assert!(
        coming.contains("Pay ₹18,240 by 5 January"),
        "a need of the next 14 days: {coming}"
    );
    assert_eq!(
        each(&home["activity"], "at"),
        ["2026-12-24T18:40", "2026-12-23T10:20", "2026-12-16T10:20"]
    );
}

#[test]
fn mail_is_listed_a_page_at_a_time_and_a_conversation_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let list = query(&engine, "mail", "list", Value::Null);
    assert_eq!(list["mailbox"]["status"]["state"], "ready");
    assert_eq!(list["mailbox"]["address"], "sam@example.com");
    assert_eq!(list["unread"], 26);
    assert_eq!(list["rows"].as_array().unwrap().len(), 50);
    let next = list["next"].as_str().unwrap();
    let second = query(&engine, "mail", "list", json!({"before": next}));
    assert_eq!(second["rows"].as_array().unwrap().len(), 50);
    let next = second["next"].as_str().unwrap();
    let third = query(&engine, "mail", "list", json!({"before": next}));
    assert!(third["rows"].as_array().unwrap().len() > 30);
    assert_eq!(third["next"], Value::Null);
    let unread = query(&engine, "mail", "list", json!({"filter": "unread"}));
    assert_eq!(unread["rows"].as_array().unwrap().len(), 26);

    let talk = query(
        &engine,
        "mail",
        "conversation",
        json!({"id": "t-interview"}),
    );
    assert_eq!(talk["messages"].as_array().unwrap().len(), 4);
    assert_eq!(each(&talk["replyTo"], "name"), ["Priya Raman"]);
    assert_eq!(
        each(&talk["replyAll"], "name"),
        ["Priya Raman", "Daniel Okoro", "Mei Tanaka"]
    );
    let table = query(&engine, "mail", "conversation", json!({"id": "t-table"}));
    assert_eq!(table["messages"][0]["images"], "loading");
    act(&engine, "mail", "opened", json!({"id": "t-table"}));
    let message = until(|| {
        let talk = query(&engine, "mail", "conversation", json!({"id": "t-table"}));
        (talk["messages"][0]["images"] == "loaded").then(|| talk["messages"][0].clone())
    });
    assert!(
        message["html"]
            .as_str()
            .unwrap()
            .contains("data:image/png;base64,")
    );
    assert_eq!(query(&engine, "mail", "list", Value::Null)["unread"], 25);
}

#[test]
fn a_reply_waits_can_be_taken_back_and_one_address_fails() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let reply = json!({"id": "t-interview", "text": "Tuesday at 14:00.", "all": true, "written": null,
        "to": ["priya@fieldnote.example", "daniel@fieldnote.example", "mei@fieldnote.example"]});
    let outcome = act(&engine, "mail", "reply", reply);
    assert_eq!(
        outcome["message"],
        "Sending to Priya Raman, Daniel Okoro, Mei Tanaka."
    );
    let talk = || {
        query(
            &engine,
            "mail",
            "conversation",
            json!({"id": "t-interview"}),
        )
    };
    assert_eq!(talk()["messages"][4]["delivery"]["state"], "waiting");
    undo(&engine, &outcome);
    let held = talk()["messages"][4].clone();
    assert_eq!(held["delivery"]["state"], "held");
    act(&engine, "mail", "discard_unsent", json!({"id": held["id"]}));
    assert_eq!(talk()["messages"].as_array().unwrap().len(), 4);

    let send = json!({"to": "fail@example.com", "subject": "Try", "body": "Hello"});
    act(&engine, "mail", "send", send);
    let row = until(|| {
        let all = query(&engine, "mail", "list", json!({"filter": "all"}));
        (all["rows"][0]["unsent"] == true).then(|| all["rows"][0].clone())
    });
    let id = row["id"].as_str().unwrap();
    let message = query(&engine, "mail", "conversation", json!({"id": id}))["messages"][0].clone();
    assert_eq!(message["delivery"]["state"], "failed");
    act(
        &engine,
        "mail",
        "discard_unsent",
        json!({"id": message["id"]}),
    );
}

#[test]
fn a_google_account_can_be_disconnected_and_connected_again() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    act(&engine, "mail", "disconnect", Value::Null);
    let state =
        || query(&engine, "mail", "list", Value::Null)["mailbox"]["status"]["state"].clone();
    assert_eq!(state(), "disconnected");
    let empty = query(&engine, "mail", "list", json!({"filter": "all"}));
    assert_eq!(empty["rows"], json!([]));
    let web = try_act(
        &engine,
        "mail",
        "connect",
        json!({"client": "{\"web\": {}}"}),
    );
    assert_eq!(web.unwrap_err().code, ErrorCode::Validation);
    act(
        &engine,
        "mail",
        "connect",
        json!({"client": "{\"installed\": {}}"}),
    );
    assert_eq!(state(), "connecting");
    act(&engine, "mail", "connect_cancel", Value::Null);
    assert_eq!(state(), "disconnected");
    act(
        &engine,
        "mail",
        "connect",
        json!({"client": "{\"installed\": {}}"}),
    );
    until(|| (state() == "ready").then_some(()));
    assert_eq!(query(&engine, "mail", "list", Value::Null)["unread"], 26);
}

#[test]
fn every_other_action_takes_effect_and_can_be_undone() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    // The slow job runs for about a minute; it is waited for so that the counts stand still.
    until(|| (!query(&engine, "apply", "list", Value::Null)["now"].is_null()).then_some(()));
    let before = snapshot(&engine);
    for (module, name, input) in [
        ("mail", "archive", json!({"id": "t-interview"})),
        ("mail", "to_inbox", json!({"id": "t-desk"})),
        (
            "mail",
            "reply",
            json!({"id": "t-contract", "text": "Yes.", "all": false, "written": null,
                "to": ["jonas@weld.example"]}),
        ),
        (
            "mail",
            "send",
            json!({"to": "jo@example.com", "subject": "Hi", "body": "Hello"}),
        ),
        ("apply", "mark_applied", json!({"id": "j12"})),
        ("apply", "not_applying", json!({"id": "j13"})),
        ("apply", "remove", json!({"id": "j14"})),
        (
            "apply",
            "fact_save",
            json!({"id": null, "name": "Notice period", "value": "60 days", "group": "Work",
                "company": null}),
        ),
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
        let newest = home(&engine)["activity"][0].clone();
        if name == "reply" {
            // A mail taken back is kept until it is discarded.
            let talk = query(&engine, "mail", "conversation", json!({"id": "t-contract"}));
            let held = talk["messages"].as_array().unwrap().last().unwrap().clone();
            assert_eq!(held["delivery"]["state"], "held");
            act(&engine, "mail", "discard_unsent", json!({"id": held["id"]}));
        }
        if name == "send" {
            let all = query(&engine, "mail", "list", json!({"filter": "all"}));
            let id = all["rows"][0]["id"].clone();
            let talk = query(&engine, "mail", "conversation", json!({"id": id}));
            let held = talk["messages"][0]["id"].clone();
            act(&engine, "mail", "discard_unsent", json!({"id": held}));
        }
        assert_eq!(snapshot(&engine), before, "{module} {name}");
        assert_eq!(newest["undo"], Value::Null, "{module} {name}");
        assert_eq!(newest["undoneAt"], "2026-12-26T10:20", "{module} {name}");
    }
}

#[test]
fn an_application_up_for_review_is_read_and_queued_to_be_sent() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let list = query(&engine, "apply", "list", json!({"stage": "needs_you"}));
    let rows = list["rows"].as_array().unwrap();
    let row = rows.iter().find(|r| r["stop"] == "review").unwrap();
    let job = query(&engine, "apply", "job", json!({"id": row["id"]}));
    let pages = job["attempts"][0]["pages"].as_array().unwrap();
    assert!(
        pages
            .iter()
            .any(|p| !p["answers"].as_array().unwrap().is_empty())
    );
    let picture = query(
        &engine,
        "apply",
        "picture",
        json!({"id": row["id"], "page": 1, "after": false}),
    );
    assert!(picture["data"].as_str().unwrap().starts_with("UklGR"));
    let outcome = act(&engine, "apply", "send", json!({"id": row["id"]}));
    assert_eq!(outcome["message"], "It will be sent.");
    assert_eq!(
        try_act(&engine, "apply", "send", json!({"id": row["id"]}))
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
    let coffee = waiting(&home(&engine), "money").unwrap().clone();
    let quick = coffee["quickAct"].clone();
    assert_eq!(coffee["action"], "File as Eating out");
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

/// The page once it is no longer being made.
fn made(engine: &Engine, id: &Value) -> Value {
    until(|| {
        Some(query(engine, "resume", "page", json!({"id": id}))).filter(|p| p["state"] != "making")
    })
}

#[test]
fn resume_starts_with_invented_work_and_pages() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let seen = query(&engine, "resume", "overview", Value::Null);
    assert_eq!(seen["entries"].as_array().unwrap().len(), 6);
    assert_eq!(seen["suggested"], 1);
    assert_eq!(seen["adding"].as_array().unwrap().len(), 3);
    assert_eq!(seen["tailored"].as_array().unwrap().len(), 2);
    assert_eq!(seen["tailoredThisWeek"], 2);
    for row in seen["general"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| &k["page"])
        .chain(seen["tailored"].as_array().unwrap())
    {
        assert_eq!(
            (&row["state"], &row["stale"]),
            (&json!("ready"), &json!(false)),
            "{row}"
        );
        let id = json!({"id": row["id"]});
        let page = query(&engine, "resume", "page", id.clone());
        assert!(page["sections"].as_array().unwrap().len() > 4, "{page}");
        assert!(
            query(&engine, "resume", "file", id)["data"]
                .as_str()
                .unwrap()
                .len()
                > 100
        );
    }
    let rows: Vec<Value> = seen["entries"].as_array().unwrap().clone();
    let highlights: Vec<Value> = rows
        .iter()
        .flat_map(|e| {
            query(&engine, "resume", "entry", json!({"id": e["id"]}))["highlights"]
                .as_array()
                .unwrap()
                .clone()
        })
        .collect();
    assert!(highlights.iter().any(|h| h["question"].is_string()));
    assert!(
        highlights
            .iter()
            .any(|h| h["estimate"]["accepted"] == false)
    );
    for mark in ["new", "suggested"] {
        assert!(highlights.iter().any(|h| h["mark"] == mark), "{mark}");
    }
    let told = query(
        &engine,
        "resume",
        "tellings",
        json!({"entry": null, "before": null}),
    );
    assert_eq!(told["tellings"].as_array().unwrap().len(), 3);
    // It comes back as it was after being turned off and on, and whole after its data is removed.
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "resume", "enabled": false}),
    );
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "resume", "enabled": true}),
    );
    assert_eq!(query(&engine, "resume", "overview", Value::Null), seen);
    call(&engine, "module_data_remove", json!({"id": "resume"}));
    call(
        &engine,
        "module_set_enabled",
        json!({"id": "resume", "enabled": true}),
    );
    let again = query(&engine, "resume", "overview", Value::Null);
    assert_eq!(again["entries"].as_array().unwrap().len(), 6);
}

#[test]
fn every_resume_flow_that_asks_ai_works_offline() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let draft = json!({"id": null, "name": "Claude", "key": null,
        "target": {"kind": "tool", "tool": "claude", "model": null, "token_file": null}});
    call(&engine, "ai_connection_save", json!({"draft": draft}));
    let told = |input: Value| {
        act(&engine, "resume", "tell", input);
        until(|| {
            query(
                &engine,
                "resume",
                "tellings",
                json!({"entry": null, "before": null}),
            )["tellings"]
                .as_array()
                .unwrap()
                .last()
                .cloned()
                .filter(|t| t["state"] != "working")
        })
    };
    let input = |text: &str, repo: Value| {
        json!({"text": text, "entry": null, "highlight": null, "gap": null, "repo": repo,
            "file": null})
    };
    let done = told(input(
        "At Lanternfish I moved 30 reports to PostgreSQL. They load in 2 seconds.",
        Value::Null,
    ));
    assert_eq!(done["answer"], "Added 1 highlight to Lanternfish.");
    let done = told(input("", json!("~/Code/orchard")));
    assert_eq!(done["state"], "done", "{done}");

    let gap = query(&engine, "resume", "overview", Value::Null)["adding"][0]["id"].clone();
    let mut answer = input("I wrote tests that run on every change.", Value::Null);
    answer["gap"] = gap.clone();
    assert_eq!(told(answer)["state"], "done");
    let adding = query(&engine, "resume", "overview", Value::Null)["adding"].clone();
    assert!(!adding.to_string().contains(gap.as_str().unwrap()));

    act(
        &engine,
        "resume",
        "tailor",
        json!({"company": "", "title": "Backend Engineer",
            "posting": "Globex wants Go, Java, Kafka and tests."}),
    );
    let id = query(&engine, "resume", "overview", Value::Null)["tailored"][0]["id"].clone();
    let page = made(&engine, &id);
    assert_eq!(
        (&page["state"], &page["company"]),
        (&json!("ready"), &json!("Globex")),
        "{page}"
    );
    assert_eq!(page["stretched"][0]["name"], "Java");
    for asked in ["Make it shorter", "Take out the last line"] {
        act(
            &engine,
            "resume",
            "change_say",
            json!({"id": id, "text": asked}),
        );
        let change = until(|| {
            Some(query(&engine, "resume", "page", json!({"id": id}))["change"].clone())
                .filter(|c| c["working"] == false)
        });
        assert_eq!(change["failed"], Value::Null, "{change}");
        act(&engine, "resume", "change_keep", json!({"id": id}));
    }
    let general = query(&engine, "resume", "overview", Value::Null)["general"][1]["page"].clone();
    act(
        &engine,
        "resume",
        "make_again",
        json!({"id": general["id"]}),
    );
    assert_eq!(made(&engine, &general["id"])["state"], "ready");
}

#[test]
fn bad_input_is_refused_without_failing_the_module() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    for (module, name, input) in [
        (
            "mail",
            "reply",
            json!({"id": "t-interview", "text": "  ", "all": false, "written": null, "to": []}),
        ),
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
        ("apply", "send", json!({"id": "j11"})),
    ] {
        let error = try_act(&engine, module, name, input).unwrap_err();
        assert_eq!(error.code, ErrorCode::Validation, "{module} {name}");
    }
    let missing = try_act(&engine, "mail", "archive", json!({"id": "t-none"})).unwrap_err();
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
    assert_eq!(waiting(&home(&engine), "money"), None);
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
    let input = json!({"id": "t-interview", "text": "Tuesday at 14:00 suits the zebra.", "all": false, "written": null,
        "to": ["priya@fieldnote.example"]});
    let params = json!({"module": "mail", "name": "reply", "input": input});
    api::dispatch(&engine, &caller, "module_act", params).unwrap();
    let signature = json!({"id": "mail", "key": "about", "value": "Sam the giraffe"});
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
    act(&engine, "mail", "archive", json!({"id": "t-interview"}));
    drop(engine);
    let again = open(dir.path());
    let page = call(&again, "activity_page", Value::Null);
    assert_eq!(
        each(&page["entries"], "title"),
        ["Corner Market", "Applied", "Applied"]
    );
}

fn writing(engine: &Engine) -> Value {
    query(engine, "mail", "conversation", json!({"id": "t-interview"}))["writing"].clone()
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
    let ask = json!({"id": "t-interview", "tone": "warm", "instruction": ""});
    assert_eq!(writing(&engine)["state"], "off");
    let refused = try_act(&engine, "mail", "write_reply", ask.clone()).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Prerequisite);

    connect(&engine, None);
    let changes = told(&engine);
    assert_eq!(writing(&engine)["state"], "ready");
    act(&engine, "mail", "write_reply", ask);
    let written = until_written(&engine, &changes);
    assert_eq!(written["state"], "ready");
    let talk = query(
        &engine,
        "mail",
        "conversation",
        json!({"id": "t-interview"}),
    );
    let written = &talk["written"];
    assert_eq!(written["tone"], "warm");
    assert!(written["text"].as_str().unwrap().starts_with("Hello,"));
    assert_eq!(
        talk["messages"].as_array().unwrap().len(),
        4,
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
            json!({"id": "t-interview", "tone": "brief", "instruction": ""}),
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
    let ask = json!({"id": "t-interview", "tone": "brief", "instruction": ""});
    act(&engine, "mail", "write_reply", ask.clone());
    assert_eq!(writing(&engine)["state"], "busy");
    assert_eq!(
        try_act(&engine, "mail", "write_reply", ask)
            .unwrap_err()
            .message,
        "A reply is already being written."
    );
    act(&engine, "mail", "archive", json!({"id": "t-contract"}));
    act(
        &engine,
        "mail",
        "stop_writing",
        json!({"id": "t-interview"}),
    );
    assert_eq!(writing(&engine)["state"], "ready");

    act(
        &engine,
        "mail",
        "write_reply",
        json!({"id": "t-interview", "tone": "warm", "instruction": ""}),
    );
    act(
        &engine,
        "mail",
        "reply",
        json!({"id": "t-interview", "text": "On my way.", "all": false, "written": null, "to": ["priya@fieldnote.example"]}),
    );
    assert_eq!(
        writing(&engine)["state"],
        "ready",
        "answered, so no longer written"
    );
    engine.shutdown();
}

/// So that the Usage page, and its "no cost reported", can be tried.
#[test]
fn the_sample_ai_says_what_it_used_and_only_claude_what_it_cost() {
    let ask = |target: AiTarget| {
        let request = AiRequest::new(AiAccess::Answer, "reply", "Be brief.", "word ".repeat(400));
        let mut report = AiReport::default();
        let answer = SampleAi::new(Duration::ZERO)
            .run_reporting("c1", &target, &request, &AiStop::default(), &mut report)
            .unwrap();
        assert_eq!(answer.usage, report.usage);
        report
    };
    let tool = |tool| AiTarget::Tool {
        tool,
        model: None,
        token_file: None,
    };
    for (target, costs) in [(tool(AiTool::Claude), true), (tool(AiTool::Codex), false)] {
        let report = ask(target);
        assert!(report.model.is_some() && report.version.is_some());
        let usage = report.usage.unwrap();
        let read = [
            usage.fresh_input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens,
        ];
        // About four characters to a token.
        let all: u64 = read.iter().map(|part| part.unwrap()).sum();
        assert_eq!(usage.input_tokens, Some(all));
        assert!((500..600).contains(&all), "{all}");
        assert!(usage.output_tokens.unwrap() > 0);
        assert_eq!(usage.usd.is_some(), costs);
    }
    let chosen = ask(AiTarget::Endpoint {
        address: "https://example.com/v1".into(),
        model: "sample-large".into(),
    });
    assert_eq!(chosen.model.as_deref(), Some("sample-large"));
    assert_eq!(chosen.usage.unwrap().usd, None);
}

#[test]
fn a_code_is_got_from_the_invented_mail_only_once_that_is_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    // The invented jobs ahead in the queue would run first.
    let ahead = query(&engine, "apply", "list", json!({"stage": "queued"}));
    for row in ahead["rows"].as_array().unwrap() {
        act(&engine, "apply", "remove", json!({"id": row["id"]}));
    }
    let link = "https://jobs.globex.example/roles/code";
    act(
        &engine,
        "apply",
        "add",
        json!({"links": link, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    let job = || {
        let list = query(&engine, "apply", "list", json!({}));
        list["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["company"] == "Globex" || r["site"] == "jobs.globex.example")
            .unwrap()
            .clone()
    };
    let allow = "Allow Auto Apply to get codes from Mail, or enter it yourself";
    let stopped = until(|| Some(job()).filter(|j| j["state"] == "stopped"));
    assert_eq!(
        (&stopped["stop"], &stopped["line"]),
        (&json!("code"), &json!(allow))
    );

    let links = &call(&engine, "modules_list", Value::Null)[1]["links"];
    assert_eq!(links[0]["unavailable"], Value::Null);
    call(
        &engine,
        "module_setting_set",
        json!({"id": "apply", "key": "mail_codes", "value": true}),
    );
    act(&engine, "apply", "try_again", json!({"id": stopped["id"]}));
    until(|| Some(job()).filter(|j| j["state"] == "applied"));

    let page = call(&engine, "activity_page", json!({}));
    let handed: Vec<_> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["title"] == "Handed a mail to Auto Apply")
        .map(|e| e["detail"].as_str().unwrap())
        .collect();
    assert_eq!(handed, ["no-reply@globex.example: Your verification code"]);
    assert!(!page.to_string().contains("482913"));
}

#[test]
fn auto_apply_takes_a_tailored_resume_from_resume_once_that_is_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    connect(&engine, None);

    // The one up for review already goes with a tailored one.
    let list = query(&engine, "apply", "list", json!({"stage": "needs_you"}));
    let rows = list["rows"].as_array().unwrap();
    let review = rows.iter().find(|r| r["stop"] == "review").unwrap();
    let job = query(&engine, "apply", "job", json!({"id": review["id"]}));
    assert_eq!(job["resume"], "Tailored for this job");
    assert_eq!(job["resumeFile"], true);

    let ahead = query(&engine, "apply", "list", json!({"stage": "queued"}));
    for row in ahead["rows"].as_array().unwrap() {
        act(&engine, "apply", "remove", json!({"id": row["id"]}));
    }
    call(
        &engine,
        "module_setting_set",
        json!({"id": "apply", "key": "resumes", "value": true}),
    );
    until(|| {
        let list = query(&engine, "apply", "list", json!({}));
        list["tailoring"].as_bool().unwrap().then_some(())
    });
    let link = "https://jobs.cedarworks.example/roles/backend-engineer";
    act(
        &engine,
        "apply",
        "add",
        json!({"links": link, "review": false, "tailor": true, "resume": null, "start": true}),
    );
    let job = until(|| {
        let list = query(&engine, "apply", "list", json!({"stage": "applied"}));
        let row = list["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["company"] == "Cedarworks")?
            .clone();
        Some(query(&engine, "apply", "job", json!({"id": row["id"]})))
    });
    assert_eq!(
        job["resume"], "Tailored for this job",
        "{}",
        job["resumeWhy"]
    );
    let pages = query(&engine, "resume", "overview", Value::Null);
    assert!(pages.to_string().contains("Cedarworks"), "{pages}");
}

/// The invented mail can be sorted again, asked about and tried on a new folder.
#[test]
fn mail_is_read_and_asked_about_with_made_up_answers() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    call(&engine, "ai_connection_save", json!({ "draft": draft }));
    let conversation = |id: &str| query(&engine, "mail", "conversation", json!({ "id": id }));
    act(&engine, "mail", "sorting_again", Value::Null);
    until(|| {
        let shown = conversation("t-sale");
        (shown["record"]["how"] == "ai").then_some(())
    });
    until(|| {
        let overview = query(&engine, "mail", "overview", Value::Null);
        (overview["sorting"]["left"] == 0).then_some(())
    });
    assert_eq!(conversation("t-sale")["record"]["place"], "shopping/offers");
    assert_eq!(
        conversation("t-code-1")["record"]["place"],
        "accounts/codes"
    );
    act(
        &engine,
        "mail",
        "say",
        json!({"id": "t-kg-test", "text": "Can I get more time?"}),
    );
    until(|| {
        let said = conversation("t-kg-test")["record"]["said"].clone();
        (said.as_array()?.len() == 2).then_some(())
    });
    let said = conversation("t-kg-test")["record"]["said"].clone();
    assert!(
        said[1]["text"].as_str().unwrap().starts_with("Yes. Reply"),
        "{said}"
    );
    let folder = json!({"name": "Recipes", "about": "Slow recipes"});
    let preview = until(|| {
        Some(query(&engine, "mail", "folder_preview", folder.clone()))
            .filter(|p| p["ready"] == true)
    });
    assert!(
        !preview["items"].as_array().unwrap().is_empty(),
        "{preview}"
    );
}
