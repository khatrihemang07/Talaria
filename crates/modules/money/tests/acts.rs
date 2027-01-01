//! What the user says, each change taken back: after a restart and in any order.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{World, harbour};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn two_months() -> World {
    let w = World::new();
    w.first(
        "oct.pdf",
        &harbour(
            "2026-10-01",
            "2026-10-31",
            &[(
                "2026-10-03",
                "POS 412345/ZORBA TRADERS",
                -500,
                "500000000001",
            )],
        ),
    );
    w.add(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                (
                    "2026-11-03",
                    "POS 412345/ZORBA TRADERS",
                    -700,
                    "600000000001",
                ),
                (
                    "2026-11-04",
                    "POS 412345/QUILL PAPER CO",
                    -900,
                    "600000000002",
                ),
            ],
        ),
    );
    w
}

fn categories(w: &World) -> Vec<Value> {
    w.rows().iter().map(|r| r["category"].clone()).collect()
}

#[test]
fn one_transaction_or_all_of_a_payee_can_be_filed() {
    let mut w = two_months();
    let row = w.row("ZORBA");
    let one = w.act(
        "categorise",
        json!({"ids": [row["id"]], "category": "food.eating_out", "payee": false}),
    );
    assert_eq!(categories(&w), ["unsorted", "food.eating_out", "unsorted"]);
    let all = w.act(
        "categorise",
        json!({"ids": [row["id"]], "category": "food.groceries", "payee": true}),
    );
    assert_eq!(
        categories(&w),
        ["unsorted", "food.groceries", "food.groceries"]
    );

    // The older one cannot come back over the newer.
    let refused = w.undo(&one).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
    assert_eq!(
        refused.message,
        "This was changed again since. Undo the later change first."
    );
    assert_eq!(
        categories(&w),
        ["unsorted", "food.groceries", "food.groceries"]
    );
    w.restart();
    w.settle();
    w.undo(&all).unwrap();
    assert_eq!(categories(&w), ["unsorted", "food.eating_out", "unsorted"]);
    w.undo(&one).unwrap();
    assert_eq!(categories(&w), ["unsorted", "unsorted", "unsorted"]);
}

