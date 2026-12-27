//! The counts and moves a list that is only partly loaded needs.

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
    let lines = checked["lines"].as_array().unwrap();
    lines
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
