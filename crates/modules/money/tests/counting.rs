//! A statement counts, or stops and waits; the same transaction counts once.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;

use std::os::unix::fs::PermissionsExt;

use common::{Line, World, answer, exported, harbour, label, section};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

const NOVEMBER: [Line; 3] = [
    (
        "2026-11-03",
        "POS 412345/ZORBA TRADERS",
        -450,
        "600000000001",
    ),
    (
        "2026-11-09",
        "POS 412345/QUILL PAPER CO",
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

fn november() -> String {
    harbour("2026-11-01", "2026-11-30", &NOVEMBER)
}

#[test]
fn the_first_statement_stops_for_its_account_and_then_counts() {
    let w = World::new();
    w.add("harbour-nov.pdf", &november());
    let stops = w.stops();
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0]["kind"], "account");
    assert_eq!(stops[0]["title"], "A new account: ending 7788");
    assert_eq!(stops[0]["detail"], "harbour-nov.pdf, 1 to 30 November 2026");
    assert_eq!(w.overview()["empty"], true);

    let stop = w.query("stop", json!({"id": stops[0]["id"]}));
    assert_eq!(stop["accounts"][0]["name"], "Harbour Bank");
    assert_eq!(stop["accounts"][0]["ending"], "7788");
    assert_eq!(stop["transactions"], 3);

    w.accept();
    assert_eq!(w.stops(), Vec::<Value>::new());
    let month = w.month("2026-11");
    assert_eq!(month["total"]["spent"], 165_000);
    assert_eq!(month["total"]["moneyIn"], 9_000_000);
    assert_eq!(month["months"][0]["state"], "open");
    assert_eq!(w.rows().len(), 3);
}

#[test]
fn a_statement_of_a_known_account_counts_by_itself_and_activity_can_take_it_out() {
    let mut w = World::new();
    w.first(
        "oct.pdf",
        &harbour(
            "2026-10-01",
            "2026-10-31",
            &[(
                "2026-10-05",
                "POS 412345/ZORBA TRADERS",
                -100,
                "500000000001",
            )],
        ),
    );
    w.add("nov.pdf", &november());
    assert_eq!(w.stops(), Vec::<Value>::new());
    let entry = w.entry("Statement counted");
    assert_eq!(entry["detail"], "Harbour Bank, 1 to 30 November 2026");
    assert_eq!(entry["module"], "money");

    w.restart();
    let undo = json!({"undo": w.entry("Statement counted")["undo"]});
    w.call("undo", undo).unwrap();
    assert_eq!(w.list(json!({}))["count"], 1);
    // The file may be added again once it was taken out.
    w.add("nov.pdf", &november());
    assert_eq!(w.list(json!({}))["count"], 4);
}

#[test]
fn the_very_same_file_is_refused() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let refused = w.send("copy of nov.pdf", &november()).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
    assert_eq!(
        refused.message,
        "That file was already added, on 26 December."
    );
    assert_eq!(w.list(json!({}))["count"], 3);
}

