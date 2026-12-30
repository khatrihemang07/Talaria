//! What trying it in a browser turned up.

use base64::Engine as _;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode};

use crate::{World, draft, edits, highlight, lines, nothing, row, said, wants};

fn written(world: &World, change: impl Fn(&mut Value) + Send + Sync + 'static) {
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        change(&mut value);
        Ok(value)
    });
}

fn entry_of(world: &World, name: &str) -> String {
    let entries = world.overview()["entries"].clone();
    let found = entries
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == name);
    found.unwrap()["id"].as_str().unwrap().to_string()
}

fn refused(result: Result<Value, AppError>, message: &str) {
    let error = result.unwrap_err();
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Validation, message)
    );
}

#[test]
fn a_line_added_for_work_that_had_none_is_on_the_page_that_is_kept() {
    let world = World::filled();
    // A third project, which the pitch leaves out: neither it nor its highlight has a line.
    let third = world.entry("project", "Tidepool", None);
    world.add(&third, "Study", "Built a study tool", &["C++"]);
    world.ai.on("pitch", |request| {
        let mut pitched = crate::pitch(request);
        let record = crate::read(request, "record");
        let tidepool = record.as_array().unwrap().iter();
        let id = tidepool
            .filter(|e| e["name"] == "Tidepool")
            .map(|e| e["id"].clone())
            .next()
            .unwrap();
        pitched["outline"]
            .as_array_mut()
            .unwrap()
            .retain(|under| under["entry"] != id);
        Ok(pitched)
    });
    // And a second one with something to show.
    let second = world.entry("project", "Harbour", None);
    world.add(&second, "Tides", "Built a tide table", &[]);
    let (id, page) = world.general();
    assert!(!lines(&page).join("\n").contains("study tool"), "{page}");
    let h = world.highlights(&third)[0]["id"].clone();
    let added = json!({"line": null, "highlight": h, "text": "Built a study tool in C++", "names": ["C++"]});
    let ghost = json!({"line": "l999", "highlight": null, "text": "Ghost", "names": []});
    world.ai.answer("change", edits(vec![added, ghost]));
    world.act("change_say", json!({"id": id, "text": "Add the search"}));
    let change = world.changed(&id);
    assert_eq!(change["lines"].as_array().unwrap().len(), 1, "{change}");
    let proposed = world.query("drawing", json!({"id": id}));
    world.id_act("change_keep", &id);
    let now = lines(&world.page(&id));
    let at = now.iter().position(|l| l == "Built a study tool in C++");
    // With what was used there above it.
    assert_eq!(now[at.unwrap() - 1], "**Technologies:** C++", "{now:?}");
    assert_eq!(world.query("drawing", json!({"id": id})), proposed);
}

#[test]
fn every_job_keeps_a_line_in_its_own_words() {
    let world = World::filled();
    world.ai.on("judge", |request| {
        if crate::is_cold(request) {
            return Ok(crate::cold(&[]));
        }
        let all = crate::read(request, "lines");
        let ids: Vec<Value> = all
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["highlights"].is_array())
            .map(|l| json!({"id": l["id"], "words": l["text"]}))
            .collect();
        Ok(json!({ "unsupported": ids }))
    });
    let job = entry_of(&world, "Maplewood");
    let h = world.highlights(&job)[0]["id"].clone();
    world.act(
        "highlight_save",
        json!({"id": h, "entry": job, "title": "Import", "before": "", "with": ["Go"],
            "did": "rewrote the invoice import in Go.", "result": "Runs in 6 minutes.", "details": []}),
    );
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(
        text.contains("Rewrote the invoice import in Go. Runs in 6 minutes"),
        "{text}"
    );
    assert!(!text.contains("minutes."), "{text}");
}

#[test]
fn a_highlight_needs_what_was_done() {
    let world = World::filled();
    let job = entry_of(&world, "Maplewood");
    let save = world.try_act(
        "highlight_save",
        json!({"id": null, "entry": job, "title": "Only a title", "before": "", "did": " ",
            "with": [], "result": "", "details": []}),
    );
    refused(save, "Say what you did.");
}

#[test]
fn an_entry_cannot_end_before_it_starts() {
    let world = World::filled();
    let save = |start: &str, end: &str| {
        world.try_act(
            "entry_save",
            json!({"id": null, "kind": "job", "name": "Fieldnote", "role": "", "place": "",
                "start": start, "end": end, "current": false, "link": "", "repo": null}),
        )
    };
    for (start, end) in [
        ("2025-06", "2025-05"),
        ("2025", "2024-12"),
        ("2025-01", "2024"),
    ] {
        refused(save(start, end), "The end cannot be before the start.");
    }
    save("2025-06", "2025").unwrap();
}

#[test]
fn a_name_that_is_there_already_is_not_added_again() {
    let world = World::filled();
    let again = world.try_act(
        "kind_save",
        json!({"id": null, "name": "software engineer", "about": ""}),
    );
    refused(again, "There is a kind of role with that name already.");
    refused(
        world.try_act("skill_save", json!({"name": "go"})),
        "You have that skill listed.",
    );
    let long = "A".repeat(41);
    refused(
        world.try_act("skill_save", json!({"name": long})),
        "A skill can be 40 characters at most.",
    );
    let skills = world.query("skills", Value::Null)["skills"].clone();
    assert_eq!(skills.as_array().unwrap().len(), 3, "{skills}");
}

