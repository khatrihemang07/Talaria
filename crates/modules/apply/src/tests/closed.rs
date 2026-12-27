//! "Closed" stands only when something says so; else there was no way to apply.

use super::*;

const HIRING: &str = "Actively hiring. Apply on our other site";

fn stop(kind: ApplyStop, why: &str) -> Claim {
    Claim::Stopped(kind, why.into())
}

/// Runs one attempt and gives the job once it is over.
fn ran(world: &World) -> Value {
    let id = world.add("globex", "one");
    world.run();
    world.over(&id)
}

#[test]
fn closed_that_nothing_says_is_turned_back_once_and_then_is_no_way_to_apply() {
    let world = World::ready();
    let why = "Apply leads to another site that does not hold this job";
    let rulings = Arc::new(Mutex::new(Vec::new()));
    let kept = rulings.clone();
    world.attempt(move |_, desk, _| {
        page(desk, HIRING);
        for _ in 0..2 {
            let ruling = desk.end(stop(ApplyStop::Closed, why)).unwrap();
            kept.lock().unwrap().push(ruling);
        }
    });
    let job = ran(&world);
    until(|| (rulings.lock().unwrap().len() == 2).then_some(()));
    let rulings = rulings.lock().unwrap();
    let Ruling::NotYet(first) = &rulings[0] else {
        panic!("{rulings:?}");
    };
    assert!(first.contains("stop no_way"), "{first}");
    assert_eq!(rulings[1], Ruling::Over);
    let row = &job["row"];
    assert_eq!(
        (&row["stop"], &row["stage"]),
        (&json!("no_way"), &json!("over"))
    );
    assert_eq!(row["line"], why);
    // The claim that was turned back left nothing behind.
    assert_eq!(steps(&job, why), 1);
}

/// How often the record holds these words as a step.
fn steps(job: &Value, words: &str) -> usize {
    let doing = pages(job);
    let doing = doing.iter().flat_map(|p| p["doing"].as_array().unwrap());
    doing
        .filter(|d| d["kind"] == "read" && d["text"] == words)
        .count()
}

#[test]
fn a_claim_that_was_turned_back_is_not_among_what_was_tried() {
    let world = World::ready();
    let why = "The posting is gone, I think";
    world.attempt(move |_, desk, _| {
        page(desk, HIRING);
        let ruling = desk.end(stop(ApplyStop::Closed, why)).unwrap();
        assert!(matches!(ruling, Ruling::NotYet(_)), "{ruling:?}");
        desk.looked();
        desk.end(stop(ApplyStop::Captcha, "")).unwrap();
    });
    let job = ran(&world);
    assert_eq!(job["row"]["stop"], "captcha");
    assert_eq!(steps(&job, why), 0);
}

#[test]
fn closed_stands_when_an_earlier_page_of_the_attempt_or_the_posting_says_so() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, "Sorry. We are no longer accepting applications. Bye");
        page(desk, "Other jobs");
        let ruling = desk.end(stop(ApplyStop::Closed, "It is closed")).unwrap();
        assert_eq!(ruling, Ruling::Over);
    });
    let job = ran(&world);
    assert_eq!(job["row"]["stop"], "closed");
    assert_eq!(
        job["row"]["line"],
        "“We are no longer accepting applications”"
    );

    let world = World::ready();
    *world.fake.read.lock().unwrap() = Arc::new(|brief: &Brief| Posting {
        description: "A role. Applications are closed.".into(),
        ..posting(brief)
    });
    world.attempt(|_, desk, _| {
        page(desk, "Other jobs");
        let ruling = desk.end(stop(ApplyStop::Closed, "It is closed")).unwrap();
        assert_eq!(ruling, Ruling::Over);
    });
    let job = ran(&world);
    assert_eq!(job["row"]["line"], "“Applications are closed”");
}

#[test]
fn no_way_needs_a_picture_looked_at_and_says_why_without_passwords() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    world.attempt(|_, desk, _| {
        page(desk, HIRING);
        let claim = stop(ApplyStop::NoWay, &format!("No form, even as {PASSWORD}"));
        let ruling = desk.end(claim.clone()).unwrap();
        assert!(matches!(ruling, Ruling::NotYet(_)), "{ruling:?}");
        desk.looked();
        assert_eq!(desk.end(claim).unwrap(), Ruling::Over);
    });
    let job = ran(&world);
    assert_eq!(job["row"]["stop"], "no_way");
    let line = job["row"]["line"].as_str().unwrap();
    assert!(
        line.starts_with("No form, even as") && !line.contains(PASSWORD),
        "{line}"
    );
}

#[test]
fn no_way_with_nothing_said_names_the_site_and_can_be_tried_again() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, HIRING);
        desk.looked();
        desk.end(stop(ApplyStop::NoWay, "")).unwrap();
    });
    let job = ran(&world);
    assert_eq!(
        job["row"]["line"],
        "No way to apply was found on jobs.globex.example"
    );
    let id = job["row"]["id"].as_str().unwrap().to_string();
    assert!(world.try_act("apply_anyway", json!({"id": id})).is_err());
    world.attempt(|_, desk, _| {
        fill(desk, vec![name()]);
    });
    world.act("try_again", json!({"id": id}));
    assert_eq!(world.stop_of(&id), "applied");
}

#[test]
fn no_way_after_a_last_click_is_unclear() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        page(desk, HIRING);
        desk.looked();
        assert_eq!(desk.end(stop(ApplyStop::NoWay, "")).unwrap(), Ruling::Over);
    });
    assert_eq!(ran(&world)["row"]["stop"], "unclear");
}
