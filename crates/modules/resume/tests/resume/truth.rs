//! Nothing reaches a page that the user's work does not bear out.

use serde_json::{Value, json};

use crate::{
    World, again, cold, draft, edit, edits, highlight, is_cold, lines, marked, nothing, read,
    rewritten, row, said, truth, wants,
};

fn written(world: &World, change: impl Fn(&mut Value) + Send + Sync + 'static) {
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        change(&mut value);
        Ok(value)
    });
}

/// Words the draft's line at this place so, long and short, naming these.
fn line(value: &mut Value, at: usize, text: &str, names: &[&str]) {
    let line = &mut value["lines"][at];
    line["text"] = json!(text);
    line["short"] = json!(text);
    line["names"] = json!(names);
}

fn id_of(page: &Value, start: &str) -> Value {
    page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["text"].as_str().unwrap().starts_with(start))
        .unwrap_or_else(|| panic!("no line starts {start}: {page}"))["id"]
        .clone()
}

fn headline(page: &Value) -> String {
    page["sections"][0]["lines"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_name_that_is_declared_must_be_in_the_work() {
    let world = World::filled();
    written(&world, |value| {
        line(value, 0, "Moved the import to Snowflake", &["Snowflake"]);
        line(value, 1, "Ran the search for Initech", &["Initech"]);
        value["summary"] = said(
            "Builds services that hold up. Shipped for Initech.",
            &["Initech"],
        );
        value["headline"] = said("Engineer on Snowflake", &["Snowflake"]);
        let mut labelled = row("Snowflake", &["Go"]);
        labelled["label_names"] = json!(["Snowflake"]);
        value["skills"] = json!([labelled]);
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(
        !text.contains("Snowflake") && !text.contains("Initech"),
        "{text}"
    );
    assert!(text.contains("Builds services that hold up."));
    assert!(text.contains("**Tools:** Go"), "{text}");
}

#[test]
fn a_change_lets_no_new_skill_in_and_says_so() {
    let world = World::filled();
    world.ai.answer("wants", wants(&[("Terraform", true)]));
    let (id, page) = world.general();
    let search = id_of(&page, "Built search");
    // Neither a name that is declared nor one that was wanted gets in.
    let say = json!({"id": id, "text": "Add Kubernetes"});
    let line = search.clone();
    world.ai.on("change", move |_| {
        let mut answer = edits(vec![
            edit(&line, Some("Built search on Kubernetes"), &["Kubernetes"]),
            edit(&line, Some("Built search with Terraform"), &[]),
        ]);
        answer["missing"] = json!(["Kubernetes"]);
        Ok(answer)
    });
    world.act("change_say", say);
    let change = world.changed(&id);
    assert_eq!(change["lines"], json!([]));
    assert_eq!(
        change["failed"],
        "Nothing in your work shows Kubernetes. Tell Talaria about it first."
    );
}

#[test]
fn a_change_may_bring_in_a_skill_close_to_theirs_as_a_stretched_one() {
    let world = World::filled();
    written(&world, |value| {
        value["skills"] = json!([row("Languages", &["C++"])]);
    });
    let (id, page) = world.general();
    let skills = id_of(&page, "**Languages");
    world.ai.on("change", move |_| {
        let mut answer = edits(vec![edit(
            &skills,
            Some("**Languages:** C++, Java"),
            &["C++", "Java"],
        )]);
        answer["stretched"] = json!([{"name": "Java", "from": "C++", "why": "Close"}]);
        answer["missing"] = json!(["Rust"]);
        Ok(answer)
    });
    world.act("change_say", json!({"id": id, "text": "Add Java and Rust"}));
    let change = world.changed(&id);
    assert_eq!(change["failed"], Value::Null, "{change}");
    assert_eq!(change["lines"][0]["now"], "**Languages:** C++, Java");
    assert_eq!(
        change["note"],
        "Nothing in your work shows Rust. Tell Talaria about it first."
    );
    world.id_act("change_keep", &id);
    assert_eq!(world.page(&id)["stretched"][0]["name"], "Java");
}

#[test]
fn a_change_to_what_was_used_lists_only_what_was_used_there() {
    let world = World::filled();
    let (id, page) = world.general();
    let tools = id_of(&page, "**Technologies:** C++");
    let line = tools.clone();
    world.ai.on("change", move |_| {
        Ok(edits(vec![edit(
            &line,
            Some("**Technologies:** C++, Go"),
            &["C++", "Go"],
        )]))
    });
    world.act("change_say", json!({"id": id, "text": "Add Go"}));
    let change = world.changed(&id);
    assert_eq!(change["lines"], json!([]), "{change}");
}

#[test]
fn a_stretched_skill_is_never_in_a_line() {
    let world = World::filled();
    written(&world, |value| {
        value["stretched"] = json!([{"name": "Java", "from": "C++", "why": "Close"}]);
        line(value, 1, "Built search in Java", &[]);
        value["skills"] = json!([row("Languages", &["C++", "Java"])]);
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(!text.contains("in Java"), "{text}");
    assert!(text.contains("C++, Java"));
}

#[test]
fn a_number_or_a_share_that_was_never_said_is_left_out() {
    let world = World::filled();
    let wrong = [
        "Made the import x10 faster",
        "Made the import 10x faster",
        "Served a million users",
        "Served 10B rows",
        "Saved hundreds of hours",
        "Saved thousands",
        "Handled five hundred files",
        "Halved the import",
        "Doubled the throughput",
        "Cut the import by 40%",
        "Cut the import by forty percent",
        "Ran on 40 percent less",
    ];
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    for n in 1..=wrong.len() {
        world.add(
            &job,
            &format!("Task {n}"),
            &format!("Ran S3 task {n} with p95 in view"),
            &["S3"],
        );
    }
    written(&world, move |value| {
        let all = value["lines"].as_array().unwrap().len();
        for at in 0..all {
            if let Some(text) = wrong.get(at) {
                line(value, at, text, &[]);
            }
        }
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    for wrong in wrong {
        assert!(!text.contains(wrong), "{wrong} in {text}");
    }
    assert!(text.contains("p95 in view"), "{text}");
}

#[test]
fn the_headline_falls_back_on_their_own_title_never_the_postings() {
    let world = World::filled();
    written(&world, |value| {
        value["headline"] = said("Chief Wizard of Snowflake", &["Snowflake"]);
    });
    let mut asked = wants(&[("Go", true), ("Care", false), ("Ownership", false)]);
    asked["title"] = json!("Chief Wizard");
    world.ai.answer("wants", asked);
    let (id, page) = world.tailor("Wanted: a Chief Wizard.");
    assert_eq!(headline(&page), "Software Engineer");
    // Without a title of their own, their latest role.
    world.act(
        "about_save",
        json!({"name": "Sam Carter", "title": "", "place": "", "email": "", "phone": "", "links": []}),
    );
    world.id_act("make_again", &id);
    assert_eq!(headline(&world.made(&id)), "Engineer");
}

#[test]
fn a_headline_the_check_does_not_bear_out_gives_way() {
    let world = World::filled();
    written(&world, |value| {
        value["headline"] = said("Engineer of search", &[]);
    });
    world.ai.on("judge", |request| {
        Ok(if is_cold(request) {
            cold(&[])
        } else {
            truth(&[("headline", "search")])
        })
    });
    let (_, page) = world.general();
    assert_eq!(headline(&page), "Software Engineer");
}

#[test]
fn a_page_that_cannot_be_read_over_is_not_made() {
    let world = World::filled();
    world.ai.answer("judge", json!("no"));
    let (id, page) = world.general();
    // Each of the two readings is asked for twice.
    assert_eq!(world.ai.requests("judge").len(), 4);
    assert_eq!(page["state"], "failed");
    assert!(
        page["note"]
            .as_str()
            .unwrap()
            .contains("could not be read over"),
        "{page}"
    );
    world.ai.on("judge", |request| {
        Ok(if is_cold(request) {
            cold(&[])
        } else {
            truth(&[])
        })
    });
    world.id_act("make_again", &id);
    assert_eq!(world.made(&id)["state"], "ready");
}

#[test]
fn a_tool_that_was_not_said_is_not_kept_and_a_month_only_when_said() {
    let world = World::new();
    let mut job = crate::entry("new1", "job", "Maplewood");
    job["start"] = json!("2025-06");
    job["end"] = json!("2025-09");
    let story = highlight(
        "new1",
        "Import",
        "Rewrote the import",
        &[
            "Go",
            "PostgreSQL",
            "Kubernetes",
            "REST APIs",
            "GitHub Actions",
        ],
        "",
    );
    let mut answer = nothing();
    answer["entries"] = json!([job]);
    answer["highlights"] = json!([story]);
    world.ai.answer("tell", answer);
    world.tell("In 2025, until September 2025, I rewrote the import in golang on postgres, with a REST api and actions.");
    let id = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let entry = world.query("entry", json!({"id": id}));
    assert_eq!(
        entry["highlights"][0]["with"],
        json!(["Go", "PostgreSQL", "REST APIs", "GitHub Actions"])
    );
    assert_eq!(
        (&entry["start"], &entry["end"]),
        (&json!("2025"), &json!("2025-09"))
    );
}

/// Sam's work with one more highlight, on the entry of this sort, whose estimate they accepted.
fn estimated(kind: &str, estimate: &str) -> World {
    let world = World::filled();
    let entry = world.overview()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == kind)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut story = highlight(&entry, "Labels", "Automated the seed labels", &[], "");
    story["estimate"] = json!({"text": estimate, "working": "200 packets a day, 3 minutes each"});
    let mut answer = nothing();
    answer["highlights"] = json!([story]);
    world.ai.answer("tell", answer);
    world.tell("I automated the seed labels: 200 packets a day, 3 minutes each.");
    let h = world
        .highlights(&entry)
        .into_iter()
        .find(|h| h["title"] == "Labels")
        .unwrap();
    world.act("estimate_accept", json!({"id": h["id"], "text": estimate}));
    world
}

const HOURS: &str = "about 10 hours saved a day";

/// Rewrites the line that starts like `start` as `text`.
fn fixed(world: &World, start: &'static str, text: &'static str) {
    world.ai.on("fill", move |request| {
        let page = read(request, "page");
        let lines: Vec<Value> = page["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["text"].as_str().unwrap().starts_with(start))
            .map(|l| again(l["id"].as_str().unwrap(), text, &[]))
            .collect();
        Ok(rewritten(lines))
    });
}

fn numbers(world: &World) -> String {
    read(&world.ai.requests("fill")[0], "notes")["numbers"].to_string()
}

#[test]
fn an_accepted_number_missing_from_the_page_is_passed_to_the_rewrite() {
    let world = estimated("job", HOURS);
    let (_, page) = world.general();
    assert_eq!(world.ai.requests("write").len(), 1);
    assert!(numbers(&world).contains("Say the number you accepted"));
    // Still not there, the page says so.
    assert!(
        page["remarks"][0].as_str().unwrap().contains(HOURS),
        "{page}"
    );
}

#[test]
fn a_rewrite_that_says_the_accepted_number_takes_the_lines_place() {
    let world = estimated("job", HOURS);
    fixed(
        &world,
        "Automated",
        "Automated the seed labels, saving about 10 hours a day",
    );
    let (_, page) = world.general();
    assert!(
        lines(&page).join("\n").contains("about 10 hours a day"),
        "{page}"
    );
    assert_eq!(page["remarks"], json!([]));
}

#[test]
fn only_a_jobs_number_must_stand_on_the_page() {
    for (kind, estimate) in [("project", HOURS), ("job", "hours of typing saved")] {
        let world = estimated(kind, estimate);
        let (_, page) = world.general();
        assert_eq!(page["state"], "ready", "{page}");
        assert_eq!(numbers(&world), "[]", "{kind} {estimate}");
    }
}

/// A must that is no named thing, with the posting's terms for it, beside two other wants.
fn worded(world: &World, terms: &[&str]) {
    let mut asked = wants(&[("Ownership", false), ("Care", false)]);
    let want = json!({"text": "Care of fruit trees", "must": true, "word": terms[0],
        "named": false, "terms": terms});
    asked["wants"].as_array_mut().unwrap().insert(0, want);
    world.ai.answer("wants", asked);
}

/// The writer says the first line shows the first want.
fn claims(value: &mut Value) {
    value["wants"] = json!([{"want": 0, "met": "shown", "by": "l1"}]);
}

#[test]
fn a_want_is_shown_by_the_line_the_writer_names_and_only_the_writer_names_gaps() {
    let world = World::filled();
    worded(
        &world,
        &[
            "B.Tech",
            "3 years",
            "pruning",
            "grafting",
            "a term far too long to be kept as it was written",
            "fourth",
        ],
    );
    written(&world, claims);
    let (_, page) = world.tailor("We want pruning.");
    let writes = world.ai.requests("write");
    assert_eq!(writes.len(), 1);
    let long: String = "a term far too long to be kept as it was written"
        .chars()
        .take(40)
        .collect();
    assert_eq!(
        read(&writes[0], "job")["wants"][0]["terms"],
        json!(["pruning", "grafting", long])
    );
    assert_eq!(page["wants"][0]["met"], "shown");
    // No line is named for the others.
    assert_eq!(page["wants"][1]["met"], "gap");
    assert_eq!(world.overview()["adding"], json!([]));
}

#[test]
fn a_want_that_names_several_things_is_met_by_any_of_them() {
    let world = World::filled();
    for (terms, met) in [(["Java", "Maplewood"], "shown"), (["Java", "Cobol"], "gap")] {
        let mut asked = wants(&[("Ownership", false), ("Care", false)]);
        asked["wants"].as_array_mut().unwrap().insert(
            0,
            json!({"text": "One of several", "must": true, "word": "Java or the like",
                "named": true, "terms": terms}),
        );
        world.ai.answer("wants", asked);
        let (_, page) = world.tailor(terms[1]);
        assert_eq!(page["wants"][0]["met"], met, "{page}");
    }
}

#[test]
fn a_term_in_the_head_of_an_entry_is_on_the_page() {
    let world = World::filled();
    // The name of the job, and the dates beside it.
    for term in ["Maplewood", "Jun 2025"] {
        worded(&world, &[term]);
        written(&world, claims);
        let (_, page) = world.tailor(term);
        assert_eq!(page["wants"][0]["met"], "shown", "{term}: {page}");
    }
    assert_eq!(world.overview()["adding"], json!([]));
}

#[test]
fn a_line_the_writer_ends_with_a_full_stop_stands_without_it() {
    let world = World::filled();
    written(&world, |value| {
        line(value, 0, "Ran the import by night.", &[]);
        line(value, 1, "Kept the search going, run after run...", &[]);
    });
    let (_, page) = world.general();
    let text = lines(&page);
    assert!(
        text.contains(&"Ran the import by night".to_string()),
        "{text:?}"
    );
    assert!(
        text.contains(&"Kept the search going, run after run...".to_string()),
        "{text:?}"
    );
}

#[test]
fn only_the_first_number_of_an_accepted_estimate_must_be_said() {
    let world = estimated("job", "about 10 hours a day saved for 4 people");
    written(&world, |value| {
        for line in value["lines"].as_array_mut().unwrap() {
            if line["text"] == "Automated the seed labels" {
                let text = "Automated the seed labels, saving about 10 hours a day";
                (line["text"], line["short"]) = (json!(text), json!(text));
            }
        }
    });
    world.general();
    // The rest of an estimate is the same thing said other ways.
    assert_eq!(numbers(&world), "[]");
}

#[test]
fn a_want_is_shown_once_one_of_its_words_is_on_the_page() {
    let world = World::filled();
    worded(&world, &["grafting", "pruning"]);
    written(&world, claims);
    // The line of the job is the first point.
    fixed(
        &world,
        "Rewrote",
        "Rewrote the invoice import in Go, from 40 minutes to 6, that plans the pruning",
    );
    let (_, page) = world.tailor("We want pruning.");
    assert_eq!(page["wants"][0]["met"], "shown", "{page}");
    assert_eq!(page["remarks"], json!([]));
    assert_eq!(world.overview()["adding"], json!([]));
}

#[test]
fn a_gap_is_the_writers_and_never_a_skill_years_a_degree_or_a_general_resumes() {
    let world = World::filled();
    worded(&world, &["pruning"]);
    written(&world, |value| {
        value["gaps"] = json!([
            {"name": "Winter pruning", "question": "Done any?"},
            {"name": "Postgres", "question": "Used it?"},
            {"name": "3 years of experience", "question": "How long?"},
            {"name": "Master's degree", "question": "Which?"},
        ]);
    });
    world.tailor("One posting.");
    let adding = world.overview()["adding"].clone();
    assert_eq!(adding.as_array().unwrap().len(), 1, "{adding}");
    assert_eq!(adding[0]["name"], "Winter pruning");

    let world = World::filled();
    written(&world, |value| {
        value["gaps"] = json!([{"name": "Winter pruning", "question": "Done any?"}]);
    });
    world.general();
    assert_eq!(world.overview()["adding"], json!([]));
}

#[test]
fn what_is_not_yet_so_is_not_sent_to_the_writer() {
    let world = World::new();
    world.act(
        "about_save",
        json!({"name": "Sam Carter", "title": "", "place": "", "email": "", "phone": "", "links": []}),
    );
    let mut story = highlight("new1", "Typing", "Automated invoice entry", &[], "");
    story["reads_as"] = json!("SAMPLEWORDS of entry");
    story["question"] = json!("QUESTIONWORDS?");
    story["estimate"] =
        json!({"text": "about ESTIMATEWORDS saved", "working": "200 a day, 3 minutes each"});
    let mut answer = nothing();
    answer["entries"] = json!([crate::entry("new1", "job", "Maplewood")]);
    answer["highlights"] = json!([story]);
    world.ai.answer("tell", answer);
    world.tell("I automated invoice entry: 200 a day, 3 minutes each.");
    let (id, _) = world.general();
    world.act("change_say", json!({"id": id, "text": "Shorter"}));
    world.changed(&id);
    for purpose in ["pitch", "write", "fill", "change"] {
        let request = world.ai.requests(purpose).remove(0);
        for word in [
            "SAMPLEWORDS",
            "QUESTIONWORDS",
            "ESTIMATEWORDS",
            "reads_as",
            "\"question\"",
            "mark",
            "suggestion",
        ] {
            assert!(
                !request.prompt.contains(word),
                "{word} in {purpose}: {}",
                request.prompt
            );
        }
    }
    assert!(marked(&world.ai.requests("write")[0], "outline").is_some());
    assert!(read(&world.ai.requests("write")[0], "outline")[0]["highlights"][0]["did"].is_string());
}

#[test]
fn the_name_of_a_group_of_skills_is_no_product() {
    let world = World::filled();
    written(&world, |value| {
        let mut labelled = row("Languages", &["Go"]);
        labelled["label_names"] = json!(["Languages"]);
        value["skills"] = json!([labelled]);
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains("**Languages:** Go"), "{text}");
}
