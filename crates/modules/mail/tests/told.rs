//! A phone keeps its saved copy of Mail until it is told that Mail changed, so what Mail changes
//! by itself is told of, and nothing else is.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};

const DAY: i64 = 24 * 60 * 60;

fn bank() -> Message {
    let from = "Quill Bank <alerts@quillbank.example>";
    Message::new("m1", "t1", from, "A letter", "Words.").ago(1)
}

/// Connected, sorting on, with the mail read as `reading`.
fn placed(minute: Option<Duration>, reading: &Value) -> World {
    let mut world = World::new(vec![bank()]);
    if let Some(minute) = minute {
        world.pace.minute = minute;
    }
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    quiet();
    world.act("test_place", json!({"id": "t1", "reading": reading}));
    world
}

/// Long enough for what a change woke to have looked and gone to sleep.
fn quiet() {
    thread::sleep(Duration::from_millis(800));
}

/// Counts what the engine says of changes from here on.
fn told(world: &World) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    world.engine().on_change(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    count
}

fn conversation(world: &World) -> Value {
    world.conversation("t1")["record"].clone()
}

#[test]
fn a_code_that_ran_out_is_told_of_once_and_then_nothing() {
    let code = json!({"section": "accounts/codes", "facts": [["Code", "482913"]]});
    let world = placed(None, &code);
    quiet();
    let count = told(&world);
    // Still good: nothing to say, however many looks.
    world.now.fetch_add(10 * 60, Ordering::SeqCst);
    quiet();
    assert_eq!(count.load(Ordering::SeqCst), 0);

    world.now.fetch_add(30 * 60, Ordering::SeqCst);
    until(|| (count.load(Ordering::SeqCst) > 0).then_some(()));
    quiet();
    let once = count.load(Ordering::SeqCst);
    world.now.fetch_add(10 * 60, Ordering::SeqCst);
    quiet();
    assert_eq!(count.load(Ordering::SeqCst), once);
}

/// Six days past its day, one short of being given up.
fn bill() -> Value {
    json!({"section": "banking/to-pay", "need": {"why": "money", "say": "Pay", "by": "2026-12-20"}})
}

#[test]
fn a_bill_long_past_is_moved_and_told_of_without_being_asked_for() {
    let world = placed(None, &bill());
    quiet();
    let count = told(&world);
    world.now.fetch_add(3 * DAY, Ordering::SeqCst);
    until(|| (count.load(Ordering::SeqCst) > 0).then_some(()));
    assert_eq!(conversation(&world)["place"], "banking/statements");
    quiet();
    let once = count.load(Ordering::SeqCst);
    quiet();
    assert_eq!(count.load(Ordering::SeqCst), once);
}

#[test]
fn a_read_that_moves_a_bill_says_so() {
    // Nobody else looks for a minute: the read is what moves it.
    let world = placed(Some(Duration::from_mins(1)), &bill());
    quiet();
    let count = told(&world);
    world.now.fetch_add(3 * DAY, Ordering::SeqCst);
    assert_eq!(conversation(&world)["place"], "banking/statements");
    assert_eq!(count.load(Ordering::SeqCst), 1);
    conversation(&world);
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn headers_fetched_after_an_upgrade_are_told_of() {
    let mut world = World::new(vec![bank()]);
    world.start();
    world.connect();
    world.ready();
    world.quit();
    // As held before it was kept whether each was sent to many.
    let db = rusqlite::Connection::open(world.module_dir().join("mail.db")).unwrap();
    db.execute_batch(
        "UPDATE mail SET head = replace(replace(replace(replace(head,
         ',\"bulk\":true', ''), '\"bulk\":true,', ''), ',\"bulk\":false', ''), '\"bulk\":false,', '')",
    )
    .unwrap();
    drop(db);
    world.google().slow = Some((
        "GET /gmail/v1/users/me/messages/m1".into(),
        Duration::from_secs(3),
    ));
    world.start();
    // The check at the start has been told of by now, and Gmail has not yet answered.
    thread::sleep(Duration::from_millis(1500));
    let count = told(&world);
    until(|| (count.load(Ordering::SeqCst) > 0).then_some(()));
    assert_eq!(world.query("sorting", Value::Null)["total"], 0);
}
