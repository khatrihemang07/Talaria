//! Accounts of one bank and kind as one, and the list's pages.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::cards::{MAIN, NOV, SECOND, billed};
use common::{Line, World, answer, harbour, printed, section};
use serde_json::{Value, json};

const THIRD: &str = "XXXX1177";

/// Two cards on one bill of ₹900 and a third on a bill of ₹250, beside a bank account.
fn three_cards() -> World {
    let w = World::new();
    w.first(
        "shared.pdf",
        &answer(vec![
            billed(MAIN, NOV, (0, 900), &[]),
            billed(SECOND, NOV, (0, 900), &[]),
        ]),
    );
    w.first("own.pdf", &answer(vec![billed(THIRD, NOV, (0, 250), &[])]));
    w.first("bank.pdf", &harbour("2026-11-01", "2026-11-30", &[]));
    w
}

fn group(w: &World) -> Value {
    let groups = w.overview()["groups"].clone();
    assert_eq!(groups.as_array().unwrap().len(), 1, "{groups}");
    groups[0].clone()
}

fn id_of(w: &World, name: &str) -> Value {
    let accounts = w.overview()["accounts"].clone();
    let found = accounts.as_array().unwrap().iter();
    found
        .filter(|a| a["name"] == name)
        .map(|a| a["id"].clone())
        .next()
        .unwrap_or_else(|| panic!("no {name} in {accounts}"))
}

fn rename(w: &World, id: &Value, name: &str) -> Value {
    w.act("rename_group", json!({"id": id, "name": name}))
}

#[test]
fn a_group_forms_from_two_of_a_kind_and_owes_each_bill_once() {
    let w = three_cards();
    let group = group(&w);
    assert_eq!(group["name"], "Harbour Credit Cards");
    assert_eq!(group["kind"], "card");
    assert_eq!(group["accounts"].as_array().unwrap().len(), 3);
    assert!(group["id"].as_str().unwrap().starts_with('g'));
    let kinds: Vec<Value> = w.overview()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["kind"].clone())
        .collect();
    assert_eq!(kinds, ["bank", "card", "card", "card"]);

    let b = w.query("balances", json!({"day": "2026-11-30"}));
    let cards = &b["cards"][0];
    assert_eq!(b["cards"].as_array().unwrap().len(), 1);
    assert_eq!(cards["id"], group["id"]);
    assert_eq!(cards["group"], true);
    assert_eq!(cards["lines"].as_array().unwrap().len(), 2);
    assert_eq!(cards["balance"]["amount"], 115_000);
    assert_eq!(cards["course"][12], 115_000);
    assert_eq!(b["owed"], 115_000);
    assert_eq!(b["bank"][0]["group"], false);
}

#[test]
fn a_group_keeps_its_id_and_the_name_it_was_given() {
    let mut w = three_cards();
    let id = group(&w)["id"].clone();
    let renamed = rename(&w, &id, "Everyday cards");
    assert_eq!(group(&w)["name"], "Everyday cards");
    assert_eq!(w.entry("Group renamed")["detail"], "Everyday cards");
    w.restart();
    assert_eq!(group(&w)["id"], id);
    assert_eq!(group(&w)["name"], "Everyday cards");
    w.undo(&renamed).unwrap();
    assert_eq!(group(&w)["name"], "Harbour Credit Cards");

    rename(&w, &id, &"x".repeat(50));
    assert_eq!(group(&w)["name"], "x".repeat(40));
    rename(&w, &id, "");
    assert_eq!(group(&w)["name"], "Harbour Credit Cards");
    let refused = w.try_act("rename_group", json!({"id": id, "name": ""}));
    assert_eq!(
        refused.unwrap_err().message,
        "It has no name of yours to take off."
    );
}

#[test]
fn a_group_and_an_account_never_have_one_name() {
    let w = three_cards();
    let id = group(&w)["id"].clone();
    let refused = w.try_act("rename_group", json!({"id": id, "name": "harbour bank"}));
    assert_eq!(
        refused.unwrap_err().message,
        "There is an account of that name."
    );
    let bank = id_of(&w, "Harbour Bank");
    let refused = w.try_act(
        "rename_account",
        json!({"id": bank, "name": "harbour credit cards"}),
    );
    assert_eq!(
        refused.unwrap_err().message,
        "There is an account of that name."
    );
    // A name given up to an account cannot be taken back by undo.
    let renamed = rename(&w, &id, "Cards");
    let undone_later = rename(&w, &id, "Others");
    w.act("rename_account", json!({"id": bank, "name": "Cards"}));
    w.undo(&undone_later).unwrap_err();
    assert_eq!(group(&w)["name"], "Others");
    w.undo(&renamed).unwrap_err();
}

