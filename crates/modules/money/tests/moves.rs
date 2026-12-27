//! What is not spending, and who a payee is as more statements arrive: transfers, card bills,
//! loans, refunds, payment apps' names and keys that join.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, harbour, payments_app, section};
use serde_json::{Value, json};

fn northway(lines: &[Line]) -> String {
    answer(vec![section(
        "Northway Bank",
        "savings",
        "XXXX2041",
        "2026-11-01",
        "2026-11-30",
        lines,
    )])
}

fn card(issuer: &str, mask: &str, lines: &[Line]) -> String {
    answer(vec![section(
        issuer,
        "credit_card",
        mask,
        "2026-11-01",
        "2026-11-30",
        lines,
    )])
}

fn bank(lines: &[Line]) -> String {
    harbour("2026-11-01", "2026-11-30", lines)
}

/// Spent and money in of November, in rupees.
fn november(w: &World) -> (i64, i64) {
    let month = w.month("2026-11");
    (
        month["spent"].as_i64().unwrap() / 100,
        month["moneyIn"].as_i64().unwrap() / 100,
    )
}

/// The one row paid out.
fn paid(w: &World) -> Value {
    let rows = w.rows();
    let mut out = rows.iter().filter(|r| r["way"] != "in");
    let row = out.next().unwrap().clone();
    assert_eq!(out.next(), None, "{rows:?}");
    row
}

#[test]
fn money_between_own_savings_accounts_counts_nowhere_until_the_user_says_it_does() {
    let mut w = World::new();
    w.first(
        "h.pdf",
        &bank(&[("2026-11-03", "NEFT-AB00001-OWN MOVE", -5000, "1")]),
    );
    assert_eq!(november(&w), (5000, 0), "nothing to pair it with yet");
    w.first(
        "n.pdf",
        &northway(&[("2026-11-04", "NEFT-AB00001-OWN MOVE", 5000, "2")]),
    );
    assert_eq!(november(&w), (0, 0));
    let row = paid(&w);
    assert_eq!(row["way"], "transfer");
    assert_eq!(row["face"]["name"], "To Northway Bank");
    assert_eq!(row["category"], Value::Null);
    assert_eq!(w.rows().len(), 1, "one row for both sides");
    let one = w.query("transaction", json!({"id": row["id"]}));
    assert_eq!(one["canUnlink"], true);
    assert_eq!(one["transfer"], "To Northway Bank, 4 November");
    assert_eq!(one["payee"], Value::Null);
    assert_eq!(w.list(json!({"direction": "out"}))["count"], 0);

    let apart = w.act("not_transfer", json!({"id": row["id"]}));
    assert_eq!(november(&w), (5000, 5000));
    assert_eq!(w.rows().len(), 2);
    w.restart();
    w.settle();
    assert_eq!(november(&w), (5000, 5000), "it is remembered");
    w.undo(&apart).unwrap();
    assert_eq!(november(&w), (0, 0));
}

#[test]
fn a_card_bill_is_spent_as_other_until_the_cards_statement_arrives() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[("2026-11-10", "INF/CC PAYMENT/THANKS", -3000, "1")]),
    );
    assert_eq!(november(&w), (3000, 0));
    let row = paid(&w);
    assert_eq!(
        (&row["way"], &row["category"]),
        (&json!("out"), &json!("other"))
    );

    w.first(
        "c.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[
                ("2026-11-05", "QUILL PAPER", -700, "2"),
                ("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 3000, "3"),
            ],
        ),
    );
    assert_eq!(
        november(&w),
        (700, 0),
        "what the card bought, and not the bill"
    );
    let bill = w
        .rows()
        .into_iter()
        .find(|r| r["way"] == "transfer")
        .unwrap();
    assert_eq!(bill["face"]["name"], "Harbour Card bill");

    // Said to be no transfer, the side that paid counts; the card's side counts nowhere.
    let apart = w.act("not_transfer", json!({"id": bill["id"]}));
    assert_eq!(november(&w), (3700, 0));
    w.undo(&apart).unwrap();
    assert_eq!(november(&w), (700, 0));
}

