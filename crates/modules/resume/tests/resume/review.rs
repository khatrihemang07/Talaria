//! The reviewer flags lines, one request fixes them, and only what changed is checked.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use talaria_core::AiRequest;

use crate::{World, draft, lines, marked, read, until};

const SEARCH: &str = "Built search over 2,000 recipes with C++";
const BETTER: &str = "Built the recipe search of the app in C++, across 2,000 recipes";

/// The id of the asked or reviewed line that starts like this.
fn id_of(request: &AiRequest, mark: &str, start: &str) -> Option<Value> {
    let all = read(request, mark);
    let found = all
        .as_array()?
        .iter()
        .find(|l| l["text"].as_str().is_some_and(|t| t.starts_with(start)));
    found.map(|l| l["id"].clone())
}

/// Flags the line that starts like `flagged`, and does not bear out what starts like `refused`.
fn reviewer(world: &World, flagged: &'static str, refused: Option<&'static str>) {
    world.ai.on("judge", move |request| {
        if marked(request, "changed").is_some() {
            let refused = refused.and_then(|r| id_of(request, "changed", r));
            return Ok(json!({"unsupported": refused.into_iter().collect::<Vec<_>>()}));
        }
        let flags: Vec<Value> = id_of(request, "lines", flagged)
            .into_iter()
            .map(|id| json!({"id": id, "why": "Says little"}))
            .collect();
        Ok(json!({"remarks": [], "flags": flags, "unsupported": []}))
    });
}

/// Fixes the line that starts like `start` with `text`.
fn fixer(world: &World, start: &'static str, text: &'static str) {
    world.ai.on("fill", move |request| {
        let fixed: Vec<Value> = id_of(request, "lines", start)
            .into_iter()
            .map(|id| json!({"id": id, "text": text, "names": ["C++"]}))
            .collect();
        Ok(json!({ "lines": fixed }))
    });
}