#[test]
fn activity_names_an_entry_once() {
    let world = World::filled();
    let job = entry_of(&world, "Maplewood");
    let mut answer = nothing();
    answer["highlights"] = json!([highlight(&job, "Alerts", "Added alerts", &[], "")]);
    world.ai.answer("tell", answer);
    world.act(
        "tell",
        json!({"text": "I added alerts.", "entry": job, "highlight": null, "gap": null, "repo": null, "file": null}),
    );
    world.told();
    let told = crate::until(|| {
        let found = world
            .activity()
            .into_iter()
            .find(|e| e["title"].as_str().unwrap().starts_with("Told"));
        found.filter(|e| e["undo"].is_object() && e["detail"] == "Maplewood")
    });
    // Looked at again once the title has had its time to be reworded.
    std::thread::sleep(std::time::Duration::from_millis(100));
    let again = world
        .activity()
        .into_iter()
        .find(|e| e["id"] == told["id"])
        .unwrap();
    assert_eq!(again["title"], "Told about your work");
}

#[test]
fn a_line_the_user_took_out_is_not_offered_as_one_that_did_not_fit() {
    let world = World::filled();
    let (id, page) = world.general();
    let line = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["text"].as_str().unwrap().starts_with("Built search"))
        .unwrap()["id"]
        .clone();
    world.act("line_remove", json!({"id": id, "line": line}));
    assert_eq!(world.page(&id)["spare"], json!([]));
}

#[test]
fn taking_back_a_failed_telling_removes_it_and_its_file() {
    let world = World::new();
    world.ai.answer("tell", json!("no"));
    let data = base64::engine::general_purpose::STANDARD.encode("I ran the club.");
    world.act(
        "tell",
        json!({"text": "Notes.", "entry": null, "highlight": null, "gap": null, "repo": null,
            "file": {"name": "notes.md", "data": data}}),
    );
    let told = world.told();
    assert_eq!(told["state"], "failed");
    let given = world.dir.path().join("modules/resume/given");
    assert_eq!(std::fs::read_dir(&given).unwrap().count(), 1);
    world.id_act("telling_undo", told["id"].as_str().unwrap());
    assert!(world.tellings().is_empty());
    assert_eq!(std::fs::read_dir(&given).unwrap().count(), 0);
}

#[test]
fn a_number_of_their_own_has_no_working_of_ours() {
    let world = World::new();
    let mut story = highlight("new1", "Typing", "Automated invoice entry", &[], "");
    story["estimate"] =
        json!({"text": "about 10 hours saved a day", "working": "200 a day, 3 minutes each"});
    let mut answer = nothing();
    answer["entries"] = json!([crate::entry("new1", "job", "Maplewood")]);
    answer["highlights"] = json!([story]);
    world.ai.answer("tell", answer);
    world.tell("I automated invoice entry: 200 a day, 3 minutes each.");
    let job = entry_of(&world, "Maplewood");
    let h = world.highlights(&job)[0]["id"].clone();
    let accepted = world.act(
        "estimate_accept",
        json!({"id": h, "text": "about 10 hours saved a day"}),
    );
    assert_eq!(
        world.highlights(&job)[0]["estimate"]["working"],
        "200 a day, 3 minutes each"
    );
    world.undo(&accepted);
    world.act(
        "estimate_accept",
        json!({"id": h, "text": "about 7 hours saved a day"}),
    );
    assert_eq!(
        world.highlights(&job)[0]["estimate"]["working"],
        "Your own number"
    );
}

#[test]
fn what_telling_cannot_change_is_no_gap() {
    let world = World::filled();
    written(&world, |value| {
        value["gaps"] = json!([
            {"name": "5+ years of experience", "question": "?"},
            {"name": "3 yrs professional software development experience", "question": "?"},
            {"name": "3 years of Kafka", "question": "?"},
        ]);
    });
    world.tailor("A posting.");
    let adding = world.overview()["adding"].clone();
    assert_eq!(adding.as_array().unwrap().len(), 1, "{adding}");
    assert_eq!(adding[0]["name"], "3 years of Kafka");
}

#[test]
fn a_want_that_is_no_named_thing_is_shown_only_by_a_line_that_is_named_for_it() {
    let world = World::filled();
    world.ai.answer(
        "wants",
        wants(&[
            ("ownership", false),
            ("teamwork", false),
            ("search", false),
            ("rows", false),
            ("mentoring", false),
        ]),
    );
    written(&world, |value| {
        value["skills"] = json!([row("Languages", &["Go"])]);
        value["summary"] = said("Builds services that hold up.", &[]);
        value["wants"] = json!([
            {"want": 0, "met": "shown", "by": "l1"},
            {"want": 1, "met": "shown", "by": "l99"},
            {"want": 2, "met": "shown", "by": null},
            {"want": 3, "met": "shown", "by": "s1"},
            {"want": 4, "met": "shown", "by": "summary"},
        ]);
    });
    let (_, page) = world.general();
    let met: Vec<&str> = page["wants"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["met"].as_str().unwrap())
        .collect();
    assert_eq!(met, ["shown", "gap", "gap", "shown", "shown"]);
}
