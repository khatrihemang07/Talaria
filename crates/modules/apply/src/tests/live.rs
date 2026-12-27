//! What the live view says of the attempt under way: what it has cost so far, and what is waited
//! for while nothing new is shown.

use super::*;
use crate::reach::Doing;
use crate::types::{ApplyBusyWith, ApplyDoingKind};

/// Stands an attempt still until told to go on, or stopped.
#[derive(Clone, Default)]
struct Door {
    reached: Arc<AtomicBool>,
    go: Arc<AtomicBool>,
}

impl Door {
    fn wait(&self, halt: &Halt) {
        self.reached.store(true, Ordering::SeqCst);
        while !self.go.load(Ordering::SeqCst) && !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.go.store(false, Ordering::SeqCst);
        self.reached.store(false, Ordering::SeqCst);
    }

    fn open(&self) {
        until(|| self.reached.load(Ordering::SeqCst).then_some(()));
        self.go.store(true, Ordering::SeqCst);
        until(|| (!self.go.load(Ordering::SeqCst)).then_some(()));
    }

    fn arrived(&self) {
        until(|| self.reached.load(Ordering::SeqCst).then_some(()));
    }
}

fn about(usd: &Value, expected: f64) {
    let usd = usd.as_f64().expect("a figure");
    assert!((usd - expected).abs() < 1e-9, "{usd} is not {expected}");
}

/// Reading the posting costs a cent.
fn reading_costs(world: &World) {
    *world.fake.read.lock().unwrap() = Arc::new(|brief: &Brief| Posting {
        usd: Some(0.01),
        ..posting(brief)
    });
}

fn says(desk: &dyn Desk, words: &str) {
    desk.doing(Doing {
        kind: ApplyDoingKind::Words,
        text: words.into(),
        given: Vec::new(),
        picture: None,
    });
}

fn live(world: &World) -> Value {
    world.query("live", Value::Null)
}

#[test]
fn the_cost_runs_along_and_is_written_once_when_the_user_stops_it() {
    let world = World::ready();
    reading_costs(&world);
    let door = Door::default();
    let held = door.clone();
    world.attempt(move |_, desk, halt| {
        desk.spending(Some(0.02));
        desk.spending(Some(0.05));
        held.wait(halt);
    });
    let id = world.add("globex", "one");
    world.run();
    door.arrived();
    about(&live(&world)["usd"], 0.06);
    world.act("stop", json!({"id": id}));
    until(|| live(&world)["job"].is_null().then_some(()));
    until(|| {
        world.job(&id)["row"]["usd"]
            .as_f64()
            .filter(|usd| *usd > 0.02)
    });
    let job = world.job(&id);
    about(&job["row"]["usd"], 0.06);
    about(&job["attempts"][0]["usd"], 0.06);
}