#[test]
fn a_transaction_in_two_statements_counts_once_and_keeps_both_texts() {
    let w = World::new();
    w.first("nov.pdf", &november());
    w.add(
        "overlap.pdf",
        &harbour(
            "2026-11-09",
            "2026-12-09",
            &[
                (
                    "2026-11-09",
                    "POS 412345/QUILL PAPER CO/LONGER TEXT",
                    -1200,
                    "600000000002",
                ),
                (
                    "2026-12-02",
                    "POS 412345/ZORBA TRADERS",
                    -450,
                    "600000000009",
                ),
            ],
        ),
    );
    assert_eq!(w.list(json!({}))["count"], 4);
    let row = w.row("QUILL");
    let one = w.query("transaction", json!({"id": row["id"]}));
    let printed: Vec<_> = one["printed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["from"].clone())
        .collect();
    assert_eq!(printed, ["overlap.pdf", "nov.pdf"]);
    let statements = w.holdings()["statements"].clone();
    assert_eq!(statements[0]["file"], "overlap.pdf");
    assert_eq!(statements[0]["transactions"], 2);
    assert_eq!(statements[0]["added"], 1);
}

#[test]
fn two_look_alikes_on_one_statement_stay_two() {
    let w = World::new();
    let twice: [Line; 2] = [
        ("2026-11-03", "POS 412345/ZORBA TRADERS", -50, ""),
        ("2026-11-03", "POS 412345/ZORBA TRADERS", -50, ""),
    ];
    w.first("a.pdf", &harbour("2026-11-01", "2026-11-15", &twice));
    assert_eq!(w.month("2026-11")["total"]["spent"], 10_000);
    // The same two again, with a third: one is new.
    let thrice = [twice[0], twice[0], twice[0]];
    w.add("b.pdf", &harbour("2026-11-01", "2026-11-20", &thrice));
    assert_eq!(w.month("2026-11")["total"]["spent"], 15_000);
}

/// A payment on a bank holiday, under its own day in one file and the next working day in another.
#[test]
fn a_payment_moved_over_holidays_counts_once_where_more_than_the_balance_says_so() {
    let own = "UPI/ZORBA TRADERS/IBL0123456789abcdef";
    let file = |day: &str, text: &str, reference: &str, balance: Option<i64>| {
        let line: [Line; 1] = [(day, text, -50, reference)];
        let mut one = section(
            "Harbour Bank",
            "savings",
            "XXXXXXXX7788",
            "2026-11-01",
            "2026-11-20",
            &line,
        );
        one["transactions"][0]["balance_paise"] = json!(balance);
        answer(vec![one])
    };
    let spent = |first: String, second: String| {
        let w = World::new();
        w.first("a.pdf", &first);
        w.add("b.pdf", &second);
        w.month("2026-11")["total"]["spent"].as_i64().unwrap()
    };
    let (sat, mon, fri) = ("2026-11-07", "2026-11-09", "2026-11-13");
    let known = "111111111111";
    // The same reference, or the same balance and text.
    assert_eq!(
        spent(file(sat, own, known, None), file(mon, "UPI", known, None)),
        5_000
    );
    assert_eq!(
        spent(file(sat, own, "", Some(900)), file(mon, own, "", Some(900))),
        5_000
    );
    // A cash machine's text comes again word for word, and after a deposit so does the balance.
    let machine = "ATM WDL DEMOTOWN MAIN ROAD S1AC0042";
    assert_eq!(
        spent(
            file(sat, machine, "", Some(900)),
            file(mon, machine, "", Some(900))
        ),
        10_000
    );
    // The balance alone can come round again; the text alone says nothing; and it is no holiday.
    let other = "UPI/ZORBA TRADERS/PTM99zz88yy77xx66ww";
    for second in [
        file(mon, other, "", Some(900)),
        file(mon, own, "", None),
        file(mon, own, "", Some(800)),
        file(fri, own, "", Some(900)),
    ] {
        assert_eq!(spent(file(sat, own, "", Some(900)), second), 10_000);
    }
}

#[test]
fn a_different_reference_is_a_different_payment_however_alike() {
    let w = World::new();
    w.first(
        "a.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-15",
            &[(
                "2026-11-03",
                "POS 412345/ZORBA TRADERS",
                -50,
                "111111111111",
            )],
        ),
    );
    w.add(
        "b.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-20",
            &[(
                "2026-11-03",
                "POS 412345/ZORBA TRADERS",
                -50,
                "222222222222",
            )],
        ),
    );
    assert_eq!(w.month("2026-11")["total"]["spent"], 10_000);
}

#[test]
fn a_payment_app_gives_a_name_whichever_file_comes_first() {
    for app_first in [true, false] {
        let w = World::new();
        let app = exported(vec![label(
            Some("XXXXXX7788"),
            &[
                (
                    "2026-11-03",
                    "Paid to Mira Flower Stall",
                    -450,
                    "600000000001",
                ),
                ("2026-11-20", "Paid to Nobody Here", -77, "600000000077"),
            ],
        )]);
        if app_first {
            w.first("app.pdf", &app);
            w.add("nov.pdf", &november());
        } else {
            w.first("nov.pdf", &november());
            w.add("app.pdf", &app);
        }
        assert_eq!(w.stops(), Vec::<Value>::new());
        // The one no statement has counts too.
        assert_eq!(w.list(json!({}))["count"], 4);
        assert_eq!(w.row("mira flower")["amount"], 45_000);
        assert_eq!(w.row("nobody here")["amount"], 7700);
        let statements = w.holdings()["statements"].clone();
        let app = statements
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["about"] == "PhonePe payments")
            .unwrap();
        assert_eq!(
            (&app["transactions"], &app["added"]),
            (&json!(2), &json!(1))
        );
    }
}

