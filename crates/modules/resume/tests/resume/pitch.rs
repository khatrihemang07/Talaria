//! What a page argues: an outline of points over the highlights, held to the rules by code.

use serde_json::{Value, json};
use talaria_core::AiRequest;

use crate::{World, draft, lines, outlined, point, read};

/// The ids of the record's highlights, by their titles.
fn ids(request: &AiRequest, title: &str) -> Value {
    let record = read(request, "record");
    let all = record.as_array().unwrap().iter();
    let found = all
        .flat_map(|e| e["highlights"].as_array().unwrap().clone())
        .find(|h| h["title"] == title);
    found.unwrap_or_else(|| panic!("no highlight {title}"))["id"].clone()
}

fn entry(request: &AiRequest, name: &str) -> Value {
    let record = read(request, "record");
    let all = record.as_array().unwrap().iter();
    let mut found = all.filter(|e| e["name"] == name);
    found.next().unwrap()["id"].clone()
}

/// The job of [`World::filled`] with one more highlight.
fn world() -> World {
    let world = World::filled();
    let job = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Maplewood")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    world.add(
        &job,
        "Retries",
        "Retried every failed step on its own with RabbitMQ",
        &["RabbitMQ"],
    );
    world
}

/// One point resting on both highlights of the job.
fn joined(world: &World) {
    world.ai.on("pitch", |request| {
        let both = [&ids(request, "Invoice import"), &ids(request, "Retries")];
        Ok(outlined(vec![(
            &entry(request, "Maplewood"),
            vec![point(&both, 1)],
        )]))
    });
}

/// The writer says this for the first point, and that it names these.
fn first_line(world: &World, text: &'static str, names: &'static [&'static str]) {
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        value["lines"][0]["text"] = json!(text);
        value["lines"][0]["short"] = json!(text);
        value["lines"][0]["names"] = json!(names);
        Ok(value)
    });
}

/// The id of the line of the page, or of those left over, that reads so.
fn line_reading(page: &Value, start: &str) -> Value {
    let shown = page["sections"].as_array().unwrap().iter();
    let mut all = shown
        .flat_map(|s| s["lines"].as_array().unwrap())
        .chain(page["spare"].as_array().unwrap());
    let found = all.find(|l| l["text"].as_str().unwrap().starts_with(start));
    found.unwrap_or_else(|| panic!("no line starts {start}: {page}"))["id"].clone()
}

#[test]
fn words_of_the_users_that_the_pitch_leaves_out_are_still_on_the_page_or_spare() {
    const OWN: &str = "Made every failed step retry by itself";
    let world = world();
    let (id, page) = world.general();
    let line = line_reading(&page, "Retried");
    world.act("line_save", json!({"id": id, "line": line, "text": OWN}));
    world.ai.on("pitch", |request| {
        let import = ids(request, "Invoice import");
        Ok(outlined(vec![(
            &entry(request, "Maplewood"),
            vec![point(&[&import], 1)],
        )]))
    });
    world.id_act("make_again", &id);
    let page = world.made(&id);
    line_reading(&page, OWN);
}

#[test]
fn words_of_the_users_are_not_cut_for_being_past_the_most_points() {
    const OWN: &str = "Ran the last of the tasks by hand";
    let world = world();
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    for n in 1..=22 {
        world.add(&job, &format!("Task {n}"), &format!("Ran task {n}"), &[]);
    }
    let (id, _) = world.general();
    // One the page was not written from, being past the most points: worded by hand.
    let last = world.highlights(&job);
    let last = last.iter().find(|h| h["title"] == "Task 22").unwrap()["id"].clone();
    world.ai.answer(
        "change",
        crate::edits(vec![
            json!({"line": null, "highlight": last, "text": OWN, "names": []}),
        ]),
    );
    world.act("change_say", json!({"id": id, "text": "Add the last one"}));
    world.changed(&id);
    world.id_act("change_keep", &id);
    let line = line_reading(&world.page(&id), OWN);
    world.act("line_save", json!({"id": id, "line": line, "text": OWN}));
    world.id_act("make_again", &id);
    line_reading(&world.made(&id), OWN);
}

