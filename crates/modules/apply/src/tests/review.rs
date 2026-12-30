//! The sequences three reviews of the branch found, replayed.

use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::reach::{Arrival, Posting};
use crate::reading::Reading;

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

/// Every posting is the same role, so that only the addresses tell jobs apart.
fn one_role(world: &World) {
    *world.fake.read.lock().unwrap() = Arc::new(|_| Posting {
        title: "Backend".into(),
        company: "Umbra".into(),
        description: "Umbra hires.".into(),
        ..Posting::default()
    });
}

/// Adds a link to start and gives the job's id.
fn added(world: &World, link: &str) -> String {
    world.act(
        "add",
        json!({"links": link, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    let checked = world.query("check", json!({"text": link}));
    checked["lines"][0]["job"]["id"].as_str().unwrap().into()
}

const OFFICE: &str = "Can you work from the office?";

/// The board's job gets to the company's page and stops with a question; the direct link is
/// added after it and ends as `direct` says. Then the question is answered.
fn answered_after_the_direct_link(
    world: &World,
    direct: impl Fn(&dyn Desk) + Send + Sync + 'static,
    gates: &Arc<Mutex<Vec<Gate>>>,
) -> (String, String) {
    one_role(world);
    let kept = gates.clone();
    let first = AtomicBool::new(true);
    world.attempt(move |brief, desk, _| {
        if brief.link == OWN {
            landed(desk, OWN);
            direct(desk);
        } else if first.swap(false, Ordering::SeqCst) {
            assert_eq!(landed(desk, OWN), Gate::Go);
            let form = page(desk, "The form");
            let asked = ask(OFFICE, None, ApplyBasis::You);
            desk.answer(form, vec![name(), asked]).unwrap();
            desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
                .unwrap();
        } else {
            // Straight to the form, past every page that was got to before.
            let form = page(desk, "The form");
            let answer = ask(OFFICE, Some("Yes"), ApplyBasis::You);
            desk.answer(form, vec![name(), answer]).unwrap();
            let gate = desk.click(form, "Submit application", true).unwrap();
            kept.lock().unwrap().push(gate);
        }
    });
    let board = added(world, BOARD);
    world.run();
    assert_eq!(world.stop_of(&board), "questions");
    let own = added(world, OWN);
    world.over(&own);
    world.answer(&world.questions()[0], "Yes");
    (board, own)
}

#[test]
fn a_job_answered_after_the_same_one_was_sent_by_another_link_is_not_sent() {
    let world = World::ready();
    let gates = Arc::new(Mutex::new(Vec::new()));
    let send = |desk: &dyn Desk| drop(fill(desk, vec![name()]));
    let (board, _) = answered_after_the_direct_link(&world, send, &gates);
    until(|| (world.job(&board)["row"]["stop"] == "already_applied").then_some(()));
    // The job stops inside the click, before the click has returned.
    until(|| (!gates.lock().unwrap().is_empty()).then_some(()));
    assert!(matches!(gates.lock().unwrap()[0], Gate::Refused(_)));
    let line = world.job(&board)["row"]["line"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        line.starts_with("The same posting as Backend at Umbra"),
        "{line}"
    );
    assert!(line.contains("second"), "{line}");
    // Deliberately, it still goes.
    world.act("apply_anyway", json!({"id": board}));
    until(|| (gates.lock().unwrap().len() == 2).then_some(()));
    assert_eq!(gates.lock().unwrap()[1], Gate::Go);
}

#[test]
fn a_job_whose_last_click_may_have_been_made_counts_as_sent() {
    let world = World::ready();
    let gates = Arc::new(Mutex::new(Vec::new()));
    let unclear = |desk: &dyn Desk| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        desk.click(form, "Submit application", true).unwrap();
        desk.end(Claim::Unclear("Nothing says".into())).unwrap();
    };
    let (board, _) = answered_after_the_direct_link(&world, unclear, &gates);
    until(|| (world.job(&board)["row"]["stop"] == "already_applied").then_some(()));
    // The job stops inside the click, before the click has returned.
    until(|| (!gates.lock().unwrap().is_empty()).then_some(()));
    assert!(matches!(gates.lock().unwrap()[0], Gate::Refused(_)));
}

/// A job to review that has been approved and waits in the queue.
fn approved(world: &World, gates: &Arc<Mutex<Vec<bool>>>) -> String {
    let seen = gates.clone();
    world.attempt(move |brief, desk, _| {
        seen.lock().unwrap().push(brief.approved);
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Review, String::new()))
            .unwrap();
    });
    let link = "https://jobs.globex.example/roles/one";
    world.act(
        "add",
        json!({"links": link, "review": true, "tailor": false, "resume": null, "start": true}),
    );
    let id = world.query("check", json!({"text": link}))["lines"][0]["job"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    world.act("pause", serde_json::Value::Null);
    world.act("send", json!({"id": id}));
    id
}

#[test]
fn undoing_a_change_of_options_gives_no_approval_back() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let id = approved(&world, &seen);
    let changed = world.act(
        "change",
        json!({"id": id, "review": false, "tailor": false, "resume": null}),
    );
    world
        .call("undo", json!({"undo": changed["undo"]}))
        .unwrap();
    world.run();
    until(|| (seen.lock().unwrap().len() >= 2).then_some(()));
    assert!(!seen.lock().unwrap()[1], "sent without being looked at");
}

