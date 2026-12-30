//! Steering the queue, what a row says, the list, and one job in full.

use serde_json::{Value, json};

use std::sync::Mutex;

use super::*;
use crate::reach::{Arrival, Doing, Posting};
use crate::reading::Reading;
use crate::types::{ApplyDoingKind, ApplyGave, ApplyNeed, ApplyNeedMet, ApplyNoted};

impl World {
    /// Adds links without starting them, and gives their ids in that order.
    fn wait_in_ready(&self, links: &[&str]) -> Vec<String> {
        let outcome = self.act(
            "add",
            json!({"links": links.join("\n"), "review": false, "tailor": false,
                "resume": null, "start": false}),
        );
        assert!(outcome["message"].as_str().unwrap().contains("Ready"));
        let checked = self.query("check", json!({"text": links.join("\n")}));
        checked["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["job"]["id"].as_str().unwrap().to_string())
            .collect()
    }

    pub(super) fn row(&self, id: &str) -> Value {
        self.job(id)["row"].clone()
    }

    fn ids(&self, input: Value) -> Vec<String> {
        let rows = self.query("list", input)["rows"].clone();
        rows.as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    }

    fn ran(&self) -> Vec<String> {
        let ran = self.fake.ran.lock().unwrap();
        ran.iter()
            .map(|l| l.rsplit('/').next().unwrap().to_string())
            .collect()
    }
}

/// A first session that stays until the user ends it; the next ones send.
fn held(world: &World, click: bool) -> Arc<AtomicBool> {
    let there = Arc::new(AtomicBool::new(false));
    let reached = there.clone();
    let first = AtomicBool::new(true);
    world.attempt(move |_, desk, halt| {
        if !first.swap(false, Ordering::SeqCst) {
            fill(desk, vec![name()]);
            return;
        }
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        if click {
            assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        }
        reached.store(true, Ordering::SeqCst);
        while !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    there
}

const ONE: &str = "https://jobs.globex.example/roles/one";
const TWO: &str = "https://jobs.initech.example/roles/two";
const THREE: &str = "https://jobs.umbra.example/roles/three";

#[test]
fn links_added_to_wait_run_only_once_started() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE, TWO]);
    world.run();
    let row = world.row(&ids[0]);
    assert_eq!(row["state"], "ready");
    assert_eq!(row["stage"], "ready");
    assert_eq!(row["line"], "Not started");
    // A word at the end of a path is no job number.
    assert_eq!((&row["number"], &row["tail"]), (&json!(""), &json!("one")));
    let list = world.query("list", json!({}));
    assert_eq!(list["today"], "2026-12-26");
    assert_eq!(list["stages"]["ready"], 2);
    assert_eq!(list["held"], Value::Null);
    assert!(world.ran().is_empty());
    let outcome = world.act("start", json!({"ids": []}));
    assert_eq!(outcome["message"], "Started 2 jobs.");
    assert_eq!(world.stop_of(&ids[1]), "applied");
    assert_eq!(world.ran(), ["one", "two"]);
    let again = world.try_act("start", json!({"ids": [ids[0]]}));
    assert_eq!(again.unwrap_err().code, ErrorCode::Validation);
}

#[test]
fn a_job_the_user_stops_waits_in_ready_and_only_starting_it_starts_it() {
    let world = World::ready();
    let there = held(&world, false);
    let one = world.add("globex", "one");
    let two = world.add("initech", "two");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    let outcome = world.act("stop", json!({"id": one}));
    assert_eq!(
        outcome["message"],
        "Stopped. It waits until you start it again."
    );
    // The next in line starts.
    assert_eq!(world.stop_of(&two), "applied");
    let row = world.row(&one);
    assert_eq!(
        (&row["state"], &row["again"]),
        (&json!("ready"), &json!(true))
    );
    assert_eq!(row["line"], "You stopped it at “Form”. Nothing was sent");
    let job = world.job(&one);
    assert_eq!(job["attempts"][0]["byUser"], true);
    assert_eq!(job["attempts"][0]["state"], "ready");
    let none = world.try_act("start", json!({"ids": []}));
    assert_eq!(none.unwrap_err().message, "There is nothing to start.");
    world.act("start", json!({"ids": [one]}));
    assert_eq!(world.stop_of(&one), "applied");
    assert_eq!(world.ran(), ["one", "two", "one"]);
    assert_eq!(world.job(&one)["attempts"].as_array().unwrap().len(), 2);
}