#[test]
fn a_line_that_does_not_hold_stands_in_the_words_of_a_highlight_with_something_done() {
    let world = World::filled();
    let project = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Orchard")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut answer = crate::nothing();
    answer["highlights"] = json!([crate::highlight(
        &project,
        "Cooks",
        "",
        &[],
        "Cooks find dishes"
    )]);
    world.ai.answer("tell", answer);
    world.tell("Cooks find dishes.");
    world.ai.on("pitch", |request| {
        let empty = ids(request, "Cooks");
        let search = ids(request, "Search");
        Ok(outlined(vec![(
            &entry(request, "Orchard"),
            vec![point(&[&empty, &search], 1)],
        )]))
    });
    let done = "Built search over 2,000 recipes with C++";
    // The writer's words say more than was done.
    world.ai.on("write", |request| {
        let mut value = draft(request);
        for line in value["lines"].as_array_mut().unwrap() {
            (line["text"], line["short"]) = (json!("Served 900 cooks"), json!("Served 900 cooks"));
        }
        Ok(value)
    });
    let (id, page) = world.general();
    assert!(lines(&page).contains(&done.to_string()), "{page}");
    // And so where it is the check that does not bear them out.
    world.ai.on("write", |request| {
        let mut value = draft(request);
        for line in value["lines"].as_array_mut().unwrap() {
            let text = if line["text"] == "" {
                "Built search that cooks love"
            } else {
                continue;
            };
            (line["text"], line["short"]) = (json!(text), json!(text));
        }
        Ok(value)
    });
    world.ai.on("judge", |request| {
        Ok(if crate::is_cold(request) {
            crate::cold(&[])
        } else {
            let held = read(request, "lines");
            let claims: Vec<Value> = held
                .as_array()
                .unwrap()
                .iter()
                .filter(|l| l["text"] == "Built search that cooks love")
                .map(|l| json!({"id": l["id"], "words": "cooks love"}))
                .collect();
            json!({ "unsupported": claims })
        })
    });
    world.id_act("make_again", &id);
    let page = world.made(&id);
    assert!(lines(&page).contains(&done.to_string()), "{page}");
    assert!(!lines(&page).join("").contains("cooks love"), "{page}");
}

#[test]
fn two_highlights_of_one_entry_are_told_in_one_line() {
    let world = world();
    joined(&world);
    first_line(
        &world,
        "Rewrote the invoice import in Go and retried failed steps with RabbitMQ",
        &["Go", "RabbitMQ"],
    );
    let (_, page) = world.general();
    let text = lines(&page);
    assert!(
        text.contains(
            &"Rewrote the invoice import in Go and retried failed steps with RabbitMQ".to_string()
        ),
        "{text:?}"
    );
    // Neither is told again.
    assert!(!text.iter().any(|l| l.starts_with("Retried")), "{text:?}");
    let both = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["highlight"] == "Invoice import and Retries");
    assert!(both.is_some(), "{page}");
    // The writer is told what the point rests on, and no more of the record.
    let outline = read(&world.ai.requests("write")[0], "outline");
    assert_eq!(outline[0]["highlights"].as_array().unwrap().len(), 2);
}

