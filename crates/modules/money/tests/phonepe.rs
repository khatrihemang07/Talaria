//! A `PhonePe` payment is a transaction: one payment counts once, whichever file told of it first.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, exported, label, printed, section};
use serde_json::{Value, json};

const HARBOUR: &str = "XXXXXXXX7788";

/// ₹450 and ₹1,200 out and ₹90,000 in, as Harbour Bank prints them.
const BANK: [Line; 3] = [
    (
        "2026-11-03",
        "UPI/DR/600000000001/MIRA FLOWE/NWBK/mira@nw/upi",
        -450,
        "600000000001",
    ),
    (
        "2026-11-09",
        "UPI/DR/600000000002/QUILL PAPE/NWBK/quill@nw/upi",
        -1200,
        "600000000002",
    ),
    (
        "2026-11-28",
        "NEFT-AB00001-LUMEN SYSTEMS PAY",
        90_000,
        "600000000003",
    ),
];

/// The same two payments as the app has them, one more no statement has, and two after the
/// statement ends.
const APP: [Line; 5] = [
    (
        "2026-11-03",
        "Paid to Mira Flower Stall",
        -450,
        "600000000001",
    ),
    (
        "2026-11-09",
        "Paid to Quill Paper Company",
        -1200,
        "600000000002",
    ),
    ("2026-11-15", "Paid to Tarun Velk", -60, "600000000015"),
    ("2026-12-02", "Paid to Orla Fenwick", -300, "600000000020"),
    (
        "2026-12-05",
        "Received from Asha Menon",
        500,
        "600000000021",
    ),
];

fn bank(from: &str, to: &str, lines: &[Line]) -> String {
    answer(vec![section(
        "Harbour Bank",
        "savings",
        HARBOUR,
        from,
        to,
        lines,
    )])
}

fn november() -> String {
    bank("2026-11-01", "2026-11-30", &BANK)
}

fn app(lines: &[Line]) -> String {
    exported(vec![label(Some("XXXXXX7788"), lines)])
}

/// Accepts the one account asked about, as a bank account of this name.
fn accept_as(w: &World, name: &str, kind: &str) {
    let id = w.stops()[0]["id"].clone();
    let stop = w.query("stop", json!({ "id": id }));
    let account = json!({"id": stop["accounts"][0]["id"], "name": name, "kind": kind});
    w.act("accept_account", json!({"id": id, "accounts": [account]}));
}

/// Adds a file, answering for its account where asked.
fn give(w: &World, file: &str, content: &str) {
    w.add(file, content);
    if !w.stops().is_empty() {
        accept_as(w, "Harbour Bank", "bank");
    }
}

fn detail(w: &World, row: &Value) -> Value {
    w.query("transaction", json!({ "id": row["id"] }))
}

/// Everything said of every transaction, without ids and file names.
fn book(w: &World) -> Vec<Value> {
    w.rows()
        .iter()
        .map(|row| {
            let all = detail(w, row);
            let mut printed: Vec<&str> = all["printed"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["text"].as_str().unwrap())
                .collect();
            printed.sort_unstable();
            json!({
                "date": row["date"], "time": all["time"], "name": row["face"]["name"],
                "way": row["way"], "amount": row["amount"], "account": row["account"],
                "category": row["category"], "told": all["told"], "printed": printed,
            })
        })
        .collect()
}