#[test]
fn a_payment_apps_row_pairs_by_reference_and_the_same_amount_a_day_apart_at_most() {
    let w = World::new();
    w.first("nov.pdf", &november());
    w.add(
        "app.pdf",
        &exported(vec![label(
            Some("XXXXXX7788"),
            &[
                ("2026-11-03", "Paid to Wrong Amount", -451, "600000000001"),
                ("2026-11-11", "Paid to Two Days Out", -1200, ""),
                (
                    "2026-11-27",
                    "Received from Day Before Depot",
                    90_000,
                    "600000000003",
                ),
            ],
        )]),
    );
    let names: Vec<String> = w
        .rows()
        .iter()
        .map(|r| r["face"]["name"].as_str().unwrap().to_lowercase())
        .collect();
    // The first two are payments of their own, the third is the statement's.
    assert_eq!(
        names,
        [
            "day before depot",
            "two days out",
            "quill paper co",
            "wrong amount",
            "zorba traders"
        ]
    );
}

#[test]
fn a_locked_file_waits_for_its_password_and_may_keep_it() {
    let w = World::new();
    w.add("locked.pdf", &format!("LOCKED tulip\n{}", november()));
    let stop = w.stops()[0].clone();
    assert_eq!(stop["kind"], "password");
    assert_eq!(stop["title"], "A statement needs a password");
    assert_eq!(w.query("stop", json!({"id": stop["id"]}))["wrong"], false);

    w.act(
        "password",
        json!({"id": stop["id"], "password": "rose", "keep": false}),
    );
    w.settle();
    assert_eq!(w.query("stop", json!({"id": stop["id"]}))["wrong"], true);
    w.act(
        "password",
        json!({"id": stop["id"], "password": "tulip", "keep": true}),
    );
    w.settle();
    // Unlocked, it still stops for its account.
    assert_eq!(w.stops()[0]["kind"], "account");
    w.accept();
    assert_eq!(w.list(json!({}))["count"], 3);
    let passwords = w.holdings()["passwords"].clone();
    assert_eq!(passwords.as_array().unwrap().len(), 1);
    assert_eq!(passwords[0]["opened"], "locked.pdf");

    // A later file opens with it, with nothing to do.
    w.add(
        "next.pdf",
        &format!(
            "LOCKED tulip\n{}",
            harbour(
                "2026-12-01",
                "2026-12-05",
                &[(
                    "2026-12-02",
                    "POS 412345/ZORBA TRADERS",
                    -10,
                    "700000000001"
                ),]
            )
        ),
    );
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.list(json!({}))["count"], 4);
}

#[test]
fn no_password_is_in_any_answer_entry_or_database() {
    let w = World::new();
    w.add(
        "locked.pdf",
        &format!("LOCKED violet-secret\n{}", november()),
    );
    let id = w.stops()[0]["id"].clone();
    w.act(
        "password",
        json!({"id": id, "password": "violet-secret", "keep": true}),
    );
    w.settle();
    let said = format!("{}{}{:?}", w.holdings(), w.overview(), w.activity());
    assert!(!said.contains("violet-secret"));
    for file in ["money.db", "money.db-wal"] {
        let bytes = std::fs::read(w.data().join(file)).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&bytes).contains("violet-secret"),
            "{file}"
        );
    }
    let mode = std::fs::metadata(w.data().join("passwords.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn figures_that_do_not_add_up_stop_it() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let mut bad = section(
        "Harbour Bank",
        "savings",
        "7788",
        "2026-12-01",
        "2026-12-10",
        &[(
            "2026-12-02",
            "POS 412345/ZORBA TRADERS",
            -500,
            "800000000001",
        )],
    );
    bad["summary"] = json!({"total_debit_paise": 62_000});
    bad["checks"] = json!([{"name": "summary_totals", "outcome": "failed"}]);
    w.add("bad.pdf", &answer(vec![bad]));
    let stop = w.stops()[0].clone();
    assert_eq!(stop["kind"], "figures");
    let seen = w.query("stop", json!({"id": stop["id"]}));
    assert_eq!(seen["checks"][0]["name"], "Money out");
    assert_eq!(seen["checks"][0]["printed"], 62_000);
    assert_eq!(seen["checks"][0]["read"], 50_000);
    assert_eq!(seen["sample"][0]["amount"], 50_000);
    assert_eq!(w.list(json!({}))["count"], 3);

    let counted = w.act("count_anyway", json!({"id": stop["id"]}));
    assert_eq!(w.list(json!({}))["count"], 4);
    w.undo(&counted).unwrap();
    assert_eq!(w.list(json!({}))["count"], 3);
    let left = w.act("leave_out", json!({"id": stop["id"]}));
    assert_eq!(w.stops(), Vec::<Value>::new());
    w.undo(&left).unwrap();
    assert_eq!(w.stops().len(), 1);
}