#[test]
fn a_job_stopped_after_the_last_click_is_unclear_and_never_sent_again_by_itself() {
    let world = World::ready();
    let there = held(&world, true);
    let id = world.add("globex", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    assert_eq!(world.query("live", Value::Null)["clicked"], true);
    let outcome = world.act("stop", json!({"id": id}));
    assert_eq!(
        outcome["message"],
        "Stopped. The last click was made, so it may have been sent."
    );
    assert_eq!(world.stop_of(&id), "unclear");
    assert_eq!(
        world.row(&id)["line"],
        "You stopped it after the last click, so it may have been sent"
    );
    let none = world.try_act("start", json!({"ids": []}));
    assert!(none.is_err());
    assert!(world.try_act("start", json!({"ids": [id]})).is_err());
    assert_eq!(world.ran(), ["one"]);
}

#[test]
fn a_queued_job_can_be_stopped_and_moved_and_changed() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE, TWO, THREE]);
    let ready = json!({"stage": "ready"});
    let moved = world.act("reorder", json!({"id": ids[2], "before": ids[0]}));
    assert_eq!(
        world.ids(ready.clone()),
        [ids[2].as_str(), ids[0].as_str(), ids[1].as_str()]
    );
    world.call("undo", json!({"undo": moved["undo"]})).unwrap();
    assert_eq!(
        world.ids(ready.clone()),
        [ids[0].as_str(), ids[1].as_str(), ids[2].as_str()]
    );
    world.act("reorder", json!({"id": ids[0], "before": null}));
    assert_eq!(
        world.ids(ready.clone()),
        [ids[1].as_str(), ids[2].as_str(), ids[0].as_str()]
    );

    let change = json!({"id": ids[0], "review": true, "tailor": false, "resume": null});
    let changed = world.act("change", change);
    assert_eq!(
        world.row(&ids[0])["line"],
        "Not started, you see it before it is sent"
    );
    world
        .call("undo", json!({"undo": changed["undo"]}))
        .unwrap();
    assert_eq!(world.row(&ids[0])["review"], false);

    world.act("start", json!({"ids": []}));
    assert_eq!(
        world.row(&ids[1])["line"],
        "1st in line, the queue is paused"
    );
    assert_eq!(
        world.row(&ids[2])["line"],
        "2nd in line, the queue is paused"
    );
    world.act("stop", json!({"id": ids[1]}));
    // It never ran, so it is only moved back.
    assert_eq!(world.row(&ids[1])["line"], "Not started");
    world.run();
    assert_eq!(world.stop_of(&ids[0]), "applied");
    assert_eq!(world.ran(), ["three", "one"]);
}

#[test]
fn the_company_the_user_names_is_not_read_over() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE]);
    world.act(
        "company_save",
        json!({"id": ids[0], "company": "Globex Robotics"}),
    );
    world.act("start", json!({"ids": ids}));
    world.run();
    assert_eq!(world.over(&ids[0])["row"]["company"], "Globex Robotics");
}

#[test]
fn pasting_says_what_each_line_is_without_reading_anything() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE]);
    let text = format!("{ONE}?utm_source=x\n\n{TWO}\n{TWO}/apply\nsee you\n");
    let lines = world.query("check", json!({"text": text}))["lines"].clone();
    let kinds: Vec<&str> = lines
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["here", "new", "twice", "not_a_link"]);
    assert_eq!(lines[0]["job"]["id"], ids[0]);
    assert!(world.ran().is_empty());
}

#[test]
fn a_row_says_the_specific_thing() {
    let world = World::ready();
    world.attempt(|brief, desk, _| {
        if brief.link.ends_with("two") {
            let form = page(desk, "The form");
            let asked = ["Are you willing to relocate?", "Do you know Fortran?"];
            let asked = asked.map(|q| ask(q, None, ApplyBasis::Default));
            desk.answer(form, asked.into()).unwrap();
            desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
                .unwrap();
        } else if brief.link.ends_with("three") {
            page(desk, "Sorry. This position is closed. Look around");
            desk.end(Claim::Stopped(ApplyStop::Closed, String::new()))
                .unwrap();
        } else {
            fill(desk, vec![name()]);
        }
    });
    let one = world.add("globex", "one");
    let two = world.add("initech", "two");
    let three = world.add("umbra", "three");
    world.run();
    world.over(&three);
    assert_eq!(
        world.row(&one)["line"],
        "“Thank you for applying. Your application has been received”"
    );
    assert_eq!(
        world.row(&two)["line"],
        "2 questions: “Are you willing to relocate?”"
    );
    assert_eq!(world.row(&three)["line"], "“This position is closed”");
}

