//! What a tester met in the browser: card rows that printed the card with the shop's name,
//! entries that did not say which file, two accounts of one name, an amount that was not found,
//! and a wrong password that was said late.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;

use common::{Line, World, answer, harbour, section};
use serde_json::{Value, json};

fn card(lines: &[Line]) -> String {
    answer(vec![section(
        "Harbour Card",
        "credit_card",
        "4000XXXXXXXX5310",
        "2026-11-01",
        "2026-11-30",
        lines,
    )])
}

#[test]
fn a_card_row_names_the_shop_and_its_refund_joins_it() {
    let w = World::new();
    w.first(
        "c.pdf",
        &card(&[
            (
                "2026-11-03",
                "POS 5310XXXXXX ZORBA LOOMS BENGALURU IN",
                -900,
                "",
            ),
            (
                "2026-11-19",
                "POS 5310XXXXXX ZORBA LOOMS REFUND BENGALURU IN",
                100,
                "",
            ),
            (
                "2026-11-20",
                "POS 4000 **** **** 5310 ZORBA LOOMS REVERSAL",
                50,
                "",
            ),
        ]),
    );
    let rows = w.rows();
    for row in &rows {
        assert_eq!(row["face"]["name"], "Zorba Looms", "{rows:?}");
        assert_eq!(row["face"]["id"], rows[0]["face"]["id"]);
    }
    w.act(
        "place",
        json!({"id": rows[0]["face"]["id"], "category": "shopping"}),
    );
    let month = w.month("2026-11");
    assert_eq!(month["categories"][0]["category"], "shopping");
    assert_eq!(month["categories"][0]["amount"], 75_000);
    assert_eq!(w.rows()[0]["way"], "refund");
}

/// No part of any detail is missing.
fn whole(w: &World) {
    for entry in w.activity() {
        let detail = entry["detail"].as_str().unwrap();
        let odd = detail.is_empty()
            || detail.starts_with([',', ':', ' '])
            || detail.ends_with([',', ':', ' '])
            || detail.contains(", ,");
        assert!(!odd, "{} | {detail:?}", entry["title"]);
    }
}

#[test]
fn every_entry_says_which_file_or_statement() {
    let w = World::new();
    w.add("photo.pdf", r#"{"version":2,"outcome":"unsupported"}"#);
    assert_eq!(
        w.entry("A file was not read")["detail"],
        "photo.pdf: It is not a statement that can be read. PDF, XLS, XLSX and CSV files are."
    );
    let id = w.overview()["reading"]["failed"][0]["id"].clone();
    w.act("leave_out", json!({ "id": id }));
    assert_eq!(w.entry("File dismissed")["detail"], "photo.pdf");
    w.add("new.pdf", &harbour("2026-12-01", "2026-12-12", &[]));
    w.act("leave_out", json!({"id": w.stops()[0]["id"]}));
    assert_eq!(
        w.entry("Statement left out")["detail"],
        "Harbour Bank, 1 to 12 December 2026"
    );
    let mut nameless: Value =
        serde_json::from_str(&harbour("2026-12-01", "2026-12-10", &[])).unwrap();
    nameless["statements"][0]["account"] = json!({});
    w.add("export.csv", &nameless.to_string());
    w.act("leave_out", json!({"id": w.stops()[0]["id"]}));
    assert_eq!(
        w.entry("Statement left out")["detail"],
        "export.csv, 1 to 10 December 2026"
    );
    w.add("locked.pdf", "LOCKED x\n{}");
    w.act(
        "password",
        json!({"id": w.stops()[0]["id"], "password": "y", "keep": false}),
    );
    assert_eq!(w.entry("Password entered")["detail"], "For locked.pdf");
    whole(&w);
}

const TAKEN: &str = "There is an account of that name.";

fn northway(mask: &str, kind: &str) -> String {
    answer(vec![section(
        "Northway",
        kind,
        mask,
        "2026-11-01",
        "2026-11-30",
        &[],
    )])
}

#[test]
fn no_two_accounts_have_one_name_and_one_is_only_another_of_its_kind() {
    let w = World::new();
    w.first("h.pdf", &harbour("2026-11-01", "2026-11-30", &[]));
    w.add("n.pdf", &northway("XXXX2041", "savings"));
    let id = w.stops()[0]["id"].clone();
    let accept = |name: &str, kind: &str, same: Value| {
        w.try_act(
            "accept_account",
            json!({"id": id, "accounts": [{"id": "n0", "name": name, "kind": kind,
                "same": same}]}),
        )
    };
    let here = w.overview()["accounts"][0].clone();
    assert_eq!(here["kind"], "bank");
    assert_eq!(
        accept("harbour bank", "bank", Value::Null)
            .unwrap_err()
            .message,
        TAKEN
    );
    assert_eq!(
        accept("", "card", here["id"].clone()).unwrap_err().message,
        "That account is of another kind."
    );
    accept("Northway", "bank", Value::Null).unwrap();
    let north = w.overview()["accounts"][1]["id"].clone();
    let rename = |name: &str| w.try_act("rename_account", json!({"id": north, "name": name}));
    assert_eq!(rename("HARBOUR BANK").unwrap_err().message, TAKEN);
    let renamed = rename("Salary").unwrap();
    // The old name is taken since, so it cannot come back.
    w.act(
        "rename_account",
        json!({"id": here["id"], "name": "Northway"}),
    );
    let refused = w.undo(&renamed).unwrap_err();
    assert_eq!(
        refused.message,
        "Another account has that name now. Rename it first."
    );
}

#[test]
fn a_suggested_name_is_one_no_account_has() {
    let w = World::new();
    w.first("a.pdf", &northway("XXXX2041", "savings"));
    w.add("b.pdf", &northway("XXXX3052", "savings"));
    let stop = w.query("stop", json!({"id": w.stops()[0]["id"]}));
    let suggested = stop["accounts"][0]["name"].as_str().unwrap().to_string();
    assert_ne!(suggested, w.overview()["accounts"][0]["name"]);
    w.accept();
    assert_eq!(w.overview()["accounts"].as_array().unwrap().len(), 2);
}

#[test]
fn an_amount_is_found_as_it_may_be_typed() {
    let w = World::new();
    w.first(
        "h.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", "POS 412345/ZORBA TRADERS", -2050, "")],
        ),
    );
    for typed in ["2050", "2,050", "2050.00", "2,050.00", "₹2,050"] {
        assert_eq!(w.list(json!({"search": typed}))["count"], 1, "{typed}");
    }
    assert_eq!(w.list(json!({"search": "2050.50"}))["count"], 0);
}