#[test]
fn nothing_to_check_against_stops_it_too() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let mut plain = section(
        "Harbour Bank",
        "savings",
        "7788",
        "2026-12-01",
        "2026-12-10",
        &[("2026-12-02", "POS 412345/ZORBA TRADERS", -5, "")],
    );
    plain["checks"] = json!([{"name": "balance_chain", "outcome": "skipped"}]);
    w.add("plain.csv", &answer(vec![plain]));
    let seen = w.query("stop", json!({"id": w.stops()[0]["id"]}));
    assert_eq!(seen["checks"][0]["name"], "Nothing to check it against");
}

#[test]
fn an_account_can_be_said_to_be_one_already_here() {
    let w = World::new();
    w.first("nov.pdf", &november());
    w.add(
        "renumbered.pdf",
        &answer(vec![section(
            "Harbour Bank",
            "savings",
            "XXXX9911",
            "2026-12-01",
            "2026-12-10",
            &[("2026-12-02", "POS 412345/ZORBA TRADERS", -5, "")],
        )]),
    );
    let stop = w.stops()[0].clone();
    assert_eq!(stop["title"], "A new account: ending 9911");
    let here = w.overview()["accounts"][0]["id"].clone();
    let accept = w.act(
        "accept_account",
        json!({"id": stop["id"], "accounts": [
            {"id": "n0", "name": "", "kind": "bank", "same": here},
        ]}),
    );
    assert_eq!(w.overview()["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(w.list(json!({}))["count"], 4);
    w.undo(&accept).unwrap();
    assert_eq!(w.list(json!({}))["count"], 3);
    assert_eq!(w.stops()[0]["title"], "A new account: ending 9911");
}

#[test]
fn accepting_an_account_moves_on_every_statement_waiting_for_it() {
    let w = World::new();
    w.add("nov.pdf", &november());
    w.add(
        "dec.pdf",
        &harbour(
            "2026-12-01",
            "2026-12-10",
            &[("2026-12-02", "POS 412345/ZORBA TRADERS", -5, "")],
        ),
    );
    assert_eq!(w.stops().len(), 2);
    w.accept();
    assert_eq!(w.stops(), Vec::<Value>::new());
    assert_eq!(w.list(json!({}))["count"], 4);
}

#[test]
fn a_file_that_is_no_statement_is_listed_until_dismissed() {
    let w = World::new();
    w.send("photo.pdf", r#"{"version":2,"outcome":"unsupported"}"#)
        .unwrap();
    w.send("letter.pdf", r#"{"version":2,"outcome":"no_table"}"#)
        .unwrap();
    w.send("nov.pdf", &november()).unwrap();
    w.settle();
    let failed = w.overview()["reading"]["failed"].clone();
    assert_eq!(failed[0]["file"], "photo.pdf");
    assert_eq!(
        failed[1]["reason"],
        "No list of transactions was found in it."
    );
    assert_eq!(
        w.stops()[0]["kind"],
        "account",
        "the next file was not held up"
    );
    w.act("leave_out", json!({"id": failed[0]["id"]}));
    assert_eq!(
        w.overview()["reading"]["failed"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn a_file_the_reader_gives_up_on_says_why() {
    let w = World::new();
    let codes = [
        ("unsupported", "file_too_large", "It is larger than 20 MB."),
        (
            "unsupported",
            "too_many_pages",
            "It has more than 500 pages.",
        ),
        (
            "unsupported",
            "too_many_cells",
            "It holds far more than a statement does.",
        ),
        (
            "unsupported",
            "corrupt_file",
            "It is damaged and could not be opened.",
        ),
        (
            "no_table",
            "unreadable_dates",
            "Its dates could not be read.",
        ),
        (
            "no_table",
            "no_rows",
            "No list of transactions was found in it.",
        ),
        (
            "unsupported",
            "something_new",
            "It is not a statement that can be read. PDF, XLS, XLSX and CSV files are.",
        ),
    ];
    for (n, (outcome, code, _)) in codes.iter().enumerate() {
        let content = json!({"version": 2, "outcome": outcome,
            "diagnostics": {"stage": "open", "code": code}});
        w.send(&format!("{n}.pdf"), &content.to_string()).unwrap();
    }
    w.settle();
    let failed = w.overview()["reading"]["failed"].clone();
    let said: Vec<&str> = failed
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["reason"].as_str().unwrap())
        .collect();
    assert_eq!(said, codes.map(|c| c.2));
}

#[test]
fn removing_a_statement_can_be_taken_back() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let id = w.holdings()["statements"][0]["id"].clone();
    let note = w.act("note", json!({"id": w.row("ZORBA")["id"], "text": "tea"}));
    let removed = w.act("statement_remove", json!({ "id": id }));
    assert_eq!(w.overview()["empty"], true);
    w.undo(&removed).unwrap();
    assert_eq!(w.list(json!({}))["count"], 3);
    assert_eq!(w.row("ZORBA")["note"], true, "what was said of it holds");
    let _ = note;
}

#[test]
fn a_file_in_parts_counts_once_however_often_a_part_is_sent() {
    use base64::Engine as _;
    let w = World::new();
    let whole = november();
    let (a, b) = whole.split_at(40);
    let part = |n: u32, text: &str| {
        w.act(
            "add_file",
            json!({
                "upload": "same", "name": "nov.pdf", "part": n, "parts": 2,
                "data": base64::engine::general_purpose::STANDARD.encode(text),
            }),
        )
    };
    part(1, b);
    part(1, b);
    part(0, a);
    part(0, a);
    part(1, b);
    w.settle();
    assert_eq!(w.stops().len(), 1);
    assert!(
        w.activity().iter().all(|e| e["title"] != "Statement added"),
        "quiet"
    );
}

#[test]
fn a_file_that_names_no_bank_and_no_number_is_asked_about_each_time() {
    let w = World::new();
    w.first("nov.pdf", &november());
    let mut bare = section(
        "",
        "",
        "",
        "2026-12-01",
        "2026-12-10",
        &[("2026-12-02", "POS 412345/ZORBA TRADERS", -5, "")],
    );
    bare["account"] = json!({"issuer": null, "kind": null, "mask": null});
    w.add("export.csv", &answer(vec![bare]));
    assert_eq!(w.stops()[0]["kind"], "account", "it could be any account");
    assert_eq!(w.list(json!({}))["count"], 3);
}

#[test]
fn a_better_reader_reads_what_did_not_add_up_again_once() {
    let mut w = World::new();
    w.first("nov.pdf", &november());
    let mut bad = section(
        "Harbour Bank",
        "savings",
        "7788",
        "2026-12-01",
        "2026-12-10",
        &[(
            "2026-12-02",
            "POS 412345/ZORBA TRADERS",
            -500,
            "800000000001",
        )],
    );
    bad["checks"] = json!([{"name": "summary_totals", "outcome": "failed"}]);
    w.add("bad.pdf", &answer(vec![bad]));
    assert_eq!(w.stops()[0]["kind"], "figures");
    let before = w.list(json!({}))["count"].clone();

    w.reader.mended.store(true, Ordering::SeqCst);
    *w.reader.made_of.lock().unwrap() = "a better one".into();
    w.restart();
    w.settle();
    assert_eq!(w.stops(), Vec::<serde_json::Value>::new());
    assert_eq!(w.list(json!({}))["count"], before.as_u64().unwrap() + 1);

    let reads = w.reader.reads.load(Ordering::SeqCst);
    w.restart();
    w.settle();
    assert_eq!(w.reader.reads.load(Ordering::SeqCst), reads);
}
