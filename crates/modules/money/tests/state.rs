//! Undo and state: steps of a statement taken out since, a file that could not be kept, and an
//! entry that must not be lost when Talaria quits at the wrong moment.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{World, answer, harbour, section};
use rusqlite::Connection;
use serde_json::{Value, json};

fn november() -> String {
    harbour(
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, "1")],
    )
}

fn statement_id(w: &World) -> Value {
    w.holdings()["statements"][0]["id"].clone()
}

/// The step cannot be taken back while the statement is out, and can once it is in again.
fn refused_while_removed(w: &World, step: &Value) {
    let removed = w.act("statement_remove", json!({ "id": statement_id(w) }));
    let refused = w.undo(step).unwrap_err();
    assert_eq!(
        refused.message,
        "That statement was taken out since. Undo that first."
    );
    assert_eq!(w.stops(), Vec::<Value>::new());
    w.undo(&removed).unwrap();
    w.undo(step).unwrap();
    assert_eq!(w.stops().len(), 1);
}

#[test]
fn accepting_is_not_undone_under_a_removal() {
    let w = World::new();
    w.add("nov.pdf", &november());
    let accepted = w.accept();
    refused_while_removed(&w, &accepted);
}

#[test]
fn a_password_is_not_undone_under_a_removal() {
    let w = World::new();
    w.first("a.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    w.add("locked.pdf", &format!("LOCKED tulip\n{}", november()));
    let id = w.stops()[0]["id"].clone();
    let typed = w.act(
        "password",
        json!({"id": id, "password": "tulip", "keep": false}),
    );
    w.settle();
    let removed_id = w.holdings()["statements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["file"] == "locked.pdf")
        .unwrap()["id"]
        .clone();
    let removed = w.act("statement_remove", json!({ "id": removed_id }));
    assert!(w.undo(&typed).is_err());
    assert_eq!(w.stops(), Vec::<Value>::new());
    w.undo(&removed).unwrap();
    w.undo(&typed).unwrap();
    assert_eq!(w.stops()[0]["kind"], "password");
}

#[test]
fn counting_anyway_is_not_undone_under_a_removal() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let mut bad = section(
        "Harbour Bank",
        "savings",
        "7788",
        "2026-12-01",
        "2026-12-10",
        &[("2026-12-02", "POS 412345/ZORBA TRADERS", -7, "2")],
    );
    bad["checks"] = json!([{"name": "balance_chain", "outcome": "failed"}]);
    w.add("dec.pdf", &answer(vec![bad]));
    let counted = w.act("count_anyway", json!({"id": w.stops()[0]["id"]}));
    let id = w.holdings()["statements"][0]["id"].clone();
    let removed = w.act("statement_remove", json!({ "id": id }));
    assert!(w.undo(&counted).is_err());
    assert_eq!(w.stops(), Vec::<Value>::new());
    w.undo(&removed).unwrap();
    w.undo(&counted).unwrap();
    assert_eq!(w.stops()[0]["kind"], "figures");
}

#[test]
fn a_file_that_could_not_be_kept_can_be_dismissed() {
    let w = World::new();
    w.send("bad.pdf", "PANIC").unwrap();
    w.until("the failure", || {
        w.overview()["reading"]["failed"].as_array().unwrap().len() == 1
    });
    let id = w.overview()["reading"]["failed"][0]["id"].clone();
    let dismissed = w.act("leave_out", json!({ "id": id }));
    assert_eq!(w.overview()["reading"]["failed"], json!([]));
    // Taken back, it is read once more, and fails again.
    w.undo(&dismissed).unwrap();
    w.until("the failure again", || {
        w.overview()["reading"]["failed"].as_array().unwrap().len() == 1
    });
}

#[test]
fn the_entry_of_a_counted_statement_is_made_up_at_the_next_start() {
    let mut w = World::new();
    w.first("oct.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    // As if Talaria quit after counting and before the entry was written.
    let activity = Connection::open(w.dir.path().join("activity.db")).unwrap();
    activity
        .execute_batch(
            "CREATE TRIGGER lost BEFORE INSERT ON entry WHEN NEW.kind = 'statement' \
             BEGIN SELECT RAISE(ABORT, 'lost'); END",
        )
        .unwrap();
    w.add("nov.pdf", &november());
    let counted = |w: &World| {
        w.activity()
            .into_iter()
            .filter(|e| e["title"] == "Statement counted")
            .collect::<Vec<_>>()
    };
    assert_eq!(counted(&w).len(), 0);
    activity.execute_batch("DROP TRIGGER lost").unwrap();
    w.restart();
    let entries = counted(&w);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["detail"], "Harbour Bank, 1 to 30 November 2026");
    w.call("undo", json!({"undo": entries[0]["undo"]})).unwrap();
    assert_eq!(w.rows().len(), 0);
    w.restart();
    assert_eq!(counted(&w).len(), 1, "once");
}
