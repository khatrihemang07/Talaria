//! A confirmation the site showed after the last click stays one, whatever it shows next.

use std::sync::Mutex;

use serde_json::{Value, json};

use super::*;
use crate::reach::Posting;

const THANKS: &str = "APPLICATION SUCCESSFUL\nThank you for applying! You have applied to Backend \
                      Engineer\nVerify your email address to follow your application.";
const SENTENCE: &str = "Thank you for applying";
const VERIFY: &str = "Verify your email\nWe have sent you a link.";
const LIST: &str = "My applications\nBackend Engineer\nUnder review";

/// One job whose session makes the last click, sees these pages and then ends as `end` says.
fn after_the_click(
    pages: &'static [&'static str],
    end: impl Fn(&dyn Desk) -> Option<Claim> + Send + Sync + 'static,
) -> Value {
    let world = World::ready();
    world.attempt(move |_, desk, _| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        desk.click(form, "Submit application", true).unwrap();
        for text in pages {
            page(desk, text);
        }
        if let Some(claim) = end(desk) {
            assert_eq!(desk.end(claim).unwrap(), Ruling::Over);
        }
    });
    let id = world.add("globex", "one");
    world.run();
    world.over(&id)
}

fn is_applied(job: &Value) {
    assert_eq!(job["row"]["state"], "applied", "{}", job["row"]);
    let confirmation = job["confirmation"].as_str().unwrap();
    assert!(confirmation.contains("applied") || confirmation.contains(SENTENCE));
}

#[test]
fn a_confirmation_on_an_earlier_page_after_the_click_still_counts() {
    let said = || Some(Claim::Applied(SENTENCE.into()));
    is_applied(&after_the_click(&[THANKS, VERIFY, LIST], move |_| said()));
}

#[test]
fn neither_unclear_nor_a_stop_loses_a_confirmation() {
    for claim in [
        || Claim::Unclear("The last page says nothing".into()),
        || Claim::Stopped(ApplyStop::Code, String::new()),
        || Claim::Stopped(ApplyStop::Stuck, String::new()),
        || Claim::Stopped(ApplyStop::Questions, String::new()),
    ] {
        is_applied(&after_the_click(&[THANKS, LIST], move |_| Some(claim())));
    }
    // A session that ends without a word.
    is_applied(&after_the_click(&[THANKS, VERIFY], |_| None));
}

#[test]
fn saying_it_was_applied_to_before_confirms_on_this_postings_page_after_the_click() {
    const AGAIN: &str = "Backend Engineer\nYou have already applied for this job.";
    let job = after_the_click(&[AGAIN], |_| Some(Claim::Unclear(String::new())));
    is_applied(&job);
}

#[test]
fn what_is_not_a_new_confirmation_confirms_nothing() {
    for pages in [
        &["If you have already applied, sign in to follow it."][..],
        &["You have not already applied to this job."][..],
        &["Your application was not submitted."][..],
        &[LIST][..],
    ] {
        let job = after_the_click(pages, |_| Some(Claim::Unclear(String::new())));
        assert_eq!(job["row"]["stop"], "unclear", "{pages:?}");
    }
}

#[test]
fn the_session_is_told_the_moment_it_is_recorded() {
    let world = World::ready();
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    world.attempt(move |_, desk, _| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        kept.lock().unwrap().push(desk.confirmed());
        desk.click(form, "Submit application", true).unwrap();
        page(desk, THANKS);
        kept.lock().unwrap().push(desk.confirmed());
    });
    let id = world.add("globex", "one");
    world.run();
    world.over(&id);
    let told = told.lock().unwrap();
    assert_eq!(told[0], None);
    assert!(
        told[1].as_deref().is_some_and(|s| s.contains(SENTENCE)),
        "{told:?}"
    );
}

#[test]
fn a_job_ruled_out_names_the_limit() {
    let world = World::ready();
    world.act(
        "limits_save",
        json!({"maxYears": 3, "places": [], "remote": true, "graduationYear": null}),
    );
    let sentence = "4+ years of software development experience";
    *world.fake.read.lock().unwrap() = Arc::new(move |_| Posting {
        title: "one".into(),
        company: "globex".into(),
        description: sentence.into(),
        years: Some((4, sentence.into())),
        ..Posting::default()
    });
    let id = world.add("globex", "one");
    world.run();
    assert_eq!(
        world.over(&id)["row"]["line"],
        "“4+ years of software development experience”, your limit is 3"
    );
}
