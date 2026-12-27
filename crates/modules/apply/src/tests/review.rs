//! The sequences three reviews of the branch found, replayed.

use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::reach::{Arrival, Posting};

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
    assert!(matches!(gates.lock().unwrap()[0], Gate::Refused(_)));
}
