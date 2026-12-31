//! What is read of a full mailbox and years of records stays quick: it is read under the lock,
//! and a phone waits ten seconds. Run with `--release -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::*;
use serde_json::{Value, json};

const HELD: usize = 1_200;
const RECORDS: usize = 20_000;
const SECTIONS: [&str; 8] = [
    "banking/to-pay",
    "banking/payments",
    "shopping/arriving",
    "shopping/offers",
    "jobs/alerts",
    "people",
    "reading",
    "social",
];

#[test]
#[ignore = "takes a release build to mean anything"]
#[allow(clippy::too_many_lines)] // Filled, then timed.
fn a_full_mailbox_is_read_in_under_a_tenth_of_a_second() {
    let messages = (0..HELD)
        .map(|n| {
            Message::new(
                &format!("m{n}"),
                &format!("t{n}"),
                &format!("Sender {0} <a@s{0}.example>", n % 90),
                &format!("About {n}"),
                // 45 MB of bodies in all, as a real mailbox holds.
                &"Hello from the invented world. ".repeat(1_200),
            )
            .ago(i64::try_from(n).unwrap() * 20)
        })
        .collect();
    let mut world = World::new(messages);
    world.google().page = 100;
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    world.query("overview", Value::Null);
    world.quit();

    let db = rusqlite::Connection::open(world.module_dir().join("record.db")).unwrap();
    db.execute_batch("BEGIN").unwrap();
    for n in 0..RECORDS {
        let thread = if n < HELD {
            format!("t{n}")
        } else {
            format!("old{n}")
        };
        let thing = (n % 5 == 0).then(|| format!("thing-{}", n / 10));
        if let Some(thing) = &thing {
            db.execute(
                "INSERT OR IGNORE INTO thing VALUES (?1, ?2, 'order', ?2, 'Order', 'Shop', '[]', '')",
                [ME, thing],
            )
            .unwrap();
        }
        let need = (n % 40 == 0).then_some(r#"{"why":"money","say":"Pay","by":"2027-01-05"}"#);
        db.execute(
            "INSERT OR REPLACE INTO record (address, thread, sender, domain, at, section, headline,
             detail, summary, facts, who, mail, need, thing, how)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'A headline of a few words', 'And a line of detail',
             'Two sentences of summary. And the second.', '[[\"Amount\",\"100\"]]', 'Someone',
             ?7, ?8, ?9, 'ai')",
            rusqlite::params![
                ME,
                thread,
                format!("a@s{}.example", n % 90),
                format!("s{}.example", n % 90),
                NOW - i64::try_from(n).unwrap() * 1200,
                SECTIONS[n % SECTIONS.len()],
                format!("m{n}"),
                need,
                thing,
            ],
        )
        .unwrap();
    }
    db.execute_batch("COMMIT").unwrap();
    drop(db);

    world.start();
    world.ready();
    let mut slow = Vec::new();
    for (name, input) in [
        ("inbox", Value::Null),
        ("overview", Value::Null),
        ("folder", json!({"id": "banking"})),
        ("folder", json!({"id": "shopping"})),
        ("conversation", json!({"id": "t5"})),
        ("list", json!({"place": "all"})),
    ] {
        let best = (0..3)
            .map(|_| {
                let from = Instant::now();
                let asked = json!({"module": "mail", "name": name, "input": input});
                if let Err(e) = world.try_call("module_query", asked) {
                    panic!("{name}: {e:?}");
                }
                from.elapsed()
            })
            .min()
            .unwrap();
        println!("{name} {input}: {best:?}");
        if best > Duration::from_millis(100) {
            slow.push((name, best));
        }
    }
    let shown = world.query("folder", json!({"id": "shopping"}));
    let thing = shown["sections"][0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|i| i["thing"].as_str().map(String::from));
    if let Some(thing) = thing {
        let from = Instant::now();
        world.act("star", json!({"ids": [thing], "on": true}));
        println!("star a thing: {:?}", from.elapsed());
    }
    // What one refresh of the interface asks for, after something changed.
    let mut refreshes: Vec<Duration> = (0..7)
        .map(|n| {
            world.act("star", json!({"ids": ["t5"], "on": n % 2 == 0}));
            let from = Instant::now();
            world.query("overview", Value::Null);
            world.query("inbox", Value::Null);
            world.call("home", Value::Null);
            from.elapsed()
        })
        .collect();
    refreshes.sort();
    println!("overview + inbox + home: median {:?}", refreshes[3]);
    // Asked for by the user and not at every change: printed, not held to the same.
    for (name, input) in [
        ("sorting", Value::Null),
        ("search", json!({"text": "headline"})),
    ] {
        let from = Instant::now();
        world.query(name, input);
        println!("{name}: {:?}", from.elapsed());
    }
    assert!(slow.is_empty(), "{slow:?}");
}