fn names(w: &World) -> Vec<String> {
    let rows = w.rows();
    rows.iter()
        .map(|r| r["face"]["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_export_and_a_statement_make_the_same_book_in_either_order() {
    let books = [true, false].map(|app_first| {
        let w = World::new();
        let (first, second) = (("app.pdf", app(&APP)), ("nov.pdf", november()));
        let (first, second) = if app_first {
            (first, second)
        } else {
            (second, first)
        };
        give(&w, first.0, &first.1);
        give(&w, second.0, &second.1);
        assert_eq!(w.stops(), Vec::<Value>::new());
        assert_eq!(
            names(&w),
            [
                "Asha Menon",
                "Orla Fenwick",
                "Lumen Systems Pay",
                "Tarun Velk",
                "Quill Paper Company",
                "Mira Flower Stall",
            ],
            "app first: {app_first}"
        );
        assert_eq!(w.list(json!({}))["count"], 6);
        book(&w)
    });
    assert_eq!(books[0], books[1]);
    let told: Vec<&str> = books[0]
        .iter()
        .map(|r| r["told"].as_str().unwrap())
        .collect();
    // Two after the statement, then one it does not list, and three it does.
    assert_eq!(
        told,
        [
            "app_so_far",
            "app_so_far",
            "statement",
            "app_alone",
            "statement",
            "statement"
        ]
    );
}

#[test]
fn an_account_only_the_app_tells_of_is_listed_and_its_months_stay_open() {
    let w = World::new();
    give(&w, "app.pdf", &app(&APP));
    assert_eq!(w.overview()["accounts"][0]["name"], "Harbour Bank");
    assert_eq!(w.rows().len(), 5);
    let month = w.month("2026-11");
    assert_eq!(month["total"]["spent"], 171_000);
    assert_eq!(month["months"][0]["state"], "partly");
    // What asks of an account with nothing covered answers.
    let id = w.overview()["accounts"][0]["id"].clone();
    w.query("account", json!({ "id": id }));
    w.query("balances", json!({}));
    w.query("analysis", json!({}));
    let statement = &w.holdings()["statements"][0];
    assert_eq!(statement["about"], "PhonePe payments");
    assert_eq!(statement["from"], "2026-11-03");
    assert_eq!(statement["to"], "2026-12-05");
    assert_eq!(
        (&statement["transactions"], &statement["added"]),
        (&json!(5), &json!(5))
    );
}

#[test]
fn ids_categories_and_notes_survive_files_taken_out_and_added_again() {
    let w = World::new();
    give(&w, "app.pdf", &app(&APP));
    let mira = w.row("mira flower")["id"].clone();
    w.act(
        "categorise",
        json!({"ids": [mira], "category": "shopping", "payee": false}),
    );
    w.act("note", json!({"id": mira, "text": "for the door"}));
    give(&w, "nov.pdf", &november());
    let same = |w: &World| {
        let row = w.row("");
        assert_eq!(w.rows().len(), 6, "{:?} {row}", names(w));
        let mira_now = w
            .rows()
            .into_iter()
            .find(|r| r["id"] == mira)
            .expect("the same id");
        assert_eq!(mira_now["category"], "shopping");
        assert_eq!(detail(w, &mira_now)["note"], "for the door");
    };
    same(&w);
    let file = |w: &World, name: &str| {
        let all = w.holdings()["statements"].clone();
        let found = all.as_array().unwrap().iter().find(|s| s["file"] == name);
        found.expect("the file")["id"].clone()
    };
    for (first, second) in [("app.pdf", "nov.pdf"), ("nov.pdf", "app.pdf")] {
        for name in [first, second] {
            w.act("statement_remove", json!({"id": file(&w, name)}));
        }
        assert_eq!(w.rows(), Vec::<Value>::new());
        for name in [second, first] {
            let content = if name == "app.pdf" {
                app(&APP)
            } else {
                november()
            };
            give(&w, name, &content);
        }
        same(&w);
    }
    // One alone, and undone.
    let removed = w.act("statement_remove", json!({"id": file(&w, "nov.pdf")}));
    assert_eq!(w.rows().len(), 5);
    w.undo(&removed).unwrap();
    same(&w);
}

#[test]
fn a_later_export_adds_only_what_is_new() {
    let w = World::new();
    give(&w, "app.pdf", &app(&APP));
    let mut longer = APP.to_vec();
    longer.push(("2026-12-09", "Paid to Corner Bakery", -90, "600000000030"));
    w.add("app-later.pdf", &app(&longer));
    assert_eq!(w.stops(), Vec::<Value>::new(), "the label is known");
    assert_eq!(w.rows().len(), 6);
    let later = w.holdings()["statements"].clone();
    let later = later
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["file"] == "app-later.pdf");
    let later = later.unwrap();
    assert_eq!(
        (&later["transactions"], &later["added"]),
        (&json!(6), &json!(1))
    );
}

#[test]
fn differing_references_are_two_payments_and_a_missing_one_pairs_by_amount() {
    let w = World::new();
    give(&w, "nov.pdf", &november());
    give(
        &w,
        "app.pdf",
        &app(&[
            ("2026-11-03", "Paid to Other Stall", -450, "999999999999"),
            ("2026-11-10", "Paid to Quill Paper Company", -1200, ""),
            ("2026-11-26", "Received from Two Days Out", 90_000, ""),
        ]),
    );
    // Each of the three is a row of its own but Quill's, a day apart.
    assert_eq!(w.rows().len(), 5);
    assert_eq!(w.row("quill paper company")["date"], "2026-11-09");
}

#[test]
fn a_label_is_told_by_the_pairs_its_rows_make_and_asked_where_it_cannot_be() {
    let w = World::new();
    give(&w, "nov.pdf", &november());
    w.add(
        "app.pdf",
        &exported(vec![label(Some("HARBOUR R"), &APP[..2])]),
    );
    assert_eq!(w.stops(), Vec::<Value>::new(), "both rows pair");
    assert_eq!(w.rows().len(), 3);

    w.add(
        "other.pdf",
        &exported(vec![label(
            Some("CEDAR C"),
            &[("2026-12-03", "Paid to Comb And Co", -75, "600000000040")],
        )]),
    );
    let id = w.stops()[0]["id"].clone();
    let stop = w.query("stop", json!({ "id": id }));
    assert_eq!(stop["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(stop["accounts"][0]["app"], "CEDAR C");
    assert_eq!(stop["accounts"][0]["name"], "CEDAR C");
    // Any kind may be chosen for an account already here.
    let same = w.overview()["accounts"][0]["id"].clone();
    let account =
        json!({"id": stop["accounts"][0]["id"], "name": "", "kind": "card", "same": same});
    w.act("accept_account", json!({"id": id, "accounts": [account]}));
    assert_eq!(w.rows().len(), 4);
    w.add(
        "next.pdf",
        &exported(vec![label(
            Some("CEDAR C"),
            &[("2026-12-08", "Paid to Comb And Co", -80, "600000000041")],
        )]),
    );
    assert_eq!(w.stops(), Vec::<Value>::new(), "the label belongs to it");
    assert_eq!(w.rows().len(), 5);
}

#[test]
fn a_day_keeps_the_statements_order_whichever_file_came_first() {
    let lines: [Line; 3] = [
        ("2026-11-05", "POS 412345/FIRST SHOP", -100, "700000000001"),
        ("2026-11-05", "POS 412345/SECOND SHOP", -200, "700000000002"),
        ("2026-11-05", "POS 412345/THIRD SHOP", -300, "700000000003"),
    ];
    let statement = answer(vec![printed(
        section(
            "Harbour Bank",
            "savings",
            HARBOUR,
            "2026-11-01",
            "2026-11-30",
            &lines,
        ),
        Some(1000),
        Some(400),
        &[900, 700, 400],
    )]);
    // The app knows only the last of them, and one of its own without a time.
    let export = app(&[
        ("2026-11-05", "Paid to Fourth Shop", -40, "700000000004"),
        ("2026-11-05", "Paid to Third Shop", -300, "700000000003"),
    ]);
    for app_first in [true, false] {
        let w = World::new();
        if app_first {
            give(&w, "app.pdf", &export);
            give(&w, "nov.pdf", &statement);
        } else {
            give(&w, "nov.pdf", &statement);
            give(&w, "app.pdf", &export);
        }
        let amounts: Vec<i64> = w
            .rows()
            .iter()
            .map(|r| r["amount"].as_i64().unwrap())
            .collect();
        assert_eq!(
            amounts,
            [4000, 30_000, 20_000, 10_000],
            "app first: {app_first}"
        );
    }
}

/// Files counted before their rows were transactions, as the database then was.
#[test]
fn files_already_here_are_counted_once_and_a_removed_one_stays_out() {
    let mut w = World::new();
    give(&w, "nov.pdf", &november());
    w.add("app.pdf", &app(&APP));
    w.add(
        "gone.pdf",
        &exported(vec![label(Some("XXXXXX7788"), &[APP[2]])]),
    );
    let odd = ("2026-12-11", "Paid to Comb And Co", -75, "600000000050");
    w.add("odd.pdf", &exported(vec![label(Some("CEDAR C"), &[odd])]));
    accept_as(&w, "Cedar", "bank");
    let gone = w.holdings()["statements"].clone();
    let gone = gone
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["file"] == "gone.pdf");
    let removed = w.act("statement_remove", json!({"id": gone.unwrap()["id"]}));
    w.as_before_app_payments();
    w.restart();
    w.settle();
    // The label with digits is told; the other one asks.
    assert_eq!(w.stops().len(), 1);
    assert_eq!(w.stops()[0]["kind"], "account");
    assert_eq!(w.rows().len(), 6);
    accept_as(&w, "Cedar", "bank");
    assert_eq!(w.rows().len(), 7);
    assert_eq!(w.holdings()["statements"].as_array().unwrap().len(), 3);
    w.restart();
    w.settle();
    assert_eq!(w.rows().len(), 7);
    assert_eq!(w.stops(), Vec::<Value>::new());
    // A removal made before then can still be undone, and its payment counts once.
    w.undo(&removed).unwrap();
    assert_eq!(w.rows().len(), 7);
    assert_eq!(w.holdings()["statements"].as_array().unwrap().len(), 4);
}

#[test]
fn a_statement_printed_newest_first_is_listed_in_the_order_things_happened() {
    let lines: [Line; 2] = [
        ("2026-11-05", "POS 412345/SECOND SHOP", -200, "700000000002"),
        ("2026-11-05", "POS 412345/FIRST SHOP", -100, "700000000001"),
    ];
    let statement = answer(vec![printed(
        section(
            "Harbour Bank",
            "savings",
            HARBOUR,
            "2026-11-01",
            "2026-11-30",
            &lines,
        ),
        Some(1000),
        Some(700),
        &[700, 900],
    )]);
    let w = World::new();
    give(&w, "nov.pdf", &statement);
    let amounts: Vec<i64> = w
        .rows()
        .iter()
        .map(|r| r["amount"].as_i64().unwrap())
        .collect();
    assert_eq!(amounts, [20_000, 10_000]);
}

/// The three payments the statement has, as the app has them, and two after it ends.
const SHARED: [Line; 5] = [
    APP[0],
    APP[1],
    (
        "2026-11-28",
        "Received from Lumen Systems",
        90_000,
        "600000000003",
    ),
    APP[3],
    APP[4],
];

/// November's statement with one more payment the app does not have.
fn fuller() -> String {
    let zorba = (
        "2026-11-29",
        "POS 412345/ZORBA TRADERS",
        -50,
        "600000000004",
    );
    bank(
        "2026-11-01",
        "2026-11-30",
        &[BANK[0], BANK[1], BANK[2], zorba],
    )
}

/// Adds an export under a label with no digits, and accepts it under this name and kind.
fn export_as(w: &World, file: &str, mask: &str, name: &str, kind: &str, lines: &[Line]) {
    w.add(file, &exported(vec![label(Some(mask), lines)]));
    accept_as(w, name, kind);
}

/// Each account as the overview lists it: name and kind.
fn accounts(w: &World) -> Vec<(String, String)> {
    let all = w.overview()["accounts"].clone();
    let text = |a: &Value, key: &str| a[key].as_str().unwrap().to_string();
    let all = all.as_array().unwrap().iter();
    all.map(|a| (text(a, "name"), text(a, "kind"))).collect()
}

fn one(name: &str, kind: &str) -> Vec<(String, String)> {
    vec![(name.to_string(), kind.to_string())]
}

fn statement_id(w: &World, file: &str) -> Value {
    let all = w.holdings()["statements"].clone();
    let found = all.as_array().unwrap().iter().find(|s| s["file"] == file);
    found.expect("the file")["id"].clone()
}

#[test]
fn a_statement_takes_the_account_only_the_app_told_of_where_their_rows_pair() {
    let w = World::new();
    export_as(&w, "app.pdf", "HARBOUR R", "HARBOUR R", "bank", &SHARED);
    w.add("nov.pdf", &fuller());
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.rows().len(), 6);
    // The name was only suggested, so the statement's takes its place.
    assert_eq!(accounts(&w), one("Harbour Bank", "bank"));
    let mira = w.row("mira flower");
    assert_eq!(detail(&w, &mira)["account"], "Harbour Bank, ending 7788");

    let removed = w.act(
        "statement_remove",
        json!({"id": statement_id(&w, "nov.pdf")}),
    );
    assert_eq!(w.rows().len(), 5);
    assert_eq!(accounts(&w), one("Harbour Bank", "bank"));
    w.undo(&removed).unwrap();
    assert_eq!(w.rows().len(), 6);
    w.act(
        "statement_remove",
        json!({"id": statement_id(&w, "nov.pdf")}),
    );
    w.add("nov.pdf", &fuller());
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.rows().len(), 6);
    assert_eq!(w.row("mira flower")["id"], mira["id"]);

    // Undoing the counting leaves the payments where they are, and it can come again.
    let entry = w.entry("Statement counted");
    w.call("undo", json!({"undo": entry["undo"]})).unwrap();
    assert_eq!(w.rows().len(), 5);
    w.add("nov.pdf", &fuller());
    assert_eq!((w.stops().len(), w.rows().len()), (0, 6));
}