#[test]
fn a_password_try_is_said_while_it_runs_and_as_soon_as_it_ends() {
    let w = World::new();
    w.add("locked.pdf", "LOCKED tulip\n{}");
    let id = w.stops()[0]["id"].clone();
    let stop = || w.query("stop", json!({ "id": id }));
    let type_it = |word: &str| {
        w.act(
            "password",
            json!({"id": id, "password": word, "keep": false}),
        )
    };
    assert_eq!(
        (&stop()["wrong"], &stop()["trying"]),
        (&json!(false), &json!(false))
    );
    for _ in 0..2 {
        w.reader.hold.store(true, Ordering::SeqCst);
        type_it("rose");
        assert_eq!(
            (&stop()["wrong"], &stop()["trying"]),
            (&json!(false), &json!(true))
        );
        w.reader.hold.store(false, Ordering::SeqCst);
        w.until("the try", || stop()["trying"] == false);
        assert_eq!(stop()["wrong"], true);
    }
}

#[test]
fn a_typed_password_is_tried_before_the_files_that_wait() {
    let w = World::new();
    w.add("locked.pdf", "LOCKED tulip\n{}");
    let id = w.stops()[0]["id"].clone();
    w.reader.hold.store(true, Ordering::SeqCst);
    for n in 0..3 {
        let content = harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", "POS 412345/ZORBA TRADERS", -n - 1, "")],
        );
        w.send(&format!("{n}.pdf"), &content).unwrap();
    }
    w.until("the first", || w.overview()["reading"]["now"] == "0.pdf");
    w.act(
        "password",
        json!({"id": id, "password": "rose", "keep": false}),
    );
    w.reader.hold.store(false, Ordering::SeqCst);
    w.settle();
    assert_eq!(
        *w.reader.names.lock().unwrap(),
        ["locked.pdf", "0.pdf", "locked.pdf", "1.pdf", "2.pdf"]
    );
}

/// The names suggested for the accounts of the one stop.
fn suggested(w: &World) -> Vec<String> {
    let stop = w.query("stop", json!({"id": w.stops()[0]["id"]}));
    stop["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn several_accounts_of_one_bank_can_be_accepted_as_suggested() {
    let w = World::new();
    let of = |issuer: &str, kind: &str, mask: &str| {
        section(issuer, kind, mask, "2026-11-01", "2026-11-30", &[])
    };
    w.add(
        "all.pdf",
        &answer(vec![
            of("Harbour Bank", "savings", "XXXX7788"),
            of("Harbour Bank", "loan", "XXXX1111"),
            of("Harbour Bank", "loan", "XXXX2222"),
            of("Harbour Bank", "loan", "XXXX3333"),
        ]),
    );
    assert_eq!(
        suggested(&w),
        [
            "Harbour Bank",
            "Harbour Bank Loan 1111",
            "Harbour Bank Loan 2222",
            "Harbour Bank Loan 3333",
        ]
    );
    w.accept();
    assert_eq!(w.overview()["stops"], json!([]));

    let card = |mask: &str| answer(vec![of("Harbour", "credit_card", mask)]);
    w.add("card.pdf", &card("XXXX5310"));
    assert_eq!(suggested(&w), ["Harbour Card"], "the only one");
    w.accept();
    w.add("second.pdf", &card("XXXX5311"));
    assert_eq!(suggested(&w), ["Harbour Card 5311"]);
    w.accept();
    // Two more whose numbers end alike: a number tells them apart.
    w.add(
        "two.pdf",
        &answer(vec![
            of("Harbour", "credit_card", "XXXX119999"),
            of("Harbour", "credit_card", "XXXX229999"),
        ]),
    );
    assert_eq!(suggested(&w), ["Harbour Card 9999", "Harbour Card 9999 2"]);
    w.accept();
    assert_eq!(w.stops(), Vec::<serde_json::Value>::new());
}
