//! What is sent in, the passwords, and what must never be shown.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;
use std::time::{Duration, SystemTime};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{World, harbour};
use serde_json::{Value, json};
use talaria_core::AppError;

fn november(reference: &str) -> String {
    harbour(
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, reference)],
    )
}

fn part(w: &World, upload: &str, n: u32, of: u32, bytes: &[u8]) -> Result<Value, AppError> {
    w.try_act(
        "add_file",
        json!({"upload": upload, "name": "a.pdf", "part": n, "parts": of,
            "data": STANDARD.encode(bytes)}),
    )
}

#[test]
fn a_refused_file_stays_refused_when_its_last_part_comes_again() {
    let w = World::new();
    let content = november("1");
    w.first("nov.pdf", &content);
    let (a, b) = content.as_bytes().split_at(30);
    part(&w, "again", 0, 2, a).unwrap();
    let refused = part(&w, "again", 1, 2, b).unwrap_err();
    assert_eq!(
        refused.message,
        "That file was already added, on 26 December."
    );
    let repeated = part(&w, "again", 1, 2, b).unwrap_err();
    assert_eq!(repeated.message, refused.message);
    assert_eq!(
        part(&w, "again", 0, 2, a).unwrap_err().message,
        refused.message
    );
}

#[test]
fn a_file_in_many_parts_arrives_in_any_order_and_across_a_restart() {
    let mut w = World::new();
    let content = november("1");
    let parts: Vec<&[u8]> = content.as_bytes().chunks(40).collect();
    let of = u32::try_from(parts.len()).unwrap();
    assert!(of > 3);
    let send = |w: &World, n: u32| part(w, "many", n, of, parts[n as usize]).unwrap();
    send(&w, 1);
    send(&w, 0);
    w.restart();
    w.settle();
    for n in 2..of {
        send(&w, n);
    }
    w.settle();
    assert_eq!(w.stops()[0]["kind"], "account", "read whole and in order");
}

const HALF: &str = "Too many files are half sent. Try again later.";

#[test]
fn files_half_sent_are_few_and_old_ones_are_cleared() {
    let w = World::new();
    for n in 0..10 {
        part(&w, &format!("h{n}"), 0, 2, b"x").unwrap();
    }
    assert_eq!(part(&w, "one-more", 0, 2, b"x").unwrap_err().message, HALF);
    // One already under way goes on.
    part(&w, "h0", 0, 2, b"x").unwrap();
    // A day later they are cleared, without a restart.
    let yesterday = SystemTime::now() - Duration::from_hours(25);
    for folder in fs::read_dir(w.data().join("uploads")).unwrap() {
        fs::File::open(folder.unwrap().path())
            .unwrap()
            .set_modified(yesterday)
            .unwrap();
    }
    part(&w, "one-more", 0, 2, b"x").unwrap();
    assert_eq!(fs::read_dir(w.data().join("uploads")).unwrap().count(), 1);
}

#[test]
fn files_half_sent_are_small_together() {
    let w = World::new();
    let chunk = vec![b'x'; 525_000];
    let mut refused = None;
    'sending: for upload in 0..4 {
        for n in 0..39 {
            if let Err(e) = part(&w, &format!("big{upload}"), n, 40, &chunk) {
                refused = Some((upload * 39 + n, e.message));
                break 'sending;
            }
        }
    }
    // 60 MB of parts are held at most.
    assert_eq!(refused, Some((114, HALF.to_string())));
}

fn locked(password: &str, reference: &str) -> String {
    format!("LOCKED {password}\n{}", november(reference))
}

fn saved(w: &World) -> Vec<String> {
    w.holdings()["passwords"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_string())
        .collect()
}

fn on_disk(w: &World) -> String {
    fs::read_to_string(w.data().join("passwords.json")).unwrap_or_default()
}

#[test]
fn a_typed_password_is_kept_only_once_it_opened_the_file() {
    let w = World::new();
    w.add("locked.pdf", &locked("tulip-secret", "1"));
    let id = w.stops()[0]["id"].clone();
    w.act(
        "password",
        json!({"id": id, "password": "wrong-secret", "keep": true}),
    );
    w.settle();
    assert_eq!(saved(&w), Vec::<String>::new());
    assert!(!on_disk(&w).contains("wrong-secret"));
    w.act(
        "password",
        json!({"id": id, "password": "tulip-secret", "keep": true}),
    );
    w.settle();
    assert_eq!(saved(&w), ["For locked.pdf"]);
}