#[test]
fn the_week_counts_what_choosing_a_day_shows() {
    let world = World::ready();
    let day = 86_400;
    world.wait_in_ready(&[ONE]);
    world.fake.now.store(NOW - 2 * day, Ordering::SeqCst);
    world.wait_in_ready(&[TWO]);
    world.fake.now.store(NOW - 9 * day, Ordering::SeqCst);
    world.wait_in_ready(&[THREE]);
    world.fake.now.store(NOW, Ordering::SeqCst);

    let list = world.query("list", json!({"stage": "ready"}));
    let week = &list["week"];
    assert_eq!(week["days"][0]["date"], "2026-12-21");
    assert_eq!(week["days"][6]["date"], "2026-12-27");
    assert_eq!(
        (&week["earlier"], &week["later"]),
        (&json!(true), &json!(false))
    );
    for one in week["days"].as_array().unwrap() {
        let shown = world.query("list", json!({"stage": "ready", "day": one["date"]}));
        assert_eq!(one["count"], shown["matched"], "{one}");
    }
    let before = world.query("list", json!({"week": "2026-12-17"}));
    assert_eq!(before["week"]["days"][0]["date"], "2026-12-14");
    assert_eq!(before["week"]["later"], true);
}

#[test]
fn the_list_groups_folds_sorts_and_filters() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE, TWO, THREE]);
    world.act("company_save", json!({"id": ids[0], "company": "Zeta"}));
    world.act("company_save", json!({"id": ids[1], "company": "Alpha"}));
    world.act("company_save", json!({"id": ids[2], "company": "Alpha"}));
    world.act("mark_applied", json!({"id": ids[2]}));

    let list = world.query("list", json!({}));
    assert_eq!(
        list["groups"],
        json!([{"id": "ready", "count": 2}, {"id": "applied", "count": 1}])
    );
    assert_eq!(list["rows"][0]["group"], "ready");
    let folded = world.query("list", json!({"folded": ["ready"]}));
    assert_eq!(folded["matched"], 3);
    assert_eq!(folded["groups"][0]["count"], 2);
    assert_eq!(folded["rows"].as_array().unwrap().len(), 1);

    let by_company = json!({"group": "none", "sort": {"by": "job", "down": false}});
    assert_eq!(
        world.ids(by_company),
        [ids[2].as_str(), ids[1].as_str(), ids[0].as_str()]
    );
    // What is not known goes last either way.
    let applied = json!({"group": "none", "sort": {"by": "applied", "down": false}});
    assert_eq!(world.ids(applied)[0], ids[2]);
    let flat = world.query("list", json!({"group": "none"}));
    assert_eq!(flat["groups"], json!([{"id": "", "count": 3}]));

    let alpha = json!({"column": "job", "values": ["Alpha"]});
    assert_eq!(
        world.ids(json!({"filters": [alpha]})),
        [ids[1].as_str(), ids[2].as_str()]
    );
    let choices = world.query(
        "choices",
        json!({"column": "job", "list": {"filters": [alpha]}}),
    );
    assert_eq!(
        choices["choices"],
        json!([{"value": "Alpha", "count": 2}, {"value": "Zeta", "count": 1}])
    );
    let states = world.query("choices", json!({"column": "state", "list": {}}));
    assert_eq!(states["choices"][0], json!({"value": "ready", "count": 2}));
    let line = json!({"column": "line", "text": "marked"});
    assert_eq!(world.ids(json!({"filters": [line]})), [ids[2].as_str()]);
    let from = json!({"column": "added", "from": "2026-12-27"});
    assert!(world.ids(json!({"filters": [from]})).is_empty());
    assert_eq!(world.ids(json!({"search": "alpha two"})), [ids[1].as_str()]);
}

#[test]
fn removing_a_ready_job_can_be_taken_back() {
    let world = World::ready();
    let ids = world.wait_in_ready(&[ONE]);
    let removed = world.act("remove", json!({"id": ids[0]}));
    assert_eq!(world.query("list", json!({}))["matched"], 0);
    world
        .call("undo", json!({"undo": removed["undo"]}))
        .unwrap();
    assert_eq!(world.row(&ids[0])["state"], "ready");
}

