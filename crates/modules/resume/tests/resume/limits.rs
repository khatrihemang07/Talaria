//! One page, always, and no work that is left hanging.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::ErrorCode;

use crate::{World, draft, edits, lines, said, until};

const LONG: &str = "Rewrote the whole of the nightly import of invoices as a service that picks \
    up where it stopped, keeps what it has done, tells the team what went wrong and why, and can \
    be run again by hand on any one day without doing anything over again";

fn line_ids(page: &Value) -> Vec<String> {
    page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["title"] != "Headline")
        .flat_map(|s| s["lines"].as_array().unwrap())
        .map(|l| l["id"].as_str().unwrap().to_string())
        .collect()
}

/// Every line of the page has its place on the first page, so there is no second.
fn assert_one_page(world: &World, id: &str, page: &Value) {
    let boxed = world.boxed(id);
    for line in line_ids(page) {
        assert!(boxed.contains(&line), "{line} is not on page one: {page}");
    }
}

#[test]
fn a_long_record_still_makes_one_page() {
    let world = World::filled();
    for year in 2001..2019 {
        let name = format!("Company {year}");
        world.act(
            "entry_save",
            json!({"id": null, "kind": "job", "name": name, "role": "Engineer", "place": "",
                "start": format!("{year}-01"), "end": format!("{year}-12"), "current": false,
                "link": "", "repo": null}),
        );
        let entries = world.overview()["entries"].clone();
        let found = entries
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name);
        let job = found.unwrap()["id"].as_str().unwrap().to_string();
        world.add(
            &job,
            &format!("Import {year}"),
            &format!("{LONG} in {year}"),
            &[],
        );
    }
    let summary = "Builds services that hold up under load. ".repeat(20);
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        value["summary"] = said(&summary, &[]);
        Ok(value)
    });
    let (id, page) = world.general();
    assert_eq!(page["state"], "ready", "{page}");
    assert_one_page(&world, &id, &page);
    let summary = lines(&page)
        .into_iter()
        .find(|l| l.starts_with("Builds services"))
        .unwrap();
    assert!(summary.len() <= 420 && summary.ends_with('.'), "{summary}");
}

#[test]
fn what_cannot_be_one_page_is_not_made() {
    let world = World::filled();
    for n in 0..80 {
        world.entry("achievement", &format!("Prize number {n}"), None);
    }
    let (id, page) = world.general();
    assert_eq!(page["state"], "failed", "{page}");
    assert!(
        page["note"].as_str().unwrap().contains("one page"),
        "{page}"
    );
    assert!(!world.kept_pdf(&id).exists());
}

#[test]
fn a_change_that_no_longer_fits_is_refused_and_nothing_changes() {
    let world = World::filled();
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    for n in 1..=20 {
        world.add(
            &job,
            &format!("Task {n}"),
            &format!("Ran task number {n} by hand"),
            &[],
        );
    }
    let (id, page) = world.general();
    let long: String = format!("{LONG}. ").repeat(2).chars().take(590).collect();
    let mut refused = None;
    for line in line_ids(&page).iter().filter(|l| l.starts_with('l')) {
        let before = lines(&world.page(&id));
        let saved = world.try_act("line_save", json!({"id": id, "line": line, "text": long}));
        if let Err(e) = saved {
            assert_eq!(lines(&world.page(&id)), before);
            refused = Some(e);
            break;
        }
    }
    let refused = refused.expect("a page's worth of long lines is refused");
    assert_eq!(refused.code, ErrorCode::Validation);
    assert_eq!(
        refused.message,
        "That does not fit on one page. Shorten it or take another line out."
    );
    // Asked in words, what does not fit is not offered as done.
    let h = world.highlights(&job)[0]["id"].clone();
    let added: Vec<Value> = (0..30)
        .map(|_| json!({"line": null, "highlight": h, "text": format!("{LONG}."), "names": []}))
        .collect();
    world.ai.answer("change", edits(added));
    world.act(
        "change_say",
        json!({"id": id, "text": "Say it thirty times"}),
    );
    let change = world.changed(&id);
    assert!(change["lines"].as_array().unwrap().len() < 30, "{change}");
}

#[test]
fn a_change_that_pushes_a_line_off_the_page_says_which() {
    let world = World::filled();
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    for n in 1..=20 {
        world.add(
            &job,
            &format!("Task {n}"),
            &format!("Ran task number {n} by hand"),
            &[],
        );
    }
    let (id, page) = world.general();
    let long: String = format!("{LONG}. ").repeat(2).chars().take(590).collect();
    let mut said = false;
    for line in line_ids(&page).iter().filter(|l| l.starts_with('l')) {
        let before = world.page(&id);
        let Ok(saved) = world.try_act("line_save", json!({"id": id, "line": line, "text": long}))
        else {
            break;
        };
        let now = world.page(&id);
        let kept = line_ids(&now);
        let gone: Vec<String> = before["sections"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["title"] != "Headline")
            .flat_map(|s| s["lines"].as_array().unwrap())
            .filter(|l| !kept.iter().any(|k| l["id"] == k.as_str()))
            .map(|l| l["text"].as_str().unwrap().to_string())
            .collect();
        let message = saved["message"].as_str().unwrap();
        if gone.is_empty() {
            assert_eq!(message, "Saved.", "{now}");
            continue;
        }
        said = true;
        assert!(message.contains("Lines that did not fit:"), "{message}");
        let start: String = gone[0].replace("**", "").chars().take(20).collect();
        assert!(message.contains(&start), "{message} {gone:?}");
    }
    assert!(said, "long lines push others off a full page");
}

#[test]
fn each_request_may_take_as_long_as_it_needs_and_no_longer() {
    let world = World::filled();
    world.tailor("A posting.");
    for (purpose, minutes) in [
        ("wants", 2),
        ("pitch", 2),
        ("write", 4),
        ("judge", 2),
        ("fill", 3),
    ] {
        for request in world.ai.requests(purpose) {
            assert_eq!(
                request.time_limit,
                Duration::from_mins(minutes),
                "{purpose}"
            );
        }
    }
}

#[test]
fn a_page_removed_while_made_comes_back_as_one_that_can_be_made_again() {
    let world = World::filled();
    let held = world.ai.hold("write");
    let role = world.overview()["general"][0]["id"].clone();
    world.act("make", json!({"id": role}));
    let id = world.overview()["general"][0]["page"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    until(|| world.ai.requests("write").pop());
    let removed = world.id_act("page_remove", &id);
    held.store(true, Ordering::SeqCst);
    world.undo(&removed);
    assert_eq!(world.page(&id)["state"], "failed");
    world.id_act("make_again", &id);
    assert_eq!(world.made(&id)["state"], "ready");
}

#[test]
fn a_pdf_that_is_missing_is_drawn_again_when_read() {
    let mut world = World::filled();
    let (id, _) = world.general();
    let kept = world.kept_pdf(&id);
    // Written just after the page is stored.
    until(|| kept.exists().then_some(()));
    std::fs::remove_file(&kept).unwrap();
    world.restart();
    let file = world.query("file", json!({"id": id}));
    assert!(file["data"].as_str().unwrap().len() > 100);
    assert!(kept.exists());
}