#[test]
fn changes_to_different_things_come_back_in_any_order() {
    let w = two_months();
    let zorba = w.row("ZORBA")["face"]["id"].clone();
    let quill = w.row("QUILL")["face"]["id"].clone();
    let first = w.act("place", json!({"id": zorba, "category": "food.eating_out"}));
    let second = w.act("place", json!({"id": quill, "category": "shopping"}));
    let third = w.act("rename_payee", json!({"id": zorba, "name": "Tea man"}));
    w.undo(&first).unwrap();
    assert_eq!(w.row("Tea man")["category"], "unsorted");
    w.undo(&third).unwrap();
    w.undo(&second).unwrap();
    assert_eq!(categories(&w), ["unsorted", "unsorted", "unsorted"]);
    assert_eq!(w.undo(&second).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn a_change_made_twice_is_taken_back_newest_first() {
    let w = two_months();
    let zorba = w.row("ZORBA")["face"]["id"].clone();
    let place = |c: &str| w.act("place", json!({"id": zorba, "category": c}));
    let a = place("food.eating_out");
    let b = place("food.groceries");
    let c = place("food.eating_out");
    assert!(
        w.undo(&a).is_err(),
        "the same value again is still a later change"
    );
    w.undo(&c).unwrap();
    w.undo(&b).unwrap();
    w.undo(&a).unwrap();
    assert_eq!(w.row("ZORBA")["category"], "unsorted");
}

#[test]
fn notes_and_names_are_kept_and_activity_says_no_note() {
    let w = two_months();
    let row = w.row("ZORBA");
    let note = w.act(
        "note",
        json!({"id": row["id"], "text": "for the zebra party"}),
    );
    assert_eq!(
        w.query("transaction", json!({"id": row["id"]}))["note"],
        "for the zebra party"
    );
    assert_eq!(w.list(json!({"search": "zebra party"}))["count"], 1);
    let said = format!("{:?}", w.activity());
    assert!(!said.contains("zebra") && !said.contains("₹700"));
    w.undo(&note).unwrap();
    assert_eq!(w.row("ZORBA")["note"], false);

    let renamed = w.act(
        "rename_payee",
        json!({"id": row["face"]["id"], "name": "Zed"}),
    );
    assert_eq!(w.entry("Payee renamed")["detail"], "Zed");
    let payee = w.query("payee", json!({"id": row["face"]["id"]}));
    assert_eq!(payee["face"]["name"], "Zed");
    assert!(
        payee["was"]
            .as_str()
            .unwrap()
            .eq_ignore_ascii_case("ZORBA TRADERS")
    );
    w.undo(&renamed).unwrap();
    assert_eq!(
        w.query("payee", json!({"id": row["face"]["id"]}))["was"],
        Value::Null
    );
}

#[test]
fn categories_are_added_changed_and_removed() {
    let w = two_months();
    let save = |new: bool, name: &str| {
        w.try_act(
            "category_save",
            json!({"id": "pets", "new": new, "name": name,
            "colour": "teal", "icon": "paw", "counts": true}),
        )
    };
    let added = save(true, "Pets").unwrap();
    assert_eq!(save(true, "Pets").unwrap_err().code, ErrorCode::Validation);
    w.act(
        "place",
        json!({"id": w.row("ZORBA")["face"]["id"], "category": "pets"}),
    );
    let refused = w.undo(&added).unwrap_err();
    assert_eq!(
        refused.message,
        "Payments are in this category now. Remove the category instead."
    );
    let removed = w.act("category_remove", json!({"id": "pets", "to": "other"}));
    assert_eq!(w.row("ZORBA")["category"], "other");
    w.undo(&removed).unwrap();
    assert_eq!(w.row("ZORBA")["category"], "pets");
    let uses = w.holdings()["categories"].clone();
    let pets = uses
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"]["id"] == "pets")
        .unwrap();
    assert_eq!(
        (&pets["payees"], &pets["transactions"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(
        uses.as_array().unwrap().len(),
        45,
        "the 44 shipped and one added: Not sorted is not one to change"
    );
}

#[test]
fn accounts_and_passwords_are_renamed_saved_and_removed() {
    let w = two_months();
    let account = w.overview()["accounts"][0]["id"].clone();
    let renamed = w.act(
        "rename_account",
        json!({"id": account, "name": "Salary account"}),
    );
    assert_eq!(w.row("QUILL")["account"], "Salary account");
    let saved = w.act(
        "password_save",
        json!({"name": "Cards", "password": "tulip"}),
    );
    let id = w.holdings()["passwords"][0]["id"].clone();
    let removed = w.act("password_remove", json!({ "id": id }));
    assert_eq!(w.holdings()["passwords"], json!([]));
    assert!(w.undo(&saved).is_err(), "removed since");
    w.undo(&removed).unwrap();
    assert_eq!(w.holdings()["passwords"][0]["name"], "Cards");
    w.undo(&saved).unwrap();
    assert_eq!(w.holdings()["passwords"], json!([]));
    w.undo(&renamed).unwrap();
    assert_eq!(w.row("QUILL")["account"], "Harbour Bank");
}

#[test]
fn steps_of_a_statement_are_taken_back_latest_first() {
    let w = World::new();
    w.add(
        "locked.pdf",
        &format!(
            "LOCKED tulip\n{}",
            harbour(
                "2026-11-01",
                "2026-11-30",
                &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, ""),]
            )
        ),
    );
    let id = w.stops()[0]["id"].clone();
    let typed = w.act(
        "password",
        json!({"id": id, "password": "tulip", "keep": true}),
    );
    w.settle();
    let accepted = w.accept();
    assert_eq!(w.list(json!({}))["count"], 1);
    assert!(w.undo(&typed).is_err(), "the account came after");
    w.undo(&accepted).unwrap();
    assert_eq!(w.stops()[0]["kind"], "account");
    w.undo(&typed).unwrap();
    assert_eq!(w.stops()[0]["kind"], "password");
    assert_eq!(
        w.holdings()["passwords"],
        json!([]),
        "the kept one went with it"
    );
}

#[test]
fn refusals_change_nothing_and_leave_no_entry() {
    let w = two_months();
    let before = w.activity().len();
    for (name, input) in [
        (
            "categorise",
            json!({"ids": ["t999"], "category": "food.eating_out", "payee": false}),
        ),
        (
            "categorise",
            json!({"ids": [w.row("ZORBA")["id"]], "category": "unsorted", "payee": true}),
        ),
        ("place", json!({"id": "p0", "category": "food.eating_out"})),
        (
            "password",
            json!({"id": "s99", "password": "x", "keep": false}),
        ),
        ("count_anyway", json!({"id": "s1"})),
        ("not_transfer", json!({"id": w.row("ZORBA")["id"]})),
        ("category_remove", json!({"id": "unsorted", "to": "other"})),
        ("set_up_again", Value::Null),
    ] {
        assert!(w.try_act(name, input).is_err(), "{name}");
    }
    assert_eq!(w.activity().len(), before);
}

#[test]
fn activity_opens_a_payee_as_a_payee_a_payment_as_itself_and_no_statement() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[(
                "2026-11-05",
                "UPI/DR/530000000001/ZORBA STORE/HBNK/zorba@hb/NA",
                -400,
                "530000000001",
            )],
        ),
    );
    let row = w.rows()[0].clone();
    let payee = row["face"]["id"].as_str().unwrap().to_owned();
    w.act("rename_payee", json!({"id": payee, "name": "The Corner"}));
    assert_eq!(
        w.entry("Payee renamed")["item"]["id"],
        format!("payee:{payee}")
    );
    w.act("place", json!({"id": payee, "category": "other"}));
    assert_eq!(
        w.entry("Payee sorted")["item"]["id"],
        format!("payee:{payee}")
    );
    w.act("note", json!({"id": row["id"], "text": "a note"}));
    assert_eq!(w.entry("Note saved")["item"]["id"], row["id"]);
    // A statement that was counted has nothing to open.
    assert!(w.entry("Account added")["item"].is_null());
}