#[test]
fn a_cost_that_is_written_down_is_not_counted_again_while_the_job_still_runs() {
    let world = World::ready();
    reading_costs(&world);
    let door = Door::default();
    let held = door.clone();
    world.attempt(move |_, desk, halt| {
        desk.spending(Some(0.05));
        // As the run does when the session is over, before the job has ended.
        desk.settle();
        // A word of the listener's that comes late.
        desk.spending(Some(0.9));
        held.wait(halt);
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    door.arrived();
    about(&live(&world)["usd"], 0.06);
    door.open();
    world.over(&id);
}

#[test]
fn a_finished_attempt_is_charged_its_last_figure_only() {
    let world = World::ready();
    reading_costs(&world);
    world.attempt(|_, desk, _| {
        desk.spending(Some(0.2));
        // The bill takes the place of the estimate.
        desk.spending(Some(0.25));
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    world.over(&id);
    until(|| world.job(&id)["row"]["usd"].as_f64().filter(|u| *u > 0.02));
    about(&world.job(&id)["attempts"][0]["usd"], 0.26);
}

#[test]
fn a_cost_that_cannot_be_told_is_no_figure() {
    let world = World::ready();
    let door = Door::default();
    let held = door.clone();
    world.attempt(move |_, desk, halt| {
        held.wait(halt);
        desk.spending(Some(0.02));
        // Then a model with no known price.
        desk.spending(None);
        held.wait(halt);
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    door.arrived();
    assert_eq!(live(&world)["usd"], Value::Null);
    door.open();
    door.arrived();
    assert_eq!(live(&world)["usd"], Value::Null);
    door.open();
    let job = world.over(&id);
    assert_eq!(job["attempts"][0]["usd"], Value::Null);
}

#[test]
fn live_says_what_is_waited_for_and_for_how_long() {
    let world = World::ready();
    let door = Door::default();
    let held = door.clone();
    world.attempt(move |_, desk, halt| {
        held.wait(halt);
        desk.busy(ApplyBusyWith::Mail);
        held.wait(halt);
        says(desk, "Looking at the form.");
        desk.busy(ApplyBusyWith::Thinking);
        held.wait(halt);
        fill(desk, vec![name()]);
    });
    assert_eq!(live(&world)["busy"], Value::Null);
    world.add("globex", "one");
    world.run();
    door.arrived();
    assert_eq!(live(&world)["busy"]["what"], "thinking");
    door.open();
    door.arrived();
    std::thread::sleep(Duration::from_millis(1100));
    let busy = live(&world)["busy"].clone();
    assert_eq!(busy["what"], "mail");
    assert!(busy["seconds"].as_u64().unwrap() >= 1, "{busy}");
    door.open();
    door.arrived();
    let busy = live(&world)["busy"].clone();
    assert_eq!(busy, json!({"what": "thinking", "seconds": 0}));
    door.open();
}

#[test]
fn live_counts_pages_within_the_attempt() {
    let world = World::ready();
    let door = Door::default();
    let held = door.clone();
    let first = AtomicBool::new(true);
    world.attempt(move |_, desk, halt| {
        page(desk, "The posting");
        page(desk, "The form");
        // The first ends without a word, so a fresh one starts.
        if first.swap(false, Ordering::SeqCst) {
            page(desk, "Another");
            return;
        }
        held.wait(halt);
        fill(desk, vec![name()]);
    });
    let id = world.add("globex", "one");
    world.run();
    door.arrived();
    assert_eq!(live(&world)["page"]["number"], 2);
    door.open();
    let job = world.over(&id);
    // The record keeps one count over every attempt.
    assert_eq!(job["attempts"][0]["pages"][0]["number"], 4);
}

#[test]
fn whatever_the_list_shows_starts_the_wait_again() {
    let world = World::ready();
    let door = Door::default();
    let held = door.clone();
    world.attempt(move |_, desk, halt| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        held.wait(halt);
        desk.step("The page was slow", false);
        held.wait(halt);
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        held.wait(halt);
        desk.unmade().unwrap();
        held.wait(halt);
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        page(desk, "Email is required. Please correct it");
        held.wait(halt);
        assert_eq!(desk.not_sent("Email is required").unwrap(), Gate::Go);
        held.wait(halt);
        fill(desk, vec![name()]);
    });
    world.add("globex", "one");
    world.run();
    let seconds = || live(&world)["busy"]["seconds"].as_u64().unwrap();
    door.arrived();
    for shown in [
        "a step",
        "a last click",
        "one not made",
        "a click",
        "not sent",
    ] {
        std::thread::sleep(Duration::from_millis(1100));
        door.open();
        door.arrived();
        // The fourth round's click is followed by a page, written down and not listed.
        assert_eq!(seconds(), 0, "{shown}: {}", live(&world)["doing"]);
    }
    door.open();
}

#[test]
fn reading_the_posting_is_said_while_it_lasts() {
    let world = World::ready();
    let door = Door::default();
    let held = door.clone();
    *world.fake.read.lock().unwrap() = Arc::new(move |brief: &Brief| {
        held.wait(&Halt::default());
        posting(brief)
    });
    let id = world.add("globex", "one");
    world.run();
    door.arrived();
    assert_eq!(live(&world)["busy"]["what"], "reading");
    door.open();
    world.over(&id);
}
