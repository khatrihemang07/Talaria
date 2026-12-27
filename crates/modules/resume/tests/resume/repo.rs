use std::fs;

use serde_json::{Value, json};
use talaria_core::{AiAccess, ErrorCode};

use crate::{World, entry, highlight, lines, until};

fn tell(world: &World, repo: &str) -> Result<Value, talaria_core::AppError> {
    world.try_act(
        "tell",
        json!({"text": "", "entry": null, "highlight": null, "gap": null, "repo": repo, "file": null}),
    )
}

/// A home with a repository in it, and things beside it that must stay unread.
fn home(world: &World) -> std::path::PathBuf {
    let home = world.dir.path().join("home");
    let repo = home.join("Code/orchard");
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("README.md"), "Orchard serves 300 recipes.").unwrap();
    fs::write(repo.join(".env"), "KEY=777").unwrap();
    fs::create_dir_all(home.join("Code/other")).unwrap();
    fs::create_dir_all(home.join(".ssh")).unwrap();
    fs::create_dir_all(home.join("Library/x")).unwrap();
    fs::create_dir_all(home.join("Documents")).unwrap();
    home
}

#[test]
fn only_a_folder_of_work_inside_home_is_read() {
    let world = World::new();
    home(&world);
    let outside = world.dir.path().to_str().unwrap().to_string();
    for refused in [
        "~",
        "~/.ssh",
        "~/Library/x",
        "~/nothing",
        "~/Code/orchard/README.md",
        "Code/orchard",
        "/",
        "~/Code/../..",
        outside.as_str(),
    ] {
        let error = tell(&world, refused).expect_err(refused);
        assert_eq!(error.code, ErrorCode::Validation, "{refused}");
    }
    assert!(world.tellings().is_empty());
}

#[test]
fn a_repository_is_read_held_to_reading_and_what_it_finds_are_suggestions() {
    let world = World::new();
    let home = home(&world);
    let mut found = highlight("new1", "Recipe server", "Serves 300 recipes", &["Rust"], "");
    found["details"] = json!(["Handles 888888 a day", "777 keys"]);
    let answer = json!({"entries": [entry("new1", "project", "Orchard")], "highlights": [found],
        "skills": ["Rust"], "outdated": []});
    world.ai.answer("repo", answer);
    tell(&world, "~/Code/orchard").unwrap();
    let told = world.told();
    assert_eq!(
        told["answer"],
        "Found 1 thing in Orchard to look over. A number you did not give was left out."
    );
    assert_eq!(told["with"], "orchard");
    let asked = world.ai.requests("repo").pop().unwrap();
    assert_eq!(asked.access, AiAccess::Full);
    assert_eq!(
        asked.folder,
        Some(home.join("Code/orchard").canonicalize().unwrap())
    );
    let bounds = asked.bounds.unwrap();
    assert_eq!(bounds.tools, ["Read", "Glob", "Grep"]);
    let blocked = bounds.blocked.join("\n");
    for part in [
        "**/.env*",
        "**/*.pem",
        "/home/.ssh/**",
        "/home/Code/other/**",
        "/home/Documents/**",
    ] {
        assert!(blocked.contains(part), "{part} in {blocked}");
    }
    assert!(!blocked.contains("/home/Code/**)"));
    assert!(!blocked.contains("/orchard/**)"));

    assert_eq!(world.overview()["suggested"], 1);
    let id = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Told on no entry, the new one remembers its folder and can be read again.
    let read = world.query("entry", json!({"id": id}));
    assert_eq!(read["repo"], "~/Code/orchard");
    assert!(read["repoRead"].is_string());
    let held = world.highlights(&id)[0].clone();
    assert_eq!(
        (&held["mark"], &held["details"]),
        (&json!("suggested"), &json!([]))
    );
    assert_eq!(world.overview()["missing"], "Add your name first.");
    let kept = world.act("suggestion_keep", json!({"ids": [held["id"]]}));
    assert_eq!(world.highlights(&id)[0]["mark"], "none");
    world.undo(&kept);
    assert_eq!(world.highlights(&id)[0]["mark"], "suggested");
    world.act("suggestion_drop", json!({"ids": [held["id"]]}));
    // The reading made the entry, so it goes with the last of what it suggested.
    assert_eq!(world.overview()["entries"], json!([]));
}

