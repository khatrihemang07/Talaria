//! The one rewrite of a page, and the check of what it changed.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use talaria_core::AiRequest;

use crate::{World, again, cold, is_cold, lines, marked, read, rewritten, truth, until, wants};

const SEARCH: &str = "Built search over 2,000 recipes with C++";
const BETTER: &str = "Built the recipe search of the app in C++, across 2,000 recipes";

/// The id of the line the rewrite is given that starts like this.
fn id_of(request: &AiRequest, start: &str) -> String {
    let page = read(request, "page");
    let all = page["lines"].as_array().unwrap().iter();
    let mut found = all.filter(|l| l["text"].as_str().is_some_and(|t| t.starts_with(start)));
    found.next().unwrap()["id"].as_str().unwrap().to_string()
}

/// Rewrites the line that starts like `start` as `text`.
fn rewriter(world: &World, start: &'static str, text: &'static str) {
    world.ai.on("fill", move |request| {
        let id = id_of(request, start);
        Ok(rewritten(vec![again(&id, text, &[])]))
    });
}

#[test]
fn a_want_shown_by_a_row_of_skills_follows_it_through_a_rewrite() {
    let world = World::filled();
    world.ai.answer(
        "wants",
        wants(&[("Storing data", false), ("Writing code", false)]),
    );
    world.ai.on("write", |request| {
        let mut value = crate::draft(request);
        value["skills"] = json!([
            crate::row("Languages", &["Go", "C++"]),
            crate::row("Data", &["Postgres"]),
        ]);
        value["wants"] = json!([{"want": 0, "met": "shown", "by": "s2"},
            {"want": 1, "met": "shown", "by": "s1"}]);
        Ok(value)
    });
    world.ai.on("fill", |_| {
        let mut answer = rewritten(vec![]);
        answer["skills"] = json!([crate::row("Databases", &["Postgres"])]);
        Ok(answer)
    });
    let (_, page) = world.general();
    // The row that showed the first is now the only one; the other's is gone.
    assert_eq!(page["wants"][0]["met"], "shown", "{page}");
    assert_eq!(page["wants"][1]["met"], "gap", "{page}");
}

#[test]
fn a_page_is_rewritten_once_with_what_was_found_and_only_the_changes_are_checked() {
    let world = World::filled();
    rewriter(&world, "Built search", BETTER);
    world.ai.on("judge", |request| {
        Ok(if is_cold(request) {
            cold(&["No scale shown"])
        } else {
            truth(&[])
        })
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(BETTER), "{text}");
    assert!(!text.contains(SEARCH), "{text}");
    assert_eq!(world.ai.requests("write").len(), 1);
    assert_eq!(world.ai.requests("fill").len(), 1);
    let asked = &world.ai.requests("fill")[0];
    let notes = read(asked, "notes");
    assert_eq!(notes["cold"]["missing"], json!(["No scale shown"]));
    assert_eq!(notes["rows"][0]["text"]["rows"], 1, "{notes}");
    assert!(notes["rows"][0]["text"]["last"].as_f64().unwrap() > 0.2);
    assert!(notes["page_full"].as_f64().unwrap() > 0.05, "{notes}");
    let checked = world.ai.requests("judge");
    assert_eq!(checked.len(), 3);
    let changed = read(&checked[2], "changed");
    let ids: Vec<&str> = changed
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["headline", "summary", "l2"], "{changed}");
}

#[test]
fn a_rewording_the_check_refuses_leaves_the_old_one() {
    let world = World::filled();
    rewriter(&world, "Built search", BETTER);
    world.ai.on("judge", |request| {
        if is_cold(request) {
            return Ok(cold(&[]));
        }
        Ok(if marked(request, "changed").is_some() {
            truth(&[("l2", "of the app")])
        } else {
            truth(&[])
        })
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(SEARCH), "{text}");
    assert!(!text.contains(BETTER), "{text}");
}

#[test]
fn a_change_that_cannot_be_checked_is_not_used() {
    let world = World::filled();
    rewriter(&world, "Built search", BETTER);
    world.ai.on("judge", |request| {
        if is_cold(request) {
            return Ok(cold(&[]));
        }
        Ok(if marked(request, "changed").is_some() {
            json!("no")
        } else {
            truth(&[])
        })
    });
    let (_, page) = world.general();
    assert_eq!(page["state"], "ready", "{page}");
    assert!(lines(&page).join("\n").contains(SEARCH));
    assert_eq!(world.ai.requests("judge").len(), 4);
}

#[test]
fn a_rewording_the_highlights_do_not_hold_keeps_the_old_words() {
    let world = World::filled();
    rewriter(
        &world,
        "Built search",
        "Built search that 5,000 cooks use every day",
    );
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(SEARCH), "{text}");
    assert!(!text.contains("5,000"), "{text}");
    // Nothing changed, so nothing was checked again.
    assert_eq!(world.ai.requests("judge").len(), 2);
}

