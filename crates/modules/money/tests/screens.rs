//! What a tester met with the real screens: an Undo that could never work, one entry for two
//! files, changes that changed nothing, and lenders and funds with a person's initials.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, harbour, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn november(lines: &[Line]) -> String {
    harbour("2026-11-01", "2026-11-30", lines)
}

const ONE: [Line; 1] = [("2026-11-03", "POS 412345/ZORBA TRADERS", -5, "1")];

#[test]
fn a_password_cannot_be_taken_back_once_its_counting_was() {
    let w = World::new();
    w.first("oct.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    w.add("locked.pdf", &format!("LOCKED tulip\n{}", november(&ONE)));
    let id = w.stops()[0]["id"].clone();
    let typed = w.act(
        "password",
        json!({"id": id, "password": "tulip", "keep": false}),
    );
    w.settle();
    let counted = w.entry("Statement counted");
    w.call("undo", json!({"undo": counted["undo"]})).unwrap();
    assert_eq!(w.entry("Password entered")["undo"], Value::Null);
    let refused = w.undo(&typed).unwrap_err();
    assert_eq!(refused.code, ErrorCode::NotFound);
}

#[test]
fn a_step_of_a_file_added_again_says_there_is_nothing_to_take_back() {
    let w = World::new();
    w.first("oct.pdf", &harbour("2026-10-01", "2026-10-31", &[]));
    w.add("locked.pdf", "LOCKED x\n{}");
    let left = w.act("leave_out", json!({"id": w.stops()[0]["id"]}));
    w.add("locked.pdf", "LOCKED x\n{}");
    let refused = w.undo(&left).unwrap_err();
    assert_eq!(
        refused.message,
        "That file was added again since, so there is nothing to take back."
    );
    assert_eq!(refused.code, ErrorCode::NotFound);
    assert_eq!(w.entry("Statement left out")["undo"], Value::Null);
}

#[test]
fn each_file_that_fails_has_its_own_entry() {
    let w = World::new();
    w.add("first.pdf", r#"{"version":2,"outcome":"no_table"}"#);
    w.add(
        "second.pdf",
        r#"{"version":2,"outcome":"no_table","diagnostics":{}}"#,
    );
    let entries = || -> Vec<Value> {
        w.activity()
            .into_iter()
            .filter(|e| e["title"] == "A file was not read")
            .collect()
    };
    // An entry is written just after its file has left the queue.
    w.until("both entries", || entries().len() >= 2);
    let failed = entries();
    assert_eq!(failed.len(), 2, "{failed:?}");
    assert!(
        failed[1]["detail"]
            .as_str()
            .unwrap()
            .starts_with("first.pdf:")
    );
}

#[test]
fn a_payee_says_how_many_payments_there_are_either_way() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &november(&[
            ("2026-11-01", "NEFT-AB00001-LUMEN SYSTEMS PAY", 90_000, "1"),
            ("2026-11-15", "NEFT-AB00001-LUMEN SYSTEMS PAY", 1_000, "2"),
        ]),
    );
    let id = w.rows()[0]["face"]["id"].clone();
    let payee = w.query("payee", json!({ "id": id }));
    assert_eq!(
        (&payee["payments"], &payee["entries"]),
        (&json!(0), &json!(2))
    );
}

#[test]
fn a_change_that_changes_nothing_is_said_and_not_recorded() {
    let w = World::new();
    w.first("nov.pdf", &november(&ONE));
    let row = w.rows()[0].clone();
    let payee = row["face"]["id"].clone();
    let account = w.overview()["accounts"][0]["id"].clone();
    let name = row["face"]["name"].clone();
    let before = w.activity().len();
    for (act, input, said) in [
        (
            "rename_payee",
            json!({"id": payee, "name": ""}),
            "It has no name of yours to take off.",
        ),
        (
            "rename_payee",
            json!({"id": payee, "name": name}),
            "That is already its name.",
        ),
        (
            "rename_account",
            json!({"id": account, "name": "Harbour Bank"}),
            "That is already its name.",
        ),
        (
            "note",
            json!({"id": row["id"], "text": "  "}),
            "The note is as it was.",
        ),
    ] {
        assert_eq!(w.try_act(act, input).unwrap_err().message, said, "{act}");
    }
    assert_eq!(w.activity().len(), before);
    w.act("note", json!({"id": row["id"], "text": "tea"}));
    let again = w.try_act("note", json!({"id": row["id"], "text": "tea "}));
    assert_eq!(again.unwrap_err().message, "The note is as it was.");
}

#[test]
fn lenders_and_funds_are_no_persons() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &november(&[
            ("2026-11-05", "ACH D- HOMESTEAD ADVANCES", -4000, "1"),
            ("2026-11-06", "NEFT-AB00001-SUMMIT INDEX FUND", -2000, "2"),
            ("2026-11-07", "NEFT-AB00001-ASHA KUMARI", -3000, "3"),
        ]),
    );
    let face = |name: &str| w.row(name)["face"].clone();
    assert_eq!(
        face("homestead")["kind"],
        "person",
        "nothing says what it is yet"
    );
    w.first(
        "loan.pdf",
        &answer(vec![section(
            "Northway",
            "loan",
            "XXXX9082",
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-05", "EMI RECEIVED", 4000, "4")],
        )]),
    );
    assert_eq!(face("homestead")["kind"], "bank", "it pays a loan");
    for name in ["summit", "asha"] {
        w.act(
            "place",
            json!({"id": face(name)["id"], "category": "investments"}),
        );
    }
    assert_eq!(face("summit")["kind"], "bank");
    assert_eq!(
        face("asha")["kind"],
        "person",
        "named as one, and placed by the user"
    );
}
