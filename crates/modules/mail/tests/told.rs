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