#[test]
fn a_thousand_jobs_list_at_once() {
    let world = World::ready();
    let links: Vec<_> = (0..1000)
        .map(|n| format!("https://jobs.c{n}.example/roles/a"))
        .collect();
    world.act(
        "add",
        json!({"links": links.join("\n"), "review": false, "tailor": false, "resume": null,
            "start": false}),
    );
    let began = Instant::now();
    let list = world.query("list", json!({"sort": {"by": "job", "down": false}}));
    let took = began.elapsed();
    assert_eq!(list["matched"], 1000);
    assert_eq!(list["rows"].as_array().unwrap().len(), 50);
    eprintln!("listed 1,000 jobs in {took:?}");
    // The bound that matters is the release one; a debug build is many times slower.
    let bound = if cfg!(debug_assertions) { 1000 } else { 100 };
    assert!(took < Duration::from_millis(bound), "{took:?}");
}

fn gave(question: &str, value: &str) -> ApplyGave {
    ApplyGave {
        question: question.into(),
        value: value.into(),
    }
}

fn doing(kind: ApplyDoingKind, text: &str, given: Vec<ApplyGave>, picture: u8) -> Doing {
    Doing {
        kind,
        text: text.into(),
        given,
        picture: Some(vec![picture]),
    }
}

#[test]
fn what_a_session_does_is_seen_live_and_kept_without_passwords() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    let there = Arc::new(AtomicBool::new(false));
    let go = Arc::new(AtomicBool::new(false));
    let (reached, on) = (there.clone(), go.clone());
    world.attempt(move |_, desk, halt| {
        let form = page(desk, "The form");
        desk.answer(
            form,
            vec![
                name(),
                ask("Notice period", Some("30 days"), ApplyBasis::Stated),
            ],
        )
        .unwrap();
        desk.doing(doing(
            ApplyDoingKind::Words,
            "The form starts with your name.",
            Vec::new(),
            7,
        ));
        desk.doing(doing(
            ApplyDoingKind::Filled,
            "Filled Full name",
            vec![
                gave("Full name", "Sam Rivers"),
                gave("Password", "anything"),
                gave("One-time code", "482913"),
            ],
            8,
        ));
        // Shows a password, so its picture is not held on to.
        desk.doing(doing(
            ApplyDoingKind::SignedIn,
            &format!("Signed in with {PASSWORD}"),
            Vec::new(),
            9,
        ));
        desk.spending(Some(0.25));
        reached.store(true, Ordering::SeqCst);
        while !on.load(Ordering::SeqCst) && !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        page(
            desk,
            "Thank you for applying. Your reference number is AB-10293.",
        );
        desk.end(Claim::Applied(
            "Thank you for applying. Your reference number is AB-10293".into(),
        ))
        .unwrap();
    });
    let id = world.add("globex", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    let live = world.query("live", Value::Null);
    assert_eq!(live["job"]["id"], id);
    assert_eq!(live["words"], "The form starts with your name.");
    assert_eq!(live["page"]["title"], "Form");
    assert_eq!(live["doing"].as_array().unwrap().len(), 3);
    assert_eq!(
        live["doing"][1]["given"],
        json!([{"question": "Full name", "value": "Sam Rivers"}])
    );
    let picture = world.query("live_picture", Value::Null);
    assert_eq!(picture["data"], STANDARD.encode([8_u8]));
    assert_eq!(picture["picture"], live["picture"]);
    assert_eq!(
        world.query("list", json!({}))["now"]["line"],
        "The form starts with your name."
    );
    for seen in [live.to_string(), world.job(&id).to_string()] {
        for secret in [PASSWORD, "482913", "anything"] {
            assert!(!seen.contains(secret), "{seen}");
        }
    }
    go.store(true, Ordering::SeqCst);
    let job = world.over(&id);
    until(|| {
        world.query("live", Value::Null)["job"]
            .is_null()
            .then_some(())
    });
    assert_eq!(world.query("live", Value::Null)["ended"]["id"], id);
    assert_eq!(
        world.query("live_picture", Value::Null)["data"],
        Value::Null
    );

    assert_the_record(&world, &id, &job);
}

