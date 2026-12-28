//! What AI cost an application, by what it was for, and what applications came to in a month.

use std::sync::atomic::AtomicUsize;

use super::*;
use crate::store;

fn about(usd: &Value, expected: f64) {
    let usd = usd.as_f64().expect("a figure");
    assert!((usd - expected).abs() < 1e-9, "{usd} is not {expected}");
}

/// The costs on a job's page as `(on, dollars, of those on later attempts)`.
fn costs(job: &Value) -> Vec<(String, f64, f64)> {
    let cents = |usd: &Value| (usd.as_f64().unwrap() * 100.0).round() / 100.0;
    job["costs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let on = c["on"].as_str().unwrap().to_owned();
            (on, cents(&c["usd"]), cents(&c["again"]))
        })
        .collect()
}

fn costing(on: &str, usd: f64, again: f64) -> (String, f64, f64) {
    (on.into(), usd, again)
}

/// Reading the posting costs a cent, and every attempt so much.
fn charges(world: &World, filling: f64) {
    *world.fake.read.lock().unwrap() = Arc::new(|brief: &Brief| Posting {
        usd: Some(0.01),
        ..posting(brief)
    });
    world.attempt(move |_, desk, _| {
        desk.spending(Some(filling));
        fill(desk, vec![name()]);
    });
}

/// A job that was run and has its whole bill, which comes after the job is over.
fn run_one(world: &World, title: &str, total: f64) -> String {
    let id = world.add("globex", title);
    world.run();
    world.over(&id);
    until(|| {
        let usd = world.job(&id)["row"]["usd"].as_f64()?;
        ((usd - total).abs() < 1e-9).then_some(())
    });
    id
}

/// Changes what is kept, as an earlier Talaria or an earlier day would have left it.
fn kept(world: &mut World, change: impl FnOnce(&rusqlite::Connection)) {
    world.engine = None;
    let dir = world.dir.path().join("modules").join("apply");
    let (db, _) = store::open(&dir).unwrap();
    change(&db);
    store::summarise(&db).unwrap();
    drop(db);
    world.restart();
}

fn number(id: &str) -> i64 {
    id[1..].parse().unwrap()
}

#[test]
fn a_jobs_cost_says_what_it_went_on_and_what_later_attempts_took() {
    let world = World::ready();
    charges(&world, 0.0);
    let tries = Arc::new(AtomicUsize::new(0));
    world.attempt(move |_, desk, _| {
        if tries.fetch_add(1, Ordering::SeqCst) == 0 {
            desk.spending(Some(0.2));
            fill(desk, vec![ask("Why us?", None, ApplyBasis::Stated)]);
        } else {
            desk.spending(Some(0.25));
            fill(desk, vec![name()]);
        }
    });
    let id = world.add("globex", "one");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    until(|| world.job(&id)["row"]["usd"].as_f64().filter(|u| *u > 0.2));
    world.answer(&world.questions()[0], "The work.");
    until(|| {
        let usd = world.job(&id)["row"]["usd"].as_f64()?;
        (usd > 0.45).then_some(())
    });
    let job = world.job(&id);
    assert_eq!(
        costs(&job),
        [
            costing("reading", 0.01, 0.0),
            costing("filling", 0.45, 0.25)
        ]
    );
    about(&job["row"]["usd"], 0.46);
}

#[test]
fn money_written_down_before_is_read_and_not_split() {
    let mut world = World::ready();
    charges(&world, 0.2);
    let id = run_one(&world, "one", 0.21);
    let job = number(&id);
    kept(&mut world, |db| {
        // As it was written, word for word.
        db.execute(
            "INSERT INTO event (job, at, data) VALUES (?1, ?2, '{\"Spent\":0.3}')",
            rusqlite::params![job, NOW],
        )
        .unwrap();
        db.execute("INSERT INTO touched VALUES (?1)", [job])
            .unwrap();
    });
    let shown = world.job(&id);
    about(&shown["row"]["usd"], 0.51);
    assert_eq!(
        costs(&shown),
        [
            costing("reading", 0.01, 0.0),
            costing("filling", 0.2, 0.0),
            costing("unsplit", 0.3, 0.0),
        ]
    );
}

#[test]
fn applications_are_summed_by_the_month_they_were_sent_or_last_changed() {
    let mut world = World::ready();
    let none = json!({"sent": 0, "sentUsd": 0.0, "unsent": 0, "unsentUsd": 0.0});
    assert_eq!(world.query("costs", json!({"period": "all"})), none);
    charges(&world, 0.2);
    run_one(&world, "one", 0.21);
    let earlier = run_one(&world, "two", 0.21);
    charges(&world, 0.05);
    world.attempt(|_, desk, _| {
        desk.spending(Some(0.05));
        fill(desk, vec![ask("Why us?", None, ApplyBasis::Stated)]);
    });
    run_one(&world, "three", 0.06);
    // One that cost nothing that is known is not counted.
    *world.fake.read.lock().unwrap() = Arc::new(posting);
    world.attempt(|_, desk, _| {
        fill(desk, vec![name()]);
    });
    let free = world.add("globex", "four");
    world.run();
    world.over(&free);
    // Forty days before: in November.
    let job = number(&earlier);
    kept(&mut world, |db| {
        let mut job = store::job(db, job).unwrap().unwrap();
        job.applied = Some(NOW - 40 * 86_400);
        store::save(db, &job).unwrap();
    });

    let month = world.query("costs", json!({"period": "month"}));
    assert_eq!((&month["sent"], &month["unsent"]), (&json!(1), &json!(1)));
    about(&month["sentUsd"], 0.21);
    about(&month["unsentUsd"], 0.06);
    let all = world.query("costs", json!({"period": "all"}));
    assert_eq!((&all["sent"], &all["unsent"]), (&json!(2), &json!(1)));
    about(&all["sentUsd"], 0.42);
    about(&all["unsentUsd"], 0.06);
}
