//! What a paired phone adds is Activity's as the phone's, a password that did not open says so,
//! and the past months of someone who pays the user show what came in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{World, harbour};
use serde_json::{Value, json};
use talaria_core::Caller;
use talaria_core::api::dispatch;

/// Asks as a paired phone does.
fn from_phone(w: &World, request: &str, method: &str, params: Value) -> Value {
    let caller = Caller {
        device_id: Some("d1".into()),
        device: "Test Phone".into(),
        request: Some(request.into()),
    };
    dispatch(w.engine(), &caller, method, params).unwrap()
}

fn sent(w: &World, upload: &str, content: &str) {
    let params = json!({"module": "money", "name": "add_file", "input": {
        "upload": upload, "name": format!("{upload}.pdf"), "part": 0, "parts": 1,
        "data": STANDARD.encode(content)}});
    from_phone(w, upload, "module_act", params);
}

fn november(reference: &str) -> String {
    harbour(
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, reference)],
    )
}

fn said_by(entry: &Value) -> (&str, bool) {
    (
        entry["device"].as_str().unwrap(),
        entry["here"].as_bool().unwrap(),
    )
}

#[test]
fn what_a_phone_added_is_recorded_as_the_phones() {
    let mut w = World::new();
    w.first("oct.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    assert_eq!(said_by(&w.entry("Account added")), ("Test Mac", true));
    sent(&w, "nov", &november("1"));
    w.settle();
    assert_eq!(
        said_by(&w.entry("Statement counted")),
        ("Test Phone", false)
    );
    sent(&w, "photo", r#"{"version":2,"outcome":"unsupported"}"#);
    w.settle();
    assert_eq!(
        said_by(&w.entry("A file was not read")),
        ("Test Phone", false)
    );
    // The Mac's own stays the Mac's.
    w.add("dec.pdf", &harbour("2026-12-01", "2026-12-10", &[]));
    assert_eq!(said_by(&w.entry("Statement counted")), ("Test Mac", true));
    // It is kept with the file, through a restart before it was read.
    sent(&w, "later", &format!("WAIT\n{}", november("2")));
    w.until("the reading", || {
        w.overview()["reading"]["now"] == "later.pdf"
    });
    w.restart();
    w.reader.open.store(true, Ordering::SeqCst);
    w.settle();
    assert_eq!(
        said_by(&w.entry("Statement counted")),
        ("Test Phone", false)
    );
}

#[test]
fn a_password_that_did_not_open_says_so_and_offers_no_undo() {
    let w = World::new();
    w.add("locked.pdf", "LOCKED tulip\n{}");
    let id = w.stops()[0]["id"].clone();
    let type_it = |word: &str| {
        let done = w.act(
            "password",
            json!({"id": id, "password": word, "keep": false}),
        );
        w.settle();
        done
    };
    let wrong = type_it("rose");
    w.until("the entry to say so", || {
        w.activity()
            .iter()
            .any(|e| e["title"] == "Password did not open it")
    });
    let entry = w.entry("Password did not open it");
    assert_eq!(entry["detail"], "For locked.pdf");
    assert_eq!(entry["undo"], Value::Null);
    assert!(w.undo(&wrong).is_err());
    assert_eq!(w.stops()[0]["kind"], "password");
    // One that opens it stays as it is, with its Undo.
    type_it("tulip");
    let entry = w.entry("Password entered");
    assert!(!entry["undo"].is_null());
}

/// The twelfth column is December; November is the eleventh.
fn november_of(payee: &Value) -> i64 {
    assert_eq!(payee["columns"][10]["month"], "2026-11");
    payee["columns"][10]["amount"].as_i64().unwrap()
}

#[test]
fn past_months_fit_the_figure_beside_them() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-01", "NEFT-AB00001-LUMEN SYSTEMS PAY", 90_000, "1"),
                (
                    "2026-11-05",
                    "UPI/DR/700000000002/ZF STALL/NWBK/zfstall@okx/lent",
                    -500,
                    "2",
                ),
                (
                    "2026-11-09",
                    "UPI/CR/700000000003/ZF STALL/NWBK/zfstall@okx/back",
                    200,
                    "3",
                ),
            ],
        ),
    );
    let of = |name: &str, way: &str| {
        let row = w
            .rows()
            .into_iter()
            .find(|r| {
                r["way"] == way
                    && r["face"]["name"]
                        .as_str()
                        .unwrap()
                        .to_lowercase()
                        .contains(name)
            })
            .unwrap();
        w.query("transaction", json!({"id": row["id"]}))["payee"].clone()
    };
    // Who only pays the user: what came in, in the transaction and on their own.
    let salary = of("lumen", "in");
    assert_eq!(november_of(&salary), 9_000_000);
    let alone = w.query("payee", json!({"id": salary["face"]["id"]}));
    assert_eq!(
        (november_of(&alone), &alone["received"]),
        (9_000_000, &json!(9_000_000))
    );
    // Paid and paying: money in shows what was received, a payment what was paid.
    let into = of("zf stall", "in");
    assert_eq!(
        (november_of(&into), &into["received"]),
        (20_000, &json!(20_000))
    );
    let out = of("zf stall", "out");
    assert_eq!((november_of(&out), &out["paid"]), (50_000, &json!(50_000)));
    let alone = w.query("payee", json!({"id": out["face"]["id"]}));
    assert_eq!(november_of(&alone), 50_000);
}