#[test]
fn a_number_or_a_name_only_in_the_second_highlight_is_allowed_and_one_in_neither_is_not() {
    let world = world();
    joined(&world);
    first_line(
        &world,
        "Retried the import of invoices with RabbitMQ",
        &["RabbitMQ"],
    );
    let (_, page) = world.general();
    assert!(lines(&page).contains(&"Retried the import of invoices with RabbitMQ".to_string()));
    for (wrong, names) in [
        ("Retried the import of invoices with Kafka", &["Kafka"][..]),
        ("Retried 900 imports with RabbitMQ", &["RabbitMQ"][..]),
    ] {
        first_line(&world, wrong, names);
        let id = world.overview()["general"][0]["page"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        world.id_act("make_again", &id);
        let text = lines(&world.made(&id));
        assert!(!text.iter().any(|l| l == wrong), "{text:?}");
        // The line stands in the stored words of its first highlight.
        assert!(
            text.contains(
                &"Rewrote the invoice import in Go, cutting it from 40 minutes to 6".to_string()
            ),
            "{text:?}"
        );
    }
}

#[test]
fn a_point_keeps_only_the_highlights_of_its_own_entry() {
    let world = world();
    world.ai.on("pitch", |request| {
        let mixed = [&ids(request, "Invoice import"), &ids(request, "Search")];
        let none = [&ids(request, "Retries"), &json!("h999")];
        Ok(outlined(vec![
            (&entry(request, "Maplewood"), vec![point(&mixed, 1)]),
            (&entry(request, "Orchard"), vec![point(&none, 2)]),
        ]))
    });
    let (_, page) = world.general();
    let outline = read(&world.ai.requests("write")[0], "outline");
    let held = |at: usize| -> Vec<String> {
        outline[at]["highlights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(held(0), ["Invoice import"]);
    // The point with no highlight of its entry went, and the project got one of its own.
    assert_eq!(outline.as_array().unwrap().len(), 2, "{outline}");
    assert_eq!(held(1), ["Search"], "{page}");
}

#[test]
fn a_highlight_is_told_by_the_point_with_the_better_order_only() {
    let world = world();
    world.ai.on("pitch", |request| {
        let import = ids(request, "Invoice import");
        let retries = ids(request, "Retries");
        Ok(outlined(vec![(
            &entry(request, "Maplewood"),
            vec![point(&[&import, &retries], 5), point(&[&retries], 2)],
        )]))
    });
    world.general();
    let outline = read(&world.ai.requests("write")[0], "outline");
    assert_eq!(outline[0]["highlights"][0]["title"], "Retries", "{outline}");
    assert_eq!(outline[0]["highlights"].as_array().unwrap().len(), 1);
    assert_eq!(outline[1]["highlights"][0]["title"], "Invoice import");
    assert_eq!(outline[1]["highlights"].as_array().unwrap().len(), 1);
}

#[test]
fn every_job_and_two_projects_are_shown_whatever_the_pitch_leaves_out() {
    let world = world();
    let older = world.entry("job", "Fieldnote", None);
    world.add(&older, "Notes", "Wrote the field notes tool", &[]);
    let other = world.entry("project", "Tidepool", None);
    world.add(&other, "Study", "Built a study tool over course notes", &[]);
    world.ai.on("pitch", |request| {
        let import = ids(request, "Invoice import");
        Ok(outlined(vec![(
            &entry(request, "Maplewood"),
            vec![point(&[&import], 1)],
        )]))
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    for told in [
        "Wrote the field notes tool",
        "Built search",
        "Built a study tool",
    ] {
        assert!(text.contains(told), "{told} not in {text}");
    }
}

#[test]
fn a_pitch_of_which_nothing_holds_makes_no_page() {
    let world = world();
    world.ai.on("pitch", |request| {
        Ok(outlined(vec![(
            &entry(request, "Maplewood"),
            vec![point(&[&json!("h999")], 1)],
        )]))
    });
    let (_, page) = world.general();
    assert_eq!(page["state"], "failed", "{page}");
    assert!(page["note"].as_str().unwrap().contains("no line"), "{page}");
    assert!(world.ai.requests("write").is_empty());
}

#[test]
fn each_entry_says_what_was_used_there_in_one_row() {
    let world = world();
    let job = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Maplewood")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let long: Vec<String> = (1..=9)
        .map(|n| format!("Orchestration toolkit number {n}"))
        .collect();
    let with: Vec<&str> = long.iter().map(String::as_str).collect();
    world.add(&job, "Tools", "Set up the tools of the team", &with);
    world.act("skill_save", json!({"name": "Linux"}));
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        let outline = read(request, "outline");
        let of = |title: &str| {
            let mut points = outline.as_array().unwrap().iter();
            let found = points.find(|p| p["highlights"][0]["title"] == title);
            found.unwrap()["entry"].clone()
        };
        value["stretched"] = json!([{"name": "Java", "from": "C++", "why": "Close"}]);
        value["tech"] = json!([
            // A skill of another entry's work, a stretched one and one that is nobody's.
            {"entry": of("Search"), "names": ["C++", "Java", "Go", "Terraform", "Linux"]},
            {"entry": of("Tools"), "names": (1..=9)
                .map(|n| format!("Orchestration toolkit number {n}"))
                .collect::<Vec<_>>()},
        ]);
        Ok(value)
    });
    let (id, page) = world.general();
    let tools: Vec<String> = lines(&page)
        .into_iter()
        .filter(|l| l.starts_with("**Technologies:**"))
        .collect();
    assert!(
        tools.contains(&"**Technologies:** C++, Linux".to_string()),
        "{tools:?}"
    );
    // Names go from the end until it is one row.
    let job_tools = tools.iter().find(|l| l.contains("toolkit")).unwrap();
    assert!(job_tools.contains("number 1,"), "{job_tools}");
    assert!(!job_tools.contains("number 9"), "{job_tools}");
    let drawing = world.query("drawing", json!({"id": id}));
    let boxes = drawing["boxes"].as_array().unwrap();
    let height = |line: &str| {
        let found = boxes.iter().find(|b| b["line"] == line);
        found.and_then(|b| b["h"].as_f64())
    };
    let ids: Vec<String> = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .filter(|l| l["text"].as_str().unwrap().starts_with("**Technologies"))
        .map(|l| l["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 2);
    // One row each.
    for line in &ids {
        assert!(height(line).unwrap() < 14.0, "{:?}", height(line));
    }
}

#[test]
fn what_was_used_goes_with_the_last_line_of_its_entry_and_can_be_changed() {
    let world = world();
    let (id, page) = world.general();
    let of = |page: &Value, start: &str| {
        let mut all = page["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["lines"].as_array().unwrap());
        all.find(|l| l["text"].as_str().unwrap().starts_with(start))
            .map(|l| l["id"].clone())
    };
    let tools = of(&page, "**Technologies:** C++").unwrap();
    world.act(
        "line_save",
        json!({"id": id, "line": tools, "text": "**Technologies:** C++ and no more"}),
    );
    assert!(lines(&world.page(&id)).contains(&"**Technologies:** C++ and no more".to_string()));
    let search = of(&world.page(&id), "Built search").unwrap();
    world.act("line_remove", json!({"id": id, "line": search}));
    let now = world.page(&id);
    assert_eq!(of(&now, "**Technologies:** C++"), None, "{now}");
    assert_eq!(now["spare"], json!([]));
    // Taken out by itself, it stays out.
    let tools = of(&now, "**Technologies:**").unwrap();
    world.act("line_remove", json!({"id": id, "line": tools}));
    let now = world.page(&id);
    assert_eq!(of(&now, "**Technologies:**"), None, "{now}");
}

#[test]
fn a_line_of_two_highlights_the_user_worded_is_kept_until_either_changes() {
    const OWN: &str = "Rewrote the invoice import and made it retry";
    let world = world();
    joined(&world);
    let (id, page) = world.general();
    let line = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["highlight"] == "Invoice import and Retries")
        .unwrap()["id"]
        .clone();
    world.act("line_save", json!({"id": id, "line": line, "text": OWN}));
    // However the next pitch cuts it, all of it is one point in those words.
    world.ai.on("pitch", |request| Ok(crate::pitch(request)));
    world.id_act("make_again", &id);
    let page = world.made(&id);
    let text = lines(&page);
    assert!(text.contains(&OWN.to_string()), "{text:?}");
    assert!(!text.iter().any(|l| l.starts_with("Retried")), "{text:?}");
    let outline = read(world.ai.requests("write").last().unwrap(), "outline");
    let own = outline
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["their_words"] == OWN)
        .unwrap();
    assert_eq!(own["highlights"].as_array().unwrap().len(), 2);
    // A change to the second ends it.
    let entry = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Maplewood")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let retries = world.highlights(&entry);
    let retries = retries.iter().find(|h| h["title"] == "Retries").unwrap();
    world.act(
        "highlight_save",
        json!({"id": retries["id"], "entry": entry, "title": "Retries", "before": "",
            "did": "Retried every failed step", "with": ["RabbitMQ"], "result": "",
            "details": []}),
    );
    world.id_act("make_again", &id);
    let text = lines(&world.made(&id));
    assert!(!text.contains(&OWN.to_string()), "{text:?}");
}

#[test]
fn words_of_the_users_bring_in_no_project_the_pitch_left_out() {
    const OWN: &str = "Lit the harbour with 40 lamps";
    let world = World::filled();
    for (name, did) in [
        ("Lantern", "Lit the harbour"),
        ("Kettle", "Boiled the water"),
    ] {
        let project = world.entry("project", name, None);
        world.add(&project, name, did, &["Rust"]);
    }
    let (id, page) = world.general();
    let line = line_reading(&page, "Lit the harbour");
    world.act("line_save", json!({"id": id, "line": line, "text": OWN}));
    world.ai.on("pitch", |request| {
        let one = |name: &str, title: &str, order| {
            let highlight = ids(request, title);
            (entry(request, name), vec![point(&[&highlight], order)])
        };
        let all = [
            one("Maplewood", "Invoice import", 1),
            one("Orchard", "Search", 2),
            one("Kettle", "Kettle", 3),
        ];
        Ok(outlined(all.iter().map(|(e, p)| (e, p.clone())).collect()))
    });
    world.id_act("make_again", &id);
    let page = world.made(&id);
    // What someone new is shown is the page as drawn, its bare headings too.
    let asked = world.ai.requests("judge");
    let read_cold = asked.iter().rfind(|r| crate::is_cold(r)).unwrap();
    let drawn = read(read_cold, "page").to_string();
    assert!(
        drawn.contains("Kettle") && !drawn.contains("Lantern"),
        "{drawn}"
    );
    let spare = page["spare"].as_array().unwrap().iter();
    let spare: Vec<&Value> = spare.map(|l| &l["text"]).collect();
    assert_eq!(spare, [OWN]);
    // It can still be put on the page, under its project.
    let line = line_reading(&page, OWN);
    world.act("line_use", json!({"id": id, "line": line, "instead": null}));
    assert!(lines(&world.page(&id)).contains(&OWN.to_string()));
}