#[test]
fn a_card_statement_takes_an_account_the_user_had_called_a_bank_account() {
    let w = World::new();
    export_as(&w, "app.pdf", "CEDAR C", "Daily", "bank", &APP[..2]);
    w.add(
        "card.pdf",
        &answer(vec![section(
            "Cedar",
            "credit_card",
            "4000XXXXXXXX3309",
            "2026-11-01",
            "2026-11-30",
            &BANK[..2],
        )]),
    );
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.rows().len(), 2);
    assert_eq!(accounts(&w), one("Daily", "card"));
}

#[test]
fn of_two_labels_a_statement_takes_the_one_its_rows_pair_with() {
    let w = World::new();
    export_as(&w, "app.pdf", "HARBOUR R", "First", "bank", &SHARED);
    let other = [("2026-11-04", "Paid to Comb And Co", -75, "600000000040")];
    export_as(&w, "other.pdf", "CEDAR C", "Second", "bank", &other);
    w.add("nov.pdf", &november());
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.rows().len(), 6);
    assert_eq!(w.row("mira flower")["account"], "First");
    assert_eq!(w.row("comb and co")["account"], "Second");
}

/// One of the app's three payments of November is on the statement: not enough to tell.
const FEW: [Line; 3] = [
    (
        "2026-11-03",
        "Paid to Mira Flower Stall",
        -450,
        "600000000001",
    ),
    ("2026-11-12", "Paid to Comb And Co", -75, "600000000040"),
    ("2026-11-14", "Paid to Corner Bakery", -90, "600000000041"),
];