/// Sixty rows on each of four days of November, and a little in September.
fn many_days() -> World {
    let w = World::new();
    let dates: Vec<String> = (1..=4).map(|d| format!("2026-11-{d:02}")).collect();
    let mut lines: Vec<Line> = vec![("2026-09-07", "POS 412345/QUILL PAPER", -7, "")];
    for date in &dates {
        for _ in 0..60 {
            lines.push((date, "POS 412345/ZORBA TRADERS", -10, ""));
        }
    }
    w.first("h.pdf", &harbour("2026-09-01", "2026-11-30", &lines));
    w
}

fn dates(page: &Value) -> Vec<String> {
    let days = page["days"].as_array().unwrap().iter();
    days.map(|d| d["date"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn pages_go_both_ways_in_whole_days_and_join_without_a_gap() {
    let w = many_days();
    let first = w.list(json!({}));
    assert_eq!(dates(&first), ["2026-11-04", "2026-11-03"]);
    assert_eq!(first["prev"], Value::Null);
    let second = w.list(json!({"after": first["next"]}));
    assert_eq!(dates(&second), ["2026-11-02", "2026-11-01"]);
    assert_eq!(second["prev"], "2026-11-02");
    let last = w.list(json!({"after": second["next"]}));
    assert_eq!(dates(&last), ["2026-09-07"]);
    assert_eq!(last["next"], Value::Null);
    let back = w.list(json!({"before": last["prev"]}));
    assert_eq!(dates(&back), ["2026-11-02", "2026-11-01"]);
    assert_eq!(back["next"], "2026-11-01");
    let newest = w.list(json!({"before": back["prev"]}));
    assert_eq!(dates(&newest), ["2026-11-04", "2026-11-03"]);
    assert_eq!(newest["prev"], Value::Null);

    // A jump to October, which has nothing: what is older shows, and newer can be scrolled to.
    let jumped = w.list(json!({"after": "2026-11-01"}));
    assert_eq!(dates(&jumped), ["2026-09-07"]);
    assert_eq!(jumped["prev"], "2026-09-07");
    // Before all there is, there is still a way back up.
    let past = w.list(json!({"after": "2026-09-01"}));
    assert_eq!(dates(&past), Vec::<String>::new());
    assert_eq!(past["next"], Value::Null);
    let up = w.list(json!({"before": past["prev"]}));
    assert_eq!(dates(&up).last().unwrap(), "2026-09-07");

    assert_eq!(
        past["months"],
        json!([
            {"month": "2026-11", "count": 240, "spent": 240_000, "moneyIn": 0},
            {"month": "2026-09", "count": 1, "spent": 700, "moneyIn": 0},
        ])
    );
}

/// ₹5,000 from one savings account of Harbour Bank to another, and ₹700 spent from each.
#[test]
fn a_groups_list_has_a_move_within_it_once() {
    let w = World::new();
    let account = |mask: &str, lines: &[Line], after: &[i64]| {
        let section = section(
            "Harbour Bank",
            "savings",
            mask,
            "2026-11-01",
            "2026-11-30",
            lines,
        );
        answer(vec![printed(section, None, None, after)])
    };
    w.first(
        "one.pdf",
        &account(
            "XXXXXXXX7788",
            &[
                (
                    "2026-11-03",
                    "IMPS/DR/900000000001/OWN XX2041",
                    -5000,
                    "900000000001",
                ),
                ("2026-11-04", "POS 412345/ZORBA TRADERS", -700, "2"),
            ],
            &[5000, 4300],
        ),
    );
    w.first(
        "two.pdf",
        &account(
            "XXXXXXXX2041",
            &[
                (
                    "2026-11-03",
                    "IMPS/CR/900000000001 FROM XX7788",
                    5000,
                    "900000000001",
                ),
                ("2026-11-05", "POS 412345/QUILL PAPER", -700, "3"),
            ],
            &[6000, 5300],
        ),
    );
    let group = group(&w);
    assert_eq!(group["name"], "Harbour Accounts");
    let list = w.list(json!({"account": group["id"]}));
    assert_eq!(list["count"], 3);
    assert_eq!(
        (&list["out"], &list["moneyIn"]),
        (&json!(140_000), &json!(0))
    );
    let moved = &list["days"][2]["rows"];
    assert_eq!(moved.as_array().unwrap().len(), 1);
    assert_eq!(moved[0]["way"], "transfer");
    assert!(
        moved[0]["face"]["name"]
            .as_str()
            .unwrap()
            .starts_with("To ")
    );
    assert_eq!(moved[0]["balance"]["amount"], 500_000);
    for day in list["days"].as_array().unwrap() {
        assert_eq!((&day["balance"], &day["net"]), (&Value::Null, &Value::Null));
    }
    // Each of the two has its own side.
    let other = moved[0]["accountId"].clone();
    for id in group["accounts"].as_array().unwrap() {
        let own = w.list(json!({"account": id}));
        assert_eq!(own["count"], 2, "{other}");
    }
}

#[test]
fn home_early_in_a_month_has_the_latest_month_with_something() {
    let mut w = World::new();
    w.first(
        "dec.pdf",
        &harbour(
            "2026-12-01",
            "2026-12-31",
            &[("2026-12-03", "POS 412345/ZORBA TRADERS", -500, "1")],
        ),
    );
    let figure = |w: &World| w.call("home", Value::Null).unwrap()["figures"][0]["figure"].clone();
    w.today("2027-01-01");
    assert_eq!(figure(&w)["unit"], "spent in December");
    assert_eq!(figure(&w)["value"], "₹500");
    assert_eq!(
        figure(&w)["detail"],
        "A usual month shows after three months"
    );
    w.add(
        "jan.pdf",
        &harbour(
            "2027-01-01",
            "2027-01-01",
            &[("2027-01-01", "POS 412345/ZORBA TRADERS", -40, "2")],
        ),
    );
    assert_eq!(figure(&w)["unit"], "spent in January so far");
    assert_eq!(figure(&w)["value"], "₹40");
}

#[test]
fn a_database_from_before_starts_counting_loans_and_investments_once() {
    let mut w = World::new();
    let counts = |w: &World, id: &str| {
        let all = w.overview()["categories"].clone();
        let found = all
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .cloned();
        found.unwrap()["counts"].as_bool().unwrap()
    };
    let save = |w: &World, counts: bool| {
        w.act(
            "category_save",
            json!({"id": "loans", "new": false, "name": "Loans", "colour": "red",
                "icon": "bank", "counts": counts}),
        );
    };
    assert!(counts(&w, "loans") && counts(&w, "investments"));
    // As a database from before holds them.
    save(&w, false);
    let db = rusqlite::Connection::open(w.data().join("money.db")).unwrap();
    db.execute("DELETE FROM meta WHERE key = 'all_counted'", [])
        .unwrap();
    drop(db);
    w.restart();
    assert!(counts(&w, "loans"));
    // What the user chooses afterwards stays.
    save(&w, false);
    w.restart();
    assert!(!counts(&w, "loans"));
}

#[test]
fn undo_of_an_older_change_keeps_loans_counted() {
    let mut w = World::new();
    let save = |w: &World, name: &str| {
        w.act(
            "category_save",
            json!({"id": "loans", "new": false, "name": name, "colour": "red",
                "icon": "bank", "counts": false}),
        )
    };
    let loans = |w: &World| {
        let all = w.overview()["categories"].clone();
        let mut found = all.as_array().unwrap().iter();
        found.find(|c| c["id"] == "loans").unwrap().clone()
    };
    // As a database from before: loans not counted, and renamed since.
    save(&w, "Loans");
    let renamed = save(&w, "Borrowed");
    let db = rusqlite::Connection::open(w.data().join("money.db")).unwrap();
    db.execute("DELETE FROM meta WHERE key = 'all_counted'", [])
        .unwrap();
    drop(db);
    w.restart();
    w.undo(&renamed).unwrap();
    assert_eq!(loans(&w)["name"], "Loans");
    assert_eq!(loans(&w)["counts"], true);
}

/// Two cards, each under a spelling of its issuer.
fn two_cards(w: &World, first: &str, second: &str) {
    for (issuer, mask) in [(first, MAIN), (second, SECOND)] {
        let card = section(issuer, "credit_card", mask, NOV.0, NOV.1, &[]);
        w.first(&format!("{issuer}{mask}.pdf"), &answer(vec![card]));
    }
}

#[test]
fn one_bank_however_it_is_spelt_is_one_group() {
    let short = World::new();
    two_cards(&short, "Harbour", "Harbour");
    let long = World::new();
    two_cards(&long, "Harbour Bank", "HARBOUR  Bank (India) Ltd");
    assert_eq!(group(&long)["accounts"].as_array().unwrap().len(), 2);
    assert_eq!(group(&long)["name"], "Harbour Credit Cards");
    assert_eq!(group(&long)["id"], group(&short)["id"]);
}

#[test]
fn a_group_formed_later_does_not_take_a_name_in_use() {
    let w = three_cards();
    let id = group(&w)["id"].clone();
    rename(&w, &id, "Cedar Credit Cards");
    two_cards(&w, "Cedar", "Cedar Limited");
    let groups = w.overview()["groups"].clone();
    let names: Vec<&str> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Cedar Credit Cards", "Cedar Credit Cards 2"]);
}