#[test]
fn a_change_of_options_is_not_undone_once_an_attempt_began() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let id = approved(&world, &seen);
    let changed = world.act(
        "change",
        json!({"id": id, "review": false, "tailor": false, "resume": null}),
    );
    // The browser fails, so the job is queued again.
    let fault = AppError::new(ErrorCode::Io, "The browser did not answer.");
    world.fake.faults.lock().unwrap().push_back(fault);
    world.attempt(|_, desk, _| {
        page(desk, "The form");
    });
    world.run();
    until(|| {
        let job = world.job(&id);
        (job["row"]["attempts"] == 2 && job["row"]["state"] == "queued").then_some(())
    });
    let undone = world.call("undo", json!({"undo": changed["undo"]}));
    assert!(undone.is_err(), "{undone:?}");
}

/// The employer's version asking for this many years.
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

/// The board's job, with a limit of 3 years: its first attempt does `first` on the company's
/// page and stops with a question, which is then answered.
fn asked_at_the_company(
    world: &World,
    first: impl Fn(&dyn Desk) + Send + Sync + 'static,
    second: impl Fn(&dyn Desk) + Send + Sync + 'static,
) -> String {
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
    let begun = AtomicBool::new(false);
    world.attempt(move |_, desk, _| {
        assert_eq!(landed(desk, OWN), Gate::Go);
        if begun.swap(true, Ordering::SeqCst) {
            second(desk);
            return;
        }
        first(desk);
        let form = page(desk, "The form");
        let asked = ask(OFFICE, None, ApplyBasis::You);
        desk.answer(form, vec![name(), asked]).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = added(world, BOARD);
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    world.answer(&world.questions()[0], "Yes");
    id
}

#[test]
fn a_version_read_for_an_attempt_that_is_over_is_kept_and_holds_the_next_last_click() {
    let world = World::ready();
    let gates = Arc::new(Mutex::new(Vec::new()));
    let kept = gates.clone();
    let waiting = Arc::new(AtomicBool::new(false));
    let there = waiting.clone();
    let id = asked_at_the_company(
        &world,
        |desk| assert!(desk.wants_version(OWN)),
        move |desk| {
            // Under way still, so not asked for again.
            assert!(!desk.wants_version(OWN));
            let form = page(desk, "The form");
            let answer = ask(OFFICE, Some("Yes"), ApplyBasis::You);
            desk.answer(form, vec![name(), answer]).unwrap();
            there.store(true, Ordering::SeqCst);
            let gate = desk.click(form, "Submit application", true).unwrap();
            kept.lock().unwrap().push(gate);
        },
    );
    until(|| waiting.load(Ordering::SeqCst).then_some(()));
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        gates.lock().unwrap().is_empty(),
        "the last click did not wait"
    );
    let first = world.fake.desks.lock().unwrap()[0].clone();
    first.version(asking_years(8));
    until(|| (world.job(&id)["row"]["stop"] == "not_eligible").then_some(()));
    until(|| (!gates.lock().unwrap().is_empty()).then_some(()));
    assert!(matches!(gates.lock().unwrap()[0], Gate::Refused(_)));
}

#[test]
fn a_version_that_was_let_go_is_asked_for_again() {
    let world = World::ready();
    let again = Arc::new(Mutex::new(Vec::new()));
    let kept = again.clone();
    let id = asked_at_the_company(
        &world,
        // The user stopped the reading with the job: nothing was learnt.
        |desk| {
            assert!(desk.wants_version(OWN));
            desk.no_version();
        },
        move |desk| kept.lock().unwrap().push(desk.wants_version(OWN)),
    );
    until(|| (!again.lock().unwrap().is_empty()).then_some(()));
    // A session that says nothing is tried again, and that one finds it under way.
    assert!(again.lock().unwrap()[0], "{id}");
}

#[test]
fn what_is_left_of_an_older_reading_does_not_let_the_click_of_a_newer_go() {
    let world = World::ready();
    let gates = Arc::new(Mutex::new(Vec::new()));
    let kept = gates.clone();
    let waiting = Arc::new(AtomicBool::new(false));
    let there = waiting.clone();
    asked_at_the_company(
        &world,
        |desk| {
            assert!(desk.wants_version(OWN));
            desk.no_version();
        },
        move |desk| {
            assert!(desk.wants_version(OWN));
            let form = page(desk, "The form");
            let answer = ask(OFFICE, Some("Yes"), ApplyBasis::You);
            desk.answer(form, vec![name(), answer]).unwrap();
            there.store(true, Ordering::SeqCst);
            let gate = desk.click(form, "Submit application", true).unwrap();
            kept.lock().unwrap().push(gate);
        },
    );
    until(|| waiting.load(Ordering::SeqCst).then_some(()));
    let desks = world.fake.desks.lock().unwrap().clone();
    desks[0].no_version();
    std::thread::sleep(Duration::from_millis(200));
    assert!(gates.lock().unwrap().is_empty(), "let go by the older one");
    desks[1].version_failed();
    until(|| (!gates.lock().unwrap().is_empty()).then_some(()));
    assert_eq!(gates.lock().unwrap()[0], Gate::Go);
}

#[test]
fn a_change_of_options_does_not_take_a_job_back_from_the_queue() {
    let world = World::ready();
    let link = "https://jobs.globex.example/roles/one";
    let id = added(&world, link);
    let path = world.dir.path().join("modules/apply/apply.db");
    let taken: Box<dyn FnOnce() + Send> = Box::new(move || {
        let db = rusqlite::Connection::open(path).unwrap();
        db.execute(
            "UPDATE job SET data = json_set(data, '$.state', 'running', '$.attempt', 1)",
            [],
        )
        .unwrap();
    });
    // The first read is inside the transaction that counts the act.
    *world.fake.meanwhile.lock().unwrap() = Some((std::thread::current().id(), 1, taken));
    let changed = world.try_act(
        "change",
        json!({"id": id, "review": true, "tailor": false, "resume": null}),
    );
    assert!(changed.is_err(), "{changed:?}");
    assert_eq!(world.job(&id)["row"]["state"], "running");
}
