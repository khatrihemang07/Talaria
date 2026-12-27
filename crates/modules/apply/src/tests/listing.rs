//! The counts and moves a list that is only partly loaded needs.

use std::sync::atomic::Ordering;

use serde_json::json;

use super::*;

/// Ready jobs at these companies, and their ids in that order.
fn ready(world: &World, companies: &[&str]) -> Vec<String> {
    let links: Vec<String> = companies
        .iter()
        .map(|c| format!("https://jobs.{c}.example/roles/{c}"))
        .collect();
    world.act(
        "add",
        json!({"links": links.join("\n"), "review": false, "tailor": false, "resume": null,
            "start": false}),
    );
    let checked = world.query("check", json!({"text": links.join("\n")}));
    let found = checked["lines"].as_array().unwrap();
    found
        .iter()
        .map(|l| l["job"]["id"].as_str().unwrap().to_string())
        .collect()
}

fn order(world: &World) -> Vec<String> {
    let rows = world.query("list", json!({"stage": "ready"}))["rows"].clone();
    let rows = rows.as_array().unwrap();
    rows.iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_job_is_moved_first_after_another_or_to_the_end() {
    let world = World::ready();
    let ids = ready(&world, &["alpha", "beta", "gamma"]);
    let [a, b, c] = [&ids[0], &ids[1], &ids[2]];
    world.act("reorder", json!({"id": c, "first": true}));
    assert_eq!(order(&world), [c.clone(), a.clone(), b.clone()]);
    world.act("reorder", json!({"id": c, "after": a}));
    assert_eq!(order(&world), [a.clone(), c.clone(), b.clone()]);
    world.act("reorder", json!({"id": a}));
    assert_eq!(order(&world), [c.clone(), b.clone(), a.clone()]);
    let both = world.try_act("reorder", json!({"id": a, "after": b, "first": true}));
    assert_eq!(both.unwrap_err().code, ErrorCode::Validation);
}

#[test]
fn startable_counts_every_ready_job_the_user_did_not_stop() {
    let world = World::ready();
    ready(&world, &["alpha", "beta"]);
    let stages = || world.query("list", json!({"stage": "applied"}))["stages"].clone();
    assert_eq!(stages()["startable"], 2);
    let id = world.add("gamma", "one");
    world.act("stop", json!({"id": id}));
    // One that never ran is only moved back, and starts with the rest.
    assert_eq!(
        (&stages()["ready"], &stages()["startable"]),
        (&json!(3), &json!(3))
    );
}

#[test]
fn an_order_with_nothing_left_to_undo_says_so() {
    let world = World::ready();
    let ids = ready(&world, &["alpha", "beta"]);
    let moved = world.act("reorder", json!({"id": ids[1], "first": true}));
    for id in &ids {
        world.act("remove", json!({"id": id}));
    }
    let undone = world.call("undo", json!({"undo": moved["undo"]}));
    assert_eq!(undone.unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn a_week_before_this_one_always_has_a_later_one() {
    let world = World::ready();
    ready(&world, &["alpha"]);
    let week =
        |day: &str| world.query("list", json!({"week": day, "stage": "applied"}))["week"].clone();
    assert_eq!(week("2026-12-10")["later"], true);
    assert_eq!(week("2026-12-26")["later"], false);
}

#[test]
fn the_state_filter_tells_stopped_by_you_from_ready() {
    let world = World::ready();
    let ids = ready(&world, &["alpha"]);
    let there = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reached = there.clone();
    world.attempt(move |_, _, halt| {
        reached.store(true, Ordering::SeqCst);
        while !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    let id = world.add("gamma", "one");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    world.act("stop", json!({"id": id}));
    let choices = world.query("choices", json!({"column": "state", "list": {}}))["choices"].clone();
    let values: Vec<&str> = choices
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["value"].as_str().unwrap())
        .collect();
    assert!(
        values.contains(&"stopped_by_you") && values.contains(&"ready"),
        "{values:?}"
    );
    let only = |value: &str| {
        let filter = json!({"column": "state", "values": [value]});
        let rows = world.query("list", json!({"filters": [filter]}))["rows"].clone();
        let rows = rows.as_array().unwrap().clone();
        rows.iter().map(|r| r["id"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(only("stopped_by_you"), [json!(id)]);
    assert_eq!(only("ready"), [json!(ids[0])]);
}

#[test]
fn cleaning_waits_while_the_queue_is_paused() {
    let mut world = World::ready();
    let id = world.add("globex", "one");
    world.run();
    world.over(&id);
    world.act("pause", serde_json::Value::Null);
    world.engine = None;
    *world.fake.cleans.lock().unwrap() = Some(crate::reading::Reading {
        summary: "Builds services.".into(),
        ..crate::reading::Reading::default()
    });
    world.engine = Some(open(world.dir.path(), &world.fake));
    std::thread::sleep(Duration::from_millis(300));
    assert!(world.fake.cleaned.lock().unwrap().is_empty());
    world.run();
    until(|| (!world.fake.cleaned.lock().unwrap().is_empty()).then_some(()));
    until(|| (world.job(&id)["attempts"][0]["usd"] == 0.02).then_some(()));
}

#[test]
fn a_quoted_sentence_that_begins_like_our_own_is_still_quoted() {
    let world = World::ready();
    let sentence = "The job is in a fast team and needs 8 years.";
    *world.fake.read.lock().unwrap() = Arc::new(move |_| crate::reach::Posting {
        title: "one".into(),
        company: "globex".into(),
        description: sentence.into(),
        years: Some((8, sentence.into())),
        ..crate::reach::Posting::default()
    });
    world.act(
        "limits_save",
        json!({"maxYears": 3, "places": [], "remote": true, "graduationYear": null}),
    );
    let id = world.add("globex", "one");
    world.run();
    assert_eq!(
        world.over(&id)["row"]["line"],
        "“The job is in a fast team and needs 8 years”, your limit is 3"
    );
}