#[test]
fn one_payment_can_settle_two_cards() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[("2026-11-10", "INF/CC PAYMENT/THANKS", -5000, "1")]),
    );
    w.first(
        "a.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 3000, "2")],
        ),
    );
    assert_eq!(november(&w), (5000, 0), "one receipt covers only part");
    w.first(
        "b.pdf",
        &card(
            "Northway Card",
            "XXXX4417",
            &[("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 2000, "3")],
        ),
    );
    assert_eq!(november(&w), (0, 0));
    assert_eq!(w.rows().len(), 1);
}

#[test]
fn a_refund_lowers_its_payees_category() {
    let w = World::new();
    w.first(
        "c.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[
                ("2026-11-05", "QUILL PAPER", -700, "1"),
                ("2026-11-09", "REVERSAL QUILL PAPER", 200, "2"),
            ],
        ),
    );
    let row = w.rows()[1].clone();
    w.act(
        "place",
        json!({"id": row["face"]["id"], "category": "shopping"}),
    );
    assert_eq!(november(&w), (500, 0), "money back is not money in");
    let month = w.month("2026-11");
    assert_eq!(month["categories"][0]["category"], "shopping");
    assert_eq!(month["categories"][0]["amount"], 50_000);
    assert_eq!(month["categories"][0]["payments"], 1);
    assert_eq!(w.rows()[0]["way"], "refund");
    let list = w.list(json!({"direction": "out"}));
    assert_eq!((&list["count"], &list["out"]), (&json!(2), &json!(50_000)));
}

#[test]
fn what_leaves_for_an_own_loan_counts_under_loans_and_its_account_nowhere() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[("2026-11-05", "ACH D- HOMESTEAD LENDING", -4000, "1")]),
    );
    assert_eq!(november(&w), (4000, 0));
    w.first(
        "l.pdf",
        &answer(vec![section(
            "Northway",
            "loan",
            "XXXX9082",
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-05", "EMI RECEIVED", 4000, "2")],
        )]),
    );
    assert_eq!(november(&w), (0, 0));
    assert_eq!(w.month("2026-11")["beside"][0]["amount"], 400_000);
    let rows = w.rows();
    let ways: Vec<&str> = rows.iter().map(|r| r["way"].as_str().unwrap()).collect();
    assert!(ways.contains(&"out") && ways.contains(&"loan"), "{ways:?}");
}

/// A payment the bank knows only by a cut name and a UPI ID.
const STALL: Line = (
    "2026-11-03",
    "UPI/DR/700000000001/ZF STALL/NWBK/zfstall@okx/for the wedding",
    -1500,
    "700000000001",
);

fn app() -> String {
    payments_app(&[("2026-11-03", "Paid to Zorba Flowers", -1500, "700000000001")])
}

#[test]
fn a_name_and_category_given_hold_when_a_payment_app_names_the_payee_later() {
    let w = World::new();
    w.first("h.pdf", &bank(&[STALL]));
    let id = w.rows()[0]["face"]["id"].clone();
    w.act("rename_payee", json!({"id": id, "name": "Flower man"}));
    w.act("place", json!({"id": id, "category": "family"}));
    w.add("app.pdf", &app());
    let row = w.rows()[0].clone();
    assert_ne!(row["face"]["id"], id, "the payee goes by another key now");
    assert_eq!(row["face"]["name"], "Flower man");
    assert_eq!(row["category"], "family");
    let payee = w.query("payee", json!({"id": row["face"]["id"]}));
    assert!(
        payee["was"]
            .as_str()
            .unwrap()
            .eq_ignore_ascii_case("Zorba Flowers")
    );
    // The page open since before still finds it.
    assert_eq!(
        w.query("payee", json!({ "id": id }))["face"]["name"],
        "Flower man"
    );
}

#[test]
fn what_was_said_holds_when_a_payee_turns_out_to_be_another() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[
            STALL,
            ("2026-11-08", "NEFT-AB00001-ZORBA FLOWERS", -900, "2"),
        ]),
    );
    let stall = w.row("zf stall")["face"]["id"].clone();
    assert_ne!(w.row("zorba flowers")["face"]["id"], stall);
    w.act("rename_payee", json!({"id": stall, "name": "Flower man"}));
    w.act("place", json!({"id": stall, "category": "family"}));
    w.add("app.pdf", &app());
    let rows = w.rows();
    for row in &rows {
        assert_eq!(row["face"]["name"], "Flower man", "{rows:?}");
        assert_eq!(row["category"], "family");
    }
    assert_eq!(rows[0]["face"]["id"], rows[1]["face"]["id"]);
    // Taking the name off brings back the one read, under whichever key it was given.
    let cleared = w.act(
        "rename_payee",
        json!({"id": rows[0]["face"]["id"], "name": ""}),
    );
    assert!(
        w.rows()[0]["face"]["name"]
            .as_str()
            .unwrap()
            .eq_ignore_ascii_case("Zorba Flowers")
    );
    w.undo(&cleared).unwrap();
    assert_eq!(w.rows()[0]["face"]["name"], "Flower man");
}