#[test]
fn update_reads_it_again_and_suggests_what_is_no_longer_true() {
    let world = World::new();
    home(&world);
    world.act(
        "entry_save",
        json!({"id": null, "kind": "project", "name": "Orchard", "role": "", "place": "",
            "start": null, "end": null, "current": false, "link": "", "repo": "~/Code/orchard"}),
    );
    let id = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let h = world.add(&id, "Server", "Serves recipes over REST", &[]);
    world.ai.answer(
        "repo",
        json!({"entries": [], "highlights": [], "skills": [],
        "outdated": [{"id": h, "suggestion": "Serves recipes over gRPC"}]}),
    );
    world.id_act("entry_update", &id);
    let entry =
        until(|| Some(world.query("entry", json!({"id": id}))).filter(|e| e["reading"] == false));
    assert_eq!(entry["highlights"][0]["mark"], "outdated");
    assert_eq!(
        entry["highlights"][0]["suggestion"],
        "Serves recipes over gRPC"
    );
    assert!(entry["repoRead"].is_string());
    world.act("suggestion_keep", json!({"ids": [h]}));
    assert_eq!(world.highlights(&id)[0]["did"], "Serves recipes over gRPC");

    world.ai.on("repo", |_| {
        Err(talaria_core::AppError::new(ErrorCode::Ai, "Choose Claude."))
    });
    world.id_act("entry_update", &id);
    let entry =
        until(|| Some(world.query("entry", json!({"id": id}))).filter(|e| e["reading"] == false));
    assert_eq!(entry["trouble"], "Choose Claude.");
}

#[test]
fn a_reading_leaves_an_entry_as_it_was_and_one_it_made_goes_with_its_suggestions() {
    let world = World::new();
    home(&world);
    let mine = world.entry("project", "Orchard", None);
    let mut orchard = entry("new1", "project", "Orchard");
    orchard["link"] = json!("example.com/invented");
    orchard["place"] = json!("Elsewhere");
    let found = highlight("new1", "Server", "Serves recipes", &[], "");
    world.ai.answer(
        "repo",
        json!({"entries": [orchard, entry("new2", "project", "Grove")],
        "highlights": [found, highlight("new2", "Planner", "Plans meals", &[], "")],
        "skills": [], "outdated": []}),
    );
    tell(&world, "~/Code/orchard").unwrap();
    world.told();
    let read = world.query("entry", json!({"id": mine}));
    assert_eq!((&read["link"], &read["place"]), (&json!(""), &json!("")));
    let entries = world.overview()["entries"].as_array().unwrap().clone();
    let grove = entries.iter().find(|e| e["name"] == "Grove").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let suggested: Vec<Value> = [&mine, &grove]
        .iter()
        .flat_map(|e| world.highlights(e))
        .map(|h| h["id"].clone())
        .collect();
    let dropped = world.act("suggestion_drop", json!({"ids": suggested}));
    let names: Vec<Value> = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].clone())
        .collect();
    assert_eq!(names, ["Orchard"]);
    world.undo(&dropped);
    assert_eq!(world.overview()["suggested"], 2);
}

#[test]
fn taking_a_telling_back_forgets_the_folder_it_gave_an_entry() {
    let world = World::new();
    home(&world);
    let id = world.entry("project", "Orchard", None);
    let outcome = world.act(
        "tell",
        json!({"text": "", "entry": id, "highlight": null, "gap": null, "repo": "~/Code/orchard", "file": null}),
    );
    world.told();
    assert_eq!(
        world.query("entry", json!({"id": id}))["repo"],
        "~/Code/orchard"
    );
    world.undo(&outcome);
    assert_eq!(world.query("entry", json!({"id": id}))["repo"], Value::Null);
}

#[test]
fn a_kept_suggestion_ends_the_wording_the_user_gave_and_undo_brings_it_back() {
    let world = World::new();
    home(&world);
    world.act("about_save", json!({"name": "Sam Carter", "title": "", "place": "", "email": "", "phone": "", "links": []}));
    let id = world.entry("project", "Orchard", None);
    world.act(
        "entry_save",
        json!({"id": id, "kind": "project", "name": "Orchard", "role": "", "place": "",
        "start": null, "end": null, "current": false, "link": "", "repo": "~/Code/orchard"}),
    );
    let h = world.add(&id, "Server", "Serves recipes over REST", &[]);
    let (page, made) = world.general();
    let line = made["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["text"] == "Serves recipes over REST")
        .unwrap()["id"]
        .clone();
    world.act(
        "line_save",
        json!({"id": page, "line": line, "text": "MY OWN WORDS"}),
    );
    world.ai.answer(
        "repo",
        json!({"entries": [], "highlights": [], "skills": [],
        "outdated": [{"id": h, "suggestion": "Serves recipes over gRPC"}]}),
    );
    world.id_act("entry_update", &id);
    until(|| Some(world.query("entry", json!({"id": id}))).filter(|e| e["reading"] == false));
    let kept = world.act("suggestion_keep", json!({"ids": [h]}));
    world.id_act("make_again", &page);
    assert!(!lines(&world.made(&page)).contains(&"MY OWN WORDS".to_string()));
    world.undo(&kept);
    world.id_act("make_again", &page);
    assert!(lines(&world.made(&page)).contains(&"MY OWN WORDS".to_string()));
}