/// Removes the page once `asked` reviewer requests have been made, the last of them still
/// unanswered, and gives how many there are a moment later.
fn removed_during(world: &World, asked: usize) -> usize {
    let role = world.overview()["general"][0]["id"].clone();
    world.act("make", json!({"id": role}));
    let id = world.overview()["general"][0]["page"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    until(|| (world.ai.requests("judge").len() == asked).then_some(()));
    world.id_act("page_remove", &id);
    // A retry would follow at once.
    std::thread::sleep(std::time::Duration::from_secs(2));
    world.ai.requests("judge").len()
}

#[test]
fn a_review_of_a_removed_page_is_not_asked_again() {
    let world = World::filled();
    let held = world.ai.hold("judge");
    assert_eq!(removed_during(&world, 1), 1);
    held.store(true, Ordering::SeqCst);
}

#[test]
fn a_check_of_a_removed_page_is_not_asked_again() {
    let world = World::filled();
    reviewer(&world, "Built search", None);
    let ai = world.ai.clone();
    world.ai.on("fill", move |request| {
        // From here on the reviewer does not answer.
        ai.hold("judge");
        let id = id_of(request, "lines", "Built search");
        Ok(json!({"lines": [{"id": id, "text": BETTER, "names": ["C++"]}]}))
    });
    assert_eq!(removed_during(&world, 2), 2);
}

#[test]
fn a_highlight_gets_one_line() {
    let world = World::filled();
    world.ai.on("write", |request| {
        let mut value = draft(request);
        let mut again = value["lines"][0].clone();
        again["long"] = json!("Rewrote the import of invoices");
        again["short"] = json!("Rewrote the import of invoices");
        again["rank"] = json!(9);
        value["lines"].as_array_mut().unwrap().push(again);
        Ok(value)
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains("Rewrote the invoice import"), "{text}");
    assert!(!text.contains("import of invoices"), "{text}");
    assert_eq!(page["spare"], json!([]));
}

#[test]
fn a_flagged_line_is_fixed_and_only_the_change_is_checked() {
    let world = World::filled();
    reviewer(&world, "Built search", None);
    fixer(&world, "Built search", BETTER);
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(BETTER), "{text}");
    assert!(!text.contains(SEARCH), "{text}");
    assert_eq!(page["spare"], json!([]));
    assert_eq!(world.ai.requests("write").len(), 1);
    let fix = read(&world.ai.requests("fill")[0], "lines").to_string();
    assert!(fix.contains("Says little"), "{fix}");
    let reviews = world.ai.requests("judge");
    assert_eq!(reviews.len(), 2);
    let checked = read(&reviews[1], "changed");
    assert_eq!(checked.as_array().unwrap().len(), 1, "{checked}");
    assert_eq!(checked[0]["text"], BETTER.replace("**", ""));
    // Both readings are told which fact is which.
    let labelled =
        |h: &Value| h["did"] == SEARCH && h["with"] == json!(["C++"]) && h["result"].is_string();
    assert!(labelled(&checked[0]["highlight"]), "{checked}");
    let reviewed = read(&reviews[0], "lines");
    let lines = reviewed.as_array().unwrap();
    assert!(
        lines.iter().any(|l| labelled(&l["highlight"])),
        "{reviewed}"
    );
    let record = read(&reviews[0], "record").to_string();
    assert!(record.contains(r#""with":["C++"]"#), "{record}");
}

#[test]
fn a_wording_the_check_refuses_leaves_the_old_one() {
    let world = World::filled();
    reviewer(&world, "Built search", Some("Built the recipe"));
    fixer(&world, "Built search", BETTER);
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(SEARCH), "{text}");
    assert!(!text.contains(BETTER), "{text}");
}

#[test]
fn a_change_that_cannot_be_checked_is_not_used() {
    let world = World::filled();
    reviewer(&world, "Built search", None);
    fixer(&world, "Built search", BETTER);
    world.ai.on("judge", |request| {
        if marked(request, "changed").is_some() {
            return Ok(json!("no"));
        }
        Ok(json!({"remarks": [], "flags": [], "unsupported": []}))
    });
    let (_, page) = world.general();
    assert_eq!(page["state"], "ready", "{page}");
    assert!(lines(&page).join("\n").contains(SEARCH));
}

/// A reviewer that does not bear out `words` of the line that starts like `start`.
fn doubter(world: &World, start: &'static str, words: &'static str) {
    world.ai.on("judge", move |request| {
        if marked(request, "changed").is_some() {
            return Ok(json!({"unsupported": [], "worse": []}));
        }
        let claims: Vec<Value> = id_of(request, "lines", start)
            .into_iter()
            .map(|id| json!({"id": id, "words": words}))
            .collect();
        Ok(json!({"remarks": [], "flags": [], "unsupported": claims}))
    });
}

#[test]
fn a_line_named_unsupported_for_words_it_does_not_say_stays() {
    let world = World::filled();
    doubter(&world, "Built search", "says little");
    let (_, page) = world.general();
    assert!(lines(&page).join("\n").contains(SEARCH), "{page}");
}

#[test]
fn a_claim_not_borne_out_leaves_the_highlights_own_words() {
    const CLAIMED: &str = "Built the search that cooks love over 2,000 recipes with C++";
    let world = World::filled();
    world.ai.on("write", |request| {
        let mut value = draft(request);
        value["lines"][1]["long"] = json!(CLAIMED);
        value["lines"][1]["short"] = json!(CLAIMED);
        value["lines"][1]["names"] = json!(["C++"]);
        Ok(value)
    });
    doubter(&world, "Built the search", "that cooks love");
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(!text.contains("cooks love"), "{text}");
    assert!(text.contains(SEARCH), "{text}");
}

#[test]
fn a_new_wording_that_says_less_than_the_old_is_not_taken() {
    let world = World::filled();
    fixer(&world, "Built search", BETTER);
    world.ai.on("judge", |request| {
        if marked(request, "changed").is_some() {
            let worse = id_of(request, "changed", "Built the recipe");
            return Ok(json!({"unsupported": [], "worse": worse.into_iter().collect::<Vec<_>>()}));
        }
        let flags: Vec<Value> = id_of(request, "lines", "Built search")
            .into_iter()
            .map(|id| json!({"id": id, "why": "Says little"}))
            .collect();
        Ok(json!({"remarks": [], "flags": flags, "unsupported": []}))
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(text.contains(SEARCH), "{text}");
    assert!(!text.contains(BETTER), "{text}");
    let checked = read(&world.ai.requests("judge")[1], "changed");
    assert_eq!(checked[0]["old"], SEARCH, "{checked}");
}

#[test]
fn a_flagged_line_that_cannot_be_bettered_is_ranked_last() {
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
        "Reports",
        "Wrote the monthly reports for the team",
        &[],
    );
    reviewer(&world, "Rewrote the invoice", None);
    let (_, page) = world.general();
    let text = lines(&page);
    let at = |start: &str| text.iter().position(|l| l.starts_with(start)).unwrap();
    assert!(
        at("Wrote the monthly") < at("Rewrote the invoice"),
        "{text:?}"
    );
    // Nothing changed, so there was nothing to check.
    assert_eq!(world.ai.requests("judge").len(), 1);
}

/// Writes the summary, and has the reviewer not bear out some of its words.
fn summary_after_review(summary: &'static str, refused: &'static str) -> String {
    let world = World::filled();
    world.ai.on("write", move |request| {
        let mut value = draft(request);
        value["summary"] = json!({"text": summary, "names": []});
        Ok(value)
    });
    world.ai.on("judge", move |_| {
        Ok(json!({"remarks": [], "flags": [],
            "unsupported": [{"id": "summary", "words": refused}]}))
    });
    world.general().1.to_string()
}

#[test]
fn a_summary_loses_only_the_sentence_that_claims_too_much() {
    let page = summary_after_review(
        "Builds services that hold up. Ran a team of forty. Keeps imports quick.",
        "Ran a team of forty",
    );
    assert!(
        page.contains("Builds services that hold up. Keeps imports quick."),
        "{page}"
    );
    assert!(!page.contains("team of forty"), "{page}");
}

#[test]
fn a_summary_claimed_across_sentences_goes() {
    let page = summary_after_review(
        "Ran a team. Of forty people.",
        "Ran a team. Of forty people",
    );
    assert!(!page.contains("Ran a team"), "{page}");
    assert!(page.contains("There is no summary"), "{page}");
}

#[test]
fn a_highlight_whose_wordings_say_too_much_stands_in_its_own_words() {
    let world = World::filled();
    world.ai.on("write", |request| {
        let mut value = draft(request);
        let lines = value["lines"].as_array_mut().unwrap();
        let search = lines.iter_mut().find(|l| l["long"] == json!(SEARCH));
        // The figure is worked out, not told.
        let search = search.unwrap();
        search["long"] = json!("Built search over recipes with C++, 73% faster than by hand");
        search["short"] = json!("Built recipe search, 73% faster");
        Ok(value)
    });
    let (_, page) = world.general();
    let text = lines(&page).join("\n");
    assert!(!text.contains("73%"), "{text}");
    assert!(text.contains(SEARCH), "{text}");
}

#[test]
fn a_weak_line_in_the_users_own_words_stays_and_is_told_of() {
    const OWN: &str = "Built search over 2,000 recipes with the pre-pass index";
    let world = World::filled();
    let (id, page) = world.general();
    let line = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["lines"].as_array().unwrap())
        .find(|l| l["text"] == SEARCH)
        .unwrap()["id"]
        .clone();
    world.act("line_save", json!({"id": id, "line": line, "text": OWN}));
    reviewer(&world, "Built search", None);
    fixer(&world, "Built search", BETTER);
    world.id_act("make_again", &id);
    let page = world.made(&id);
    let text = lines(&page).join("\n");
    assert!(text.contains(OWN), "{text}");
    let remarks = page["remarks"].to_string();
    assert!(
        remarks.contains("Your own line \\\"Built search over 2,000 recipes")
            && remarks.contains("Says little"),
        "{remarks}"
    );
}