#[test]
fn who_is_this_shows_the_message_sent_with_a_payment() {
    let w = World::new();
    w.first("h.pdf", &bank(&[STALL]));
    let who = w.query("who", Value::Null);
    assert_eq!(who["names"][0]["latest"][0]["message"], "for the wedding");
}

/// Every row's account, payee's name and way, for one filter.
fn shown(w: &World, filter: Value) -> Vec<String> {
    let list = w.list(filter);
    let days = list["days"].as_array().unwrap();
    let rows = days.iter().flat_map(|d| d["rows"].as_array().unwrap());
    let said: Vec<String> = rows
        .map(|r| {
            format!("{} | {} | {}", r["account"], r["face"]["name"], r["way"]).replace('"', "")
        })
        .collect();
    assert_eq!(list["count"], said.len());
    said
}

fn account(w: &World, name: &str) -> Value {
    let accounts = w.overview()["accounts"].clone();
    let found = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name);
    found.unwrap()["id"].clone()
}

#[test]
fn an_accounts_own_list_shows_its_side_of_a_transfer() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[
            ("2026-11-03", "NEFT-AB00001-SENT ACROSS", -5000, "1"),
            ("2026-11-10", "INF/CC PAYMENT/THANKS", -3000, "3"),
        ]),
    );
    w.first(
        "n.pdf",
        &northway(&[("2026-11-04", "NEFT-AB00001-ARRIVED HERE", 5000, "2")]),
    );
    w.first(
        "c.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 3000, "4")],
        ),
    );
    // All together, one row for each transfer: the side that paid.
    assert_eq!(
        shown(&w, json!({})),
        [
            "Harbour Bank | Harbour Card bill | transfer",
            "Harbour Bank | To Northway Bank | transfer",
        ]
    );
    let card = account(&w, "Harbour Card");
    assert_eq!(
        shown(&w, json!({ "account": card })),
        ["Harbour Card | From Harbour Bank | transfer"]
    );
    let north = json!({"account": account(&w, "Northway Bank")});
    assert_eq!(
        shown(&w, north.clone()),
        ["Northway Bank | From Harbour Bank | transfer"]
    );
    assert_eq!(
        shown(&w, json!({"account": account(&w, "Harbour Bank")})).len(),
        2
    );
    // It opens.
    let id = w.list(north.clone())["days"][0]["rows"][0]["id"].clone();
    let one = w.query("transaction", json!({ "id": id }));
    assert_eq!(one["transfer"], "From Harbour Bank, 3 November");
    assert!(
        one["printed"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ARRIVED HERE")
    );

    // Either side's words find it, once; with an account, that account's side.
    for words in ["sent across", "arrived here", "thank you"] {
        assert_eq!(shown(&w, json!({ "search": words })).len(), 1, "{words}");
    }
    assert_eq!(
        shown(&w, json!({"search": "arrived here"})),
        ["Harbour Bank | To Northway Bank | transfer"]
    );
    assert_eq!(
        shown(
            &w,
            json!({"search": "sent across", "account": account(&w, "Northway Bank")})
        ),
        ["Northway Bank | From Harbour Bank | transfer"]
    );
}

#[test]
fn each_card_of_a_split_payment_shows_its_own_part() {
    let w = World::new();
    w.first(
        "h.pdf",
        &bank(&[("2026-11-10", "INF/CC PAYMENT/THANKS", -5000, "1")]),
    );
    w.first(
        "a.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[(
                "2026-11-10",
                "PAYMENT RECEIVED - THANK YOU HARBOUR",
                3000,
                "2",
            )],
        ),
    );
    w.first(
        "b.pdf",
        &card(
            "Northway Card",
            "XXXX4417",
            &[(
                "2026-11-10",
                "PAYMENT RECEIVED - THANK YOU NORTHWAY",
                2000,
                "3",
            )],
        ),
    );
    for name in ["Harbour Card", "Northway Card"] {
        let rows = shown(&w, json!({"account": account(&w, name)}));
        assert_eq!(rows, [format!("{name} | From Harbour Bank | transfer")]);
        // The smaller receipt is found too, on the row that paid.
        let words = json!({"search": format!("thank you {}", name.split(' ').next().unwrap())});
        assert_eq!(shown(&w, words).len(), 1, "{name}");
    }
}
