//! Things going wrong: a reader that hangs, crashes or answers nonsense, a disk that cannot be
//! written, a restart in the middle, and a great deal at once.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Line, World, harbour};
use serde_json::{Value, json};

fn small(reference: &str) -> String {
    harbour(
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, reference)],
    )
}

#[test]
fn a_bad_file_fails_alone_and_the_next_is_read() {
    let w = World::new();
    let huge = "[".repeat(100_000);
    for (name, content) in [
        ("hang.pdf", "HANG"),
        ("crash.pdf", "CRASH"),
        ("panic.pdf", "PANIC"),
        ("noise.pdf", "not json at all"),
        ("deep.pdf", huge.as_str()),
        ("old.pdf", r#"{"version":1,"outcome":"read"}"#),
        (
            "empty.pdf",
            r#"{"version":2,"outcome":"read","kind":"statement"}"#,
        ),
    ] {
        w.send(name, content).unwrap();
    }
    let bad_row = harbour("2026-11-01", "2026-11-30", &[("2026-13-40", "X", -5, "")]);
    w.send("dates.pdf", &bad_row).unwrap();
    w.send("good.pdf", &small("1")).unwrap();
    w.until("the good one", || w.stops().len() == 1);
    let failed = w.overview()["reading"]["failed"].clone();
    assert_eq!(failed.as_array().unwrap().len(), 8);
    assert_eq!(failed[0]["reason"], "Reading it took too long.");
    assert_eq!(w.entry("A file was not read")["state"], "failed");
    let modules = w.call("modules_list", Value::Null).unwrap();
    assert_eq!(modules[0]["status"]["state"], "on");
}

#[test]
fn nothing_waits_for_the_reader() {
    let w = World::new();
    w.send("slow.pdf", &format!("WAIT\n{}", small("1")))
        .unwrap();
    w.send("next.pdf", &small("2")).unwrap();
    w.until("the reading", || {
        w.overview()["reading"]["now"] == "slow.pdf"
    });
    let start = Instant::now();
    assert_eq!(w.overview()["reading"]["waiting"], 1);
    w.call("home", Value::Null).unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
    w.reader.open.store(true, Ordering::SeqCst);
    w.settle();
    assert_eq!(w.stops().len(), 2);
    assert_eq!(w.overview()["reading"]["done"], 2);
}

#[test]
fn what_was_being_read_at_quit_is_read_again() {
    let mut w = World::new();
    w.send("slow.pdf", &format!("WAIT\n{}", small("1")))
        .unwrap();
    w.until("the reading", || {
        w.overview()["reading"]["now"] == "slow.pdf"
    });
    let start = Instant::now();
    w.reader.open.store(false, Ordering::SeqCst);
    w.restart();
    assert!(start.elapsed() < Duration::from_secs(5));
    w.reader.open.store(true, Ordering::SeqCst);
    w.settle();
    assert_eq!(w.stops().len(), 1);
    assert!(w.reader.reads.load(Ordering::SeqCst) >= 2);
}

#[test]
fn a_reader_that_cannot_be_set_up_says_why_and_can_be_tried_again() {
    let mut w = World::new();
    w.settle();
    w.reader.broken.store(true, Ordering::SeqCst);
    w.restart();
    w.until("the failure", || {
        w.overview()["reader"]["state"] == "failed"
    });
    assert_eq!(
        w.overview()["reader"]["reason"],
        "It needs the internet once."
    );
    w.send("a.pdf", &small("1")).unwrap();
    w.reader.broken.store(false, Ordering::SeqCst);
    w.act("set_up_again", Value::Null);
    w.settle();
    assert_eq!(w.stops().len(), 1);
}

#[test]
fn a_disk_that_cannot_be_written_is_said_and_reading_goes_on() {
    let w = World::new();
    w.first("a.pdf", &small("1"));
    let folder = w.data();
    let set = |mode| fs::set_permissions(folder.join("uploads"), fs::Permissions::from_mode(mode));
    fs::create_dir_all(folder.join("uploads")).unwrap();
    set(0o500).unwrap();
    let refused = w.send("b.pdf", &small("2")).unwrap_err();
    set(0o700).unwrap();
    assert_eq!(
        refused.message,
        "That file could not be kept. Check the space left on the Mac."
    );
    assert_eq!(w.list(json!({}))["count"], 1);
    w.add("b.pdf", &small("2"));
    assert_eq!(w.list(json!({}))["count"], 2);
}

#[test]
fn a_damaged_database_is_set_aside() {
    let mut w = World::new();
    w.first("a.pdf", &small("1"));
    let token = w.act("note", json!({"id": w.rows()[0]["id"], "text": "x"}));
    w.call(
        "module_set_enabled",
        json!({"id": "money", "enabled": false}),
    )
    .unwrap();
    fs::write(w.data().join("money.db"), "rubbish".repeat(500)).unwrap();
    for f in ["money.db-wal", "money.db-shm"] {
        let _ = fs::remove_file(w.data().join(f));
    }
    w.call(
        "module_set_enabled",
        json!({"id": "money", "enabled": true}),
    )
    .unwrap();
    assert_eq!(w.overview()["empty"], true);
    w.entry("Transactions started afresh");
    assert!(w.undo(&token).is_err());
    w.restart();
}

#[test]
fn sixty_files_at_once_are_all_read() {
    let w = World::new();
    w.first("first.pdf", &small("1"));
    for n in 0..60 {
        w.send(&format!("{n}.pdf"), &small(&format!("{}", 1000 + n)))
            .unwrap();
    }
    w.settle();
    assert_eq!(w.list(json!({}))["count"], 61);
    assert_eq!(w.holdings()["statements"].as_array().unwrap().len(), 61);
}

const ROUNDS: usize = 5;

fn timed(work: impl FnOnce()) -> Duration {
    let start = Instant::now();
    work();
    start.elapsed()
}

/// Work of a fixed size and of the sort a read does: text made, sorted, written as JSON and
/// read back. Six times over, to take about as long as working 5000 transactions out, so that
/// other programs cut into both alike.
fn reference() {
    for _ in 0..6 {
        let mut names = std::collections::BTreeMap::new();
        for n in 0..5000_u32 {
            let shop = n.wrapping_mul(2_654_435_761);
            let name = format!("POS {shop}/ZORBA STORE {}", n % 300);
            names.insert(
                name.to_lowercase(),
                json!({"n": n, "name": name, "amount": -100}),
            );
        }
        let rows: Vec<&Value> = names.values().collect();
        let written = serde_json::to_string(&rows).unwrap();
        let read: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(
            std::hint::black_box(read).as_array().map(Vec::len),
            Some(5000)
        );
    }
}

#[test]
fn five_thousand_transactions_are_quick() {
    let w = World::new();
    let dates: Vec<String> = (0..5000)
        .map(|n| format!("2026-{:02}-{:02}", 1 + n % 11, 1 + n % 28))
        .collect();
    let names: Vec<String> = (0..5000)
        .map(|n| format!("POS 412345/ZORBA STORE {}", n % 300))
        .collect();
    let references: Vec<String> = (0..5000)
        .map(|n| format!("{}", 700_000_000_000_u64 + n))
        .collect();
    let lines: Vec<Line> = (0..5000)
        .map(|n| {
            (
                dates[n].as_str(),
                names[n].as_str(),
                -100,
                references[n].as_str(),
            )
        })
        .collect();
    w.first("all.pdf", &harbour("2026-01-01", "2026-11-30", &lines));
    let id = w.rows()[0]["id"].clone();
    // The best of several rounds, each beside work of a fixed size timed in the same moment: a
    // busy Mac slows both, a slower program only one of them.
    let mut unit = Duration::MAX;
    // Overview and list, first as worked out again after a change, then from memory.
    let mut best = [[Duration::MAX; 2]; 2];
    for round in 0..ROUNDS {
        w.act("note", json!({"id": id, "text": format!("x{round}")}));
        for [overview, list] in &mut best {
            unit = unit.min(timed(reference));
            *overview = (*overview).min(timed(|| drop(w.overview())));
            *list = (*list).min(timed(|| drop(w.list(json!({})))));
        }
    }
    println!("reference {unit:?}, [overview, list] worked out again and from memory {best:?}");
    // Only the first read after a change works everything out; the rest are quick.
    let [[worked_out, list], [again, list_again]] = best;
    assert!(worked_out < unit * 3, "{worked_out:?} against {unit:?}");
    for quick in [list, again, list_again] {
        assert!(quick < unit / 4, "{quick:?} against {unit:?}");
    }
    if !cfg!(debug_assertions) {
        let slowest = [worked_out, list, again, list_again].into_iter().max();
        assert!(slowest.unwrap() < Duration::from_millis(50), "{slowest:?}");
    }
}