#[test]
fn a_kept_password_opens_every_other_file_waiting_for_one() {
    let w = World::new();
    w.first("a.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    w.add("one.pdf", &locked("tulip", "1"));
    w.add("two.pdf", &locked("tulip", "2"));
    w.add("other.pdf", &locked("rose", "3"));
    let id = w.stops()[0]["id"].clone();
    w.act(
        "password",
        json!({"id": id, "password": "tulip", "keep": true}),
    );
    w.settle();
    assert_eq!(w.stops().len(), 1, "only the one with another password");
    assert_eq!(w.rows().len(), 2);
    assert_eq!(
        w.query("stop", json!({"id": w.stops()[0]["id"]}))["wrong"],
        false
    );
    w.act(
        "password_save",
        json!({"name": "Roses", "password": "rose"}),
    );
    w.settle();
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.rows().len(), 3);
}

#[test]
fn a_removed_password_is_deleted_at_the_next_start() {
    let mut w = World::new();
    let added = w.act(
        "password_save",
        json!({"name": "Cards", "password": "tulip-secret"}),
    );
    w.undo(&added).unwrap();
    assert!(!on_disk(&w).contains("tulip-secret"), "its undo is spent");
    w.act(
        "password_save",
        json!({"name": "Cards", "password": "tulip-secret"}),
    );
    let id = w.holdings()["passwords"][0]["id"].clone();
    let removed = w.act("password_remove", json!({ "id": id }));
    w.undo(&removed).unwrap();
    assert_eq!(saved(&w), ["Cards"]);
    let removed = w.act("password_remove", json!({ "id": id }));
    w.restart();
    w.settle();
    assert!(!on_disk(&w).contains("tulip-secret"));
    let refused = w.undo(&removed).unwrap_err();
    assert_eq!(
        refused.message,
        "That password was deleted when Talaria started again."
    );
}

#[test]
fn passwords_that_cannot_be_read_are_never_written_over() {
    let mut w = World::new();
    w.settle();
    w.act(
        "password_save",
        json!({"name": "Cards", "password": "tulip"}),
    );
    fs::write(w.data().join("passwords.json"), "[{broken").unwrap();
    let refused = w
        .try_act("password_save", json!({"name": "New", "password": "rose"}))
        .unwrap_err();
    assert_eq!(
        refused.message,
        "The saved passwords could not be read, so they are left as they are. Restart Talaria to \
         start a new list."
    );
    assert_eq!(on_disk(&w), "[{broken");
    w.restart();
    w.entry("Saved passwords set aside");
    let aside = fs::read_dir(w.data())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("passwords.damaged-"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(w.data().join(aside)).unwrap(),
        "[{broken"
    );
    w.act("password_save", json!({"name": "New", "password": "rose"}));
    assert_eq!(saved(&w), ["New"]);
}

/// How a printed text is shown.
fn shown(printed: &str) -> String {
    let w = World::new();
    w.first(
        "a.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", printed, -5, "600000000001")],
        ),
    );
    let one = w.query("transaction", json!({"id": w.rows()[0]["id"]}));
    one["printed"][0]["text"].as_str().unwrap().to_string()
}

#[test]
fn numbers_split_apart_and_glued_pans_are_hidden() {
    for (printed, as_shown) in [
        ("TO 1234 5678 9012 OK", "TO XXXX9012 OK"),
        ("AC 5010-0123-4567-89", "AC XXXX6789"),
        ("PH 98765 43210", "PH XXXX3210"),
        ("CARD 4000 XXXX XXXX 5310", "CARD XXXX5310"),
        ("IDABCDE1234FZ9", "IDXXXXXXXXXXZ9"),
        ("UTR123456789012X", "UTRXXXX9012X"),
        // Left as printed: dates, amounts, times, a short number and the payment's own reference.
        ("DUE 03-11-2026 05-12-2026", "DUE 03-11-2026 05-12-2026"),
        ("ON 2026-11-03 2026-11-04", "ON 2026-11-03 2026-11-04"),
        (
            "RS 1,23,45,678.00 AT 11:22:33",
            "RS 1,23,45,678.00 AT 11:22:33",
        ),
        ("LOT 1234 5678", "LOT 1234 5678"),
        ("REF 600000000001", "REF 600000000001"),
        ("REF 600000000001 NO 42", "REF 600000000001 NO 42"),
    ] {
        assert_eq!(shown(printed), as_shown, "{printed}");
    }
}