#[test]
fn a_rewrite_that_cannot_be_read_leaves_the_page() {
    let world = World::filled();
    world.ai.answer("fill", json!("no"));
    let (_, page) = world.general();
    assert_eq!(page["state"], "ready", "{page}");
    assert!(lines(&page).join("\n").contains(SEARCH));
}

#[test]
fn a_line_in_the_users_own_words_is_never_rewritten() {
    const OWN: &str = "Built recipe search";
    let world = World::filled();
    let (id, page) = world.general();
    let search = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["text"] == SEARCH)
        .unwrap()["id"]
        .clone();
    world.act("line_save", json!({"id": id, "line": search, "text": OWN}));
    rewriter(&world, "Built recipe", BETTER);
    world.id_act("make_again", &id);
    assert!(lines(&world.made(&id)).contains(&OWN.to_string()));
}

#[test]
fn a_line_given_nothing_goes_unless_it_is_all_a_job_or_a_project_has() {
    let world = World::filled();
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    world.add(&job, "Reports", "Wrote the monthly reports", &[]);
    world.ai.on("fill", |request| {
        let gone = |start: &str| {
            json!({"id": id_of(request, start), "text": null,
            "short": null, "names": []})
        };
        Ok(rewritten(vec![
            gone("Wrote the monthly"),
            gone("Built search"),
        ]))
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(!text.contains("monthly reports"), "{text}");
    assert!(text.contains(SEARCH), "{text}");
    assert_eq!(page["spare"], json!([]));
}

#[test]
fn an_entry_that_loses_its_last_line_to_the_rewrite_leaves_no_head_behind() {
    let world = World::filled();
    for name in ["Tidepool", "Harbour"] {
        let project = world.entry("project", name, None);
        world.add(&project, name, &format!("Built the {name} tool"), &[]);
    }
    world.ai.on("pitch", |request| Ok(crate::pitch(request)));
    // The last in the order is the third project.
    world.ai.on("fill", |request| {
        let page = read(request, "page");
        let last = page["lines"].as_array().unwrap().last().unwrap()["id"].clone();
        Ok(rewritten(vec![
            json!({"id": last, "text": null, "short": null, "names": []}),
        ]))
    });
    let (id, _) = world.general();
    let file = world.dir.path().join("modules/resume/resume.db");
    let db = rusqlite::Connection::open(file).unwrap();
    let held = "SELECT data FROM thing WHERE kind = 'page' AND id = ?1";
    let stored: String = db.query_row(held, [id], |r| r.get(0)).unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    let sections = stored["content"]["sections"].as_array().unwrap();
    let projects = sections.iter().find(|s| s["title"] == "Projects").unwrap();
    assert_eq!(
        projects["blocks"].as_array().unwrap().len(),
        2,
        "{projects}"
    );
}

#[test]
fn a_named_want_missing_from_the_page_is_passed_to_the_rewrite_musts_first() {
    let world = World::filled();
    let mut asked = wants(&[("Terraform", true), ("Java", true), ("Go", true)]);
    asked["wants"][0]["must"] = json!(false);
    world.ai.answer("wants", asked);
    world.ai.on("fill", |_| {
        let mut answer = rewritten(vec![]);
        answer["stretched"] = json!([{"name": "Java", "from": "C++", "why": "Close"}]);
        answer["skills"] = json!([crate::row("Languages", &["C++", "Java"])]);
        Ok(answer)
    });
    let (_, page) = world.general();
    let notes = read(&world.ai.requests("fill")[0], "notes");
    assert_eq!(notes["wanted"], json!(["Java", "Terraform"]), "{notes}");
    assert_eq!(page["stretched"][0]["name"], "Java", "{page}");
    assert_eq!(page["wants"][1]["met"], "stretched");
    assert!(lines(&page).join("\n").contains("**Languages:** C++, Java"));
}

#[test]
fn a_rewrite_removed_page_is_not_checked() {
    let world = World::filled();
    let held = world.ai.hold("fill");
    let role = world.overview()["general"][0]["id"].clone();
    world.act("make", json!({"id": role}));
    let id = world.overview()["general"][0]["page"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    until(|| world.ai.requests("fill").pop());
    world.id_act("page_remove", &id);
    held.store(true, Ordering::SeqCst);
    assert_eq!(world.overview()["general"][0]["page"], Value::Null);
}

#[test]
fn a_rewording_of_which_only_the_short_one_holds_does_not_cost_the_line_what_it_told() {
    let world = World::filled();
    world.ai.on("fill", |request| {
        let id = id_of(request, "Built search");
        let mut line = again(&id, "Built search over 2,000 recipes for 900 cooks", &[]);
        line["short"] = json!("Built recipe search");
        Ok(rewritten(vec![line]))
    });
    let (_, page) = world.general();
    let text = lines(&page);
    assert!(text.contains(&SEARCH.to_string()), "{text:?}");
}