#[test]
fn where_the_rows_do_not_tell_it_asks_and_a_new_account_is_another_one() {
    let w = World::new();
    export_as(&w, "app.pdf", "HARBOUR R", "HARBOUR R", "bank", &FEW);
    w.add("nov.pdf", &november());
    assert_eq!(w.stops()[0]["kind"], "account");
    w.accept();
    assert_eq!(
        accounts(&w),
        [
            ("HARBOUR R".to_string(), "bank".to_string()),
            ("Harbour Bank".to_string(), "bank".to_string())
        ]
    );
    // Three of the app's and the statement's own three.
    assert_eq!(w.rows().len(), 6);
}

#[test]
fn an_account_only_the_app_told_of_may_be_chosen_whatever_its_kind() {
    let w = World::new();
    export_as(&w, "app.pdf", "CEDAR C", "Daily", "bank", &FEW);
    w.add(
        "card.pdf",
        &answer(vec![section(
            "Cedar",
            "credit_card",
            "4000XXXXXXXX3309",
            "2026-11-01",
            "2026-11-30",
            &BANK,
        )]),
    );
    let id = w.stops()[0]["id"].clone();
    let stop = w.query("stop", json!({ "id": id }));
    let same = w.overview()["accounts"][0]["id"].clone();
    let account =
        json!({"id": stop["accounts"][0]["id"], "name": "", "kind": "card", "same": same});
    w.act("accept_account", json!({"id": id, "accounts": [account]}));
    assert_eq!(accounts(&w), one("Daily", "card"));
    assert_eq!(w.rows().len(), 5);
}

#[test]
fn one_reference_may_stand_some_days_apart_and_an_amount_alone_may_not() {
    let w = World::new();
    give(&w, "nov.pdf", &november());
    give(
        &w,
        "app.pdf",
        &app(&[
            (
                "2026-11-06",
                "Paid to Mira Flower Stall",
                -450,
                "600000000001",
            ),
            ("2026-11-11", "Paid to Quill Paper Company", -1200, ""),
        ]),
    );
    // Three days on is still Mira's, two days on without a reference is not Quill's.
    assert_eq!(w.rows().len(), 4);
    assert_eq!(w.row("mira flower")["date"], "2026-11-03");
}