/// What the job's page keeps of the session above.
fn assert_the_record(world: &World, id: &str, job: &Value) {
    assert_eq!(job["reference"], "AB-10293");
    assert_eq!(job["route"][0]["site"], "jobs.globex.example");
    assert_eq!(
        job["told"],
        json!([{"question": "Notice period", "value": "30 days"}])
    );
    let attempt = &job["attempts"][0];
    assert_eq!(attempt["state"], "applied");
    // The cost is written once the session is over, which may be after the job is.
    let charged = until(|| Some(world.job(id)).filter(|job| !job["row"]["usd"].is_null()));
    assert_eq!(charged["attempts"][0]["usd"], 0.25);
    assert_eq!(charged["row"]["usd"], 0.25);
    let first = &attempt["pages"][0];
    assert_eq!(
        (&first["before"], &first["after"]),
        (&json!(true), &json!(true))
    );
    let after = world.query("picture", json!({"id": id, "page": 1, "after": true}));
    assert_eq!(after["data"], STANDARD.encode([8_u8]));
    let moments: Vec<&str> = job["timeline"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap().split(':').next().unwrap())
        .collect();
    assert_eq!(moments, ["Added", "Started", "Sent"]);
}

#[test]
fn what_the_user_tells_a_job_is_among_its_messages() {
    let world = World::ready();
    let there = held(&world, false);
    let id = world.add("globex", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    world.act("stop", json!({"id": id}));
    world.say(&id, "The apply button is at the bottom.");
    assert_eq!(world.stop_of(&id), "applied");
    let messages = world.job(&id)["messages"].clone();
    assert_eq!(messages[0]["you"], true);
    assert_eq!(messages[0]["text"], "The apply button is at the bottom.");
}

#[test]
fn time_passes_in_an_attempt_although_the_clock_stands_or_is_set_back() {
    let world = World::ready();
    let now = world.fake.now.clone();
    let there = Arc::new(AtomicBool::new(false));
    let (reached, go) = (there.clone(), Arc::new(AtomicBool::new(false)));
    let held = go.clone();
    world.attempt(move |_, desk, halt| {
        now.fetch_add(-7200, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(1100));
        desk.step("Looked at the form", false);
        reached.store(true, Ordering::SeqCst);
        while !held.load(Ordering::SeqCst) && !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    let live = world.query("live", Value::Null);
    assert!(live["seconds"].as_u64().unwrap() >= 1, "{live}");
    assert!(live["doing"][0]["seconds"].as_u64().unwrap() >= 1, "{live}");
    go.store(true, Ordering::SeqCst);
    let job = world.over(&id);
    let seconds = job["attempts"][0]["seconds"].as_u64().unwrap();
    assert!((1..60).contains(&seconds), "{job}");
}

fn arrival(picture: u8) -> Arrival {
    Arrival {
        address: "https://jobs.globex.example/apply".into(),
        title: "Form".into(),
        picture: vec![picture],
        ..Arrival::default()
    }
}

fn picture_of(world: &World, id: &str, after: bool) -> Value {
    world.query("picture", json!({"id": id, "page": 1, "after": after}))["data"].clone()
}

#[test]
fn a_page_is_pictured_on_arrival_and_after_it_was_filled() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        assert_eq!(desk.arrived(arrival(1)).unwrap(), Gate::Go);
        // Looked at again, it is the same page.
        desk.arrived(arrival(2)).unwrap();
        desk.doing(doing(ApplyDoingKind::Filled, "Filled Full name", vec![], 7));
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    let job = world.over(&id);
    let pages = pages(&job);
    assert_eq!(pages.len(), 2, "{job}");
    let form = &pages[0];
    assert_eq!(
        (&form["before"], &form["after"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(form["doing"][0]["text"], "Filled Full name");
    assert_eq!(picture_of(&world, &id, false), STANDARD.encode([1_u8]));
    assert_eq!(picture_of(&world, &id, true), STANDARD.encode([1_u8, 2, 3]));
}

#[test]
fn what_said_nothing_is_left_out_of_an_old_record() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, "The form");
        desk.step("Moved on.", false);
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    assert!(!world.over(&id).to_string().contains("Moved on."));
}

#[test]
fn the_pictures_of_version_1_are_from_after_filling() {
    let mut world = World::ready();
    let id = world.add("globex", "one");
    world.run();
    world.over(&id);
    world.engine = None;
    let path = world.dir.path().join("modules/apply/apply.db");
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch("DELETE FROM picture_after; PRAGMA user_version = 1;")
        .unwrap();
    drop(db);
    world.engine = Some(open(world.dir.path(), &world.fake));
    let form = &pages(&world.job(&id))[0];
    assert_eq!(
        (&form["before"], &form["after"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn a_reading_gives_the_sections_the_facts_and_what_the_row_says() {
    let world = World::ready();
    let noted = |name: &str, value: &str| ApplyNoted {
        name: name.into(),
        value: value.into(),
        quote: Some(format!("{value}.")),
    };
    let need = |how| ApplyNeed {
        need: "Go".into(),
        how,
        why: "Your resume says so".into(),
    };
    let reading = Reading {
        summary: "Builds services.".into(),
        duties: vec!["Keep them running".into()],
        original: "We are hiring.".into(),
        facts: vec![noted("pay", "12 LPA"), noted("experience", "1+ years")],
        watch: vec![noted("bond", "One year")],
        fit: vec![need(ApplyNeedMet::Met), need(ApplyNeedMet::Missing)],
        ..Reading::default()
    };
    *world.fake.read.lock().unwrap() = Arc::new(move |_| Posting {
        title: "one".into(),
        company: "globex".into(),
        description: "We are hiring.".into(),
        page: "We are hiring. Applications closed on Friday.".into(),
        closed: true,
        closed_quote: Some("Applications closed on Friday.".into()),
        reading: Some(reading.clone()),
        ..Posting::default()
    });
    let id = world.add("globex", "one");
    world.run();
    let job = world.over(&id);
    assert_eq!(job["row"]["pay"], "12 LPA");
    assert_eq!(job["row"]["experience"], "1+ years");
    assert_eq!(job["row"]["fit"], json!({"met": 1, "of": 2}));
    assert_eq!(job["row"]["line"], "“Applications closed on Friday.”");
    assert_eq!(job["posting"]["summary"], "Builds services.");
    assert_eq!(job["watch"][0]["name"], "bond");
    assert_eq!(job["facts"].as_array().unwrap().len(), 2);
}

const BOARD: &str = "https://www.linkedin.example/jobs/view/1";
const OWN: &str = "https://careers.umbra.example/roles/backend";

fn landed(desk: &dyn Desk, address: &str) -> Gate {
    let got = Arrival {
        address: address.into(),
        title: "Backend".into(),
        picture: vec![1],
        moved: true,
    };
    desk.arrived(got).unwrap()
}

#[test]
fn a_job_that_leads_to_one_already_sent_stops_before_it_is_filled() {
    let world = World::ready();
    let held = Arc::new(Mutex::new(Vec::new()));
    let gates = held.clone();
    world.attempt(move |_, desk, _| {
        let gate = landed(desk, OWN);
        let go = gate == Gate::Go;
        gates.lock().unwrap().push(gate);
        if go {
            fill(desk, vec![name()]);
        }
    });
    *world.fake.read.lock().unwrap() = Arc::new(|_| Posting {
        title: "Backend".into(),
        company: "Umbra".into(),
        description: "Umbra hires.".into(),
        ..Posting::default()
    });
    let first = world.add("umbra", "backend");
    world.run();
    assert_eq!(world.stop_of(&first), "applied");
    let outcome = world.act(
        "add",
        json!({"links": BOARD, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    assert!(outcome["message"].as_str().unwrap().starts_with("Added"));
    until(|| (held.lock().unwrap().len() == 2).then_some(()));
    let rows = world.query("list", json!({"stage": "over"}))["rows"].clone();
    assert_eq!(rows[0]["stop"], "already_applied", "{rows}");
    assert_eq!(
        rows[0]["line"],
        "The same posting as Backend at Umbra. Apply anyway may send a second application"
    );
    let gates = held.lock().unwrap();
    assert!(matches!(gates[1], Gate::Refused(_)), "{gates:?}");
}

#[test]
fn the_companys_own_version_leads_and_says_where_it_differs() {
    let world = World::ready();
    let version = |company: &str, years: &str, original: &str| Reading {
        site: company.into(),
        summary: original.into(),
        facts: vec![ApplyNoted {
            name: "experience".into(),
            value: years.into(),
            quote: None,
        }],
        original: original.into(),
        ..Reading::default()
    };
    let board = version("linkedin.example", "1+ years", "The board's words.");
    let theirs = Reading {
        differences: vec!["The company asks for 3 years; the job board says 1".into()],
        ..version("careers.umbra.example", "3+ years", "The company's words.")
    };
    *world.fake.read.lock().unwrap() = Arc::new(move |_| Posting {
        title: "Backend".into(),
        company: "Talent Partners".into(),
        description: "The board's words.".into(),
        reading: Some(board.clone()),
        ..Posting::default()
    });
    world.attempt(move |_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        assert!(desk.wants_version(OWN));
        assert!(!desk.wants_version(OWN), "asked for once");
        desk.version(Posting {
            company: "Umbra".into(),
            description: "The company's words.".into(),
            page: "Umbra. The company's words.".into(),
            reading: Some(theirs.clone()),
            same_job: true,
            describes: true,
            ..Posting::default()
        });
        fill(desk, vec![name()]);
    });
    world.act(
        "add",
        json!({"links": BOARD, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    world.run();
    let id = until(|| {
        let rows = world.query("list", json!({"stage": "applied"}))["rows"].clone();
        rows[0]["id"].as_str().map(str::to_owned)
    });
    let job = world.job(&id);
    assert_eq!(job["row"]["company"], "Umbra");
    assert_eq!(job["row"]["experience"], "3+ years");
    assert_eq!(job["posting"]["site"], "careers.umbra.example");
    assert_eq!(job["posting"]["original"], "The company's words.");
    assert_eq!(job["posting"]["differences"].as_array().unwrap().len(), 1);
}

#[test]
fn the_companys_form_replaces_nothing_of_the_description_read_first() {
    let world = World::ready();
    let read = |site: &str, words: &str| Reading {
        site: site.into(),
        summary: words.into(),
        original: words.into(),
        ..Reading::default()
    };
    let board = read("linkedin.example", "The board's words.");
    let form = read("careers.umbra.example", "Name. Email. Upload your CV.");
    *world.fake.read.lock().unwrap() = Arc::new(move |_| Posting {
        title: "Backend".into(),
        company: "Talent Partners".into(),
        description: "The board's words.".into(),
        reading: Some(board.clone()),
        describes: true,
        ..Posting::default()
    });
    world.attempt(move |_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        assert!(desk.wants_version(OWN));
        desk.version(Posting {
            company: "Umbra".into(),
            number: Some("R-71".into()),
            description: "Name. Email. Upload your CV.".into(),
            page: "Umbra. Name. Email. Upload your CV.".into(),
            country: "France".into(),
            reading: Some(form.clone()),
            same_job: true,
            ..Posting::default()
        });
        fill(desk, vec![name()]);
    });
    world.act(
        "limits_save",
        json!({"maxYears": null, "places": ["India"], "remote": true, "graduationYear": null}),
    );
    world.act(
        "add",
        json!({"links": BOARD, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    world.run();
    let id = until(|| {
        let rows = world.query("list", json!({"stage": "applied"}))["rows"].clone();
        rows[0]["id"].as_str().map(str::to_owned)
    });
    let job = world.job(&id);
    assert_eq!(job["row"]["company"], "Umbra");
    assert_eq!(job["posting"]["site"], "linkedin.example");
    assert_eq!(job["posting"]["original"], "The board's words.");
    assert!(
        !did(&job).contains("company's own version"),
        "{}",
        did(&job)
    );
}

#[test]
fn an_old_jobs_text_is_cleaned_once_and_without_a_page() {
    let mut world = World::ready();
    let id = world.add("globex", "one");
    world.run();
    world.over(&id);
    let raw = world.job(&id)["posting"]["original"].clone();
    // Set while nothing runs that could take it early.
    world.engine = None;
    *world.fake.cleans.lock().unwrap() = Some(Reading {
        summary: "Builds services.".into(),
        ..Reading::default()
    });
    world.engine = Some(open(world.dir.path(), &world.fake));
    let job = until(|| {
        let job = world.job(&id);
        (job["posting"]["summary"] == "Builds services.").then_some(job)
    });
    assert_eq!(job["posting"]["original"], raw);
    world.restart();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(world.fake.cleaned.lock().unwrap().len(), 1);
    assert_eq!(world.ran(), ["one"]);
}

#[test]
fn a_job_stopped_before_it_ever_ran_is_only_moved_back() {
    let world = World::ready();
    let id = world.add("globex", "one");
    let outcome = world.act("stop", json!({"id": id}));
    assert_eq!(outcome["message"], "Moved back to Ready.");
    let row = world.row(&id);
    assert_eq!(
        (&row["state"], &row["again"]),
        (&json!("ready"), &json!(false))
    );
    assert_eq!(row["line"], "Not started");
    world.act("start", json!({"ids": []}));
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
}

#[test]
fn nothing_is_told_of_a_job_the_user_stopped() {
    let world = World::ready();
    let there = held(&world, true);
    let one = world.add("globex", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    world.act("stop", json!({"id": one}));
    assert_eq!(world.stop_of(&one), "unclear");
    std::thread::sleep(Duration::from_millis(200));
    assert!(world.fake.told.lock().unwrap().is_empty());
}

/// The employer's version of the posting, asking for this many years.
fn asking_years(years: u32) -> Posting {
    let sentence = format!("We need {years} years of experience.");
    Posting {
        description: sentence.clone(),
        years: Some((years, sentence)),
        reading: Some(Reading {
            site: "careers.umbra.example".into(),
            ..Reading::default()
        }),
        same_job: true,
        describes: true,
        ..Posting::default()
    }
}

/// Adds the board's job with a limit of 3 years, and gives its id once it has left the queue.
fn through_the_board(world: &World) -> String {
    *world.fake.read.lock().unwrap() = Arc::new(|_| Posting {
        title: "Backend".into(),
        company: "Umbra".into(),
        description: "Umbra hires.".into(),
        reading: Some(Reading {
            site: "linkedin.example".into(),
            ..Reading::default()
        }),
        ..Posting::default()
    });
    world.act(
        "limits_save",
        json!({"maxYears": 3, "places": [], "remote": true, "graduationYear": null}),
    );
    world.act(
        "add",
        json!({"links": BOARD, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    world.run();
    until(|| {
        let rows = world.query("list", json!({}))["rows"].clone();
        let state = rows[0]["state"].as_str()?;
        (state == "applied" || state == "stopped")
            .then(|| rows[0]["id"].as_str().map(String::from))?
    })
}

#[test]
fn a_company_that_asks_for_more_than_the_limit_stops_the_job_before_it_is_filled() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        assert!(desk.wants_version(OWN));
        desk.version(asking_years(8));
        let _ = desk.click(1, "Submit application", true).unwrap();
    });
    let id = through_the_board(&world);
    let job = world.job(&id);
    assert_eq!(job["row"]["stop"], "not_eligible", "{job}");
    assert_eq!(
        job["row"]["line"],
        "“We need 8 years of experience”, your limit is 3"
    );
}

#[test]
fn the_last_click_waits_for_the_companys_version() {
    let world = World::ready();
    let gates = Arc::new(Mutex::new(Vec::new()));
    let kept = gates.clone();
    world.attempt(move |_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        assert!(desk.wants_version(OWN));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                desk.version(asking_years(8));
            });
            let gate = desk.click(form, "Submit application", true).unwrap();
            kept.lock().unwrap().push(gate);
        });
    });
    let id = through_the_board(&world);
    assert_eq!(world.job(&id)["row"]["stop"], "not_eligible");
    until(|| (!gates.lock().unwrap().is_empty()).then_some(()));
    assert!(matches!(gates.lock().unwrap()[0], Gate::Refused(_)));
}

#[test]
fn a_version_that_could_not_be_read_holds_nothing_up() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        assert!(desk.wants_version(OWN));
        desk.no_version();
        assert_eq!(
            desk.click(form, "Submit application", true).unwrap(),
            Gate::Go
        );
        page(desk, WORDS);
        desk.end(Claim::Applied(WORDS.into())).unwrap();
    });
    let id = through_the_board(&world);
    assert_eq!(world.job(&id)["row"]["state"], "applied");
}

#[test]
fn a_sign_in_page_in_front_does_not_hide_that_a_job_was_sent() {
    let world = World::ready();
    let held = Arc::new(Mutex::new(Vec::new()));
    let gates = held.clone();
    world.attempt(move |brief, desk, _| {
        if brief.link == OWN {
            fill(desk, vec![name()]);
            return;
        }
        let first = landed(desk, "https://careers.umbra.example/login");
        let second = landed(desk, OWN);
        gates.lock().unwrap().extend([first, second]);
    });
    *world.fake.read.lock().unwrap() = Arc::new(|_| Posting {
        title: "Backend".into(),
        company: "Umbra".into(),
        description: "Umbra hires.".into(),
        ..Posting::default()
    });
    for link in [OWN, BOARD] {
        world.act(
            "add",
            json!({"links": link, "review": false, "tailor": false, "resume": null, "start": true}),
        );
    }
    world.run();
    until(|| (held.lock().unwrap().len() == 2).then_some(()));
    let gates = held.lock().unwrap();
    assert_eq!(gates[0], Gate::Go);
    assert!(matches!(gates[1], Gate::Refused(_)), "{gates:?}");
}
