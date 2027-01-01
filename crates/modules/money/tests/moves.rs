//! What is not spending, and who a payee is as more statements arrive: transfers, card bills,
//! loans, refunds, payment apps' names and keys that join.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Line, World, answer, harbour, payments_app, printed, section};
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
        month["total"]["spent"].as_i64().unwrap() / 100,
        month["total"]["moneyIn"].as_i64().unwrap() / 100,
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
    // Northway held ₹1,000, and ₹6,000 once the move had arrived.
    let received = section(
        "Northway Bank",
        "savings",
        "XXXX2041",
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-04", "NEFT-AB00001-OWN MOVE", 5000, "2")],
    );
    w.first(
        "n.pdf",
        &answer(vec![printed(received, Some(1000), Some(6000), &[6000])]),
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
    assert_eq!(one["transferAfter"]["amount"], 600_000);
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
    // What its card received is said on the card, not as a balance of the other side.
    let one = w.query("transaction", json!({"id": bill["id"]}));
    assert_eq!(one["transferAfter"], Value::Null);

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
    assert_eq!(november(&w), (4000, 0));
    let loans = w.month("2026-11")["categories"][0].clone();
    assert_eq!(
        (&loans["category"], &loans["amount"]),
        (&json!("loans"), &json!(400_000))
    );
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

/// A purchase of ₹9,000 in September moved to three instalments, one a month.
fn on_instalments() -> World {
    let w = World::new();
    w.first(
        "c.pdf",
        &answer(vec![section(
            "Harbour Card",
            "credit_card",
            "XXXX5310",
            "2026-09-01",
            "2026-11-30",
            &[
                ("2026-09-04", "ZORBA TRADERS", -9000, "1"),
                (
                    "2026-09-06",
                    "TRANSFER TO MERCHANT EMI SPRINGFIELD",
                    9000,
                    "2",
                ),
                ("2026-09-17", "FP EMI 01/03(EXCL TAX 1.00)", -3100, "3"),
                ("2026-10-17", "FP EMI 02/03(EXCL TAX 1.00)", -3090, "4"),
                ("2026-11-17", "FP EMI 03/03(EXCL TAX 1.00)", -3080, "5"),
            ],
        )]),
    );
    w
}

#[test]
fn over_a_plans_life_what_is_spent_is_the_instalments_once() {
    let w = on_instalments();
    for (month, paise) in [
        ("2026-09", 310_000),
        ("2026-10", 309_000),
        ("2026-11", 308_000),
    ] {
        assert_eq!(w.month(month)["total"]["spent"], paise, "{month}");
    }
    let rows = w.rows();
    let last = &rows[0];
    assert_eq!(last["face"]["name"], "Zorba Traders");
    assert_eq!(last["instalment"], json!({"number": 3, "of": 3}));
    assert_eq!(last["way"], "out");
    // Three months running, and still not something paid every month.
    for row in &rows {
        assert_eq!(row["monthly"], false, "{row}");
    }
}

#[test]
fn an_instalment_and_its_purchase_show_the_plan() {
    let w = on_instalments();
    let rows = w.rows();
    let purchase = rows
        .iter()
        .find(|r| r["amount"] == 900_000 && r["way"] == "out")
        .unwrap();
    assert_eq!(purchase["instalment"], Value::Null);
    // The purchase stays a payment out, and what cancels it money back.
    assert_eq!(rows[3]["way"], "refund");
    for id in [&rows[1]["id"], &purchase["id"]] {
        let plan = w.query("transaction", json!({ "id": id }))["plan"].clone();
        assert_eq!(plan["purchase"]["id"], purchase["id"]);
        let numbers: Vec<&Value> = plan["instalments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r["instalment"]["number"])
            .collect();
        assert_eq!(numbers, [1, 2, 3]);
    }
    // What cancels the purchase shows the plan too, and is none of its instalments.
    let credit = rows.iter().find(|r| r["way"] == "refund").unwrap();
    let one = w.query("transaction", json!({"id": credit["id"]}));
    assert_eq!(one["plan"]["purchase"]["id"], purchase["id"]);
    assert_eq!(one["plan"]["instalments"].as_array().unwrap().len(), 3);
    assert_eq!(one["cardsPaid"], json!([]));
    for words in ["instalment", "EMI", "instalment 2 of 3"] {
        let count = w.list(json!({ "search": words }))["count"].clone();
        assert!(count.as_u64().unwrap() >= 1, "{words}");
    }
    assert_eq!(w.list(json!({"search": "instalment"}))["count"], 3);
}

fn card_over(issuer: &str, mask: &str, (from, to): (&str, &str), lines: &[Line]) -> String {
    answer(vec![section(issuer, "credit_card", mask, from, to, lines)])
}

/// A payment of ₹5,000 while the Northway Card's November statement is not in.
fn awaiting_a_card() -> World {
    let w = World::new();
    let october = ("2026-10-01", "2026-10-31");
    let north = card_over("Northway Card", "XXXX4417", october, &[]);
    w.first("n.pdf", &north);
    w.first(
        "h.pdf",
        &bank(&[("2026-11-10", "INF/CC PAYMENT/THANKS", -5000, "1")]),
    );
    w
}

fn harbour_received(w: &World) {
    let receipt = ("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 3000, "2");
    w.first("c.pdf", &card("Harbour Card", "XXXX5310", &[receipt]));
}

fn cards_paid(w: &World, id: &Value) -> Vec<(String, i64)> {
    w.query("transaction", json!({ "id": id }))["cardsPaid"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            assert_eq!(c["date"], "2026-11-10");
            let card = c["card"].as_str().unwrap().to_string();
            (card, c["amount"].as_i64().unwrap())
        })
        .collect()
}

#[test]
fn a_card_payment_waits_for_the_awaited_statement_and_settles_when_it_arrives() {
    let w = awaiting_a_card();
    assert_eq!(november(&w), (0, 0));
    let row = paid(&w);
    assert_eq!(row["face"]["name"], "Card bills");
    assert_eq!(
        (&row["way"], &row["waiting"]),
        (&json!("transfer"), &json!(500_000))
    );
    assert_eq!(cards_paid(&w, &row["id"]), []);

    harbour_received(&w);
    let row = paid(&w);
    assert_eq!(row["face"]["name"], "Harbour Card bill");
    assert_eq!(row["waiting"], 200_000);
    // One card too, under the account's own name.
    let accounts = w.overview()["accounts"].clone();
    let named = accounts.as_array().unwrap().iter();
    assert_eq!(named.filter(|a| a["name"] == "Harbour Card").count(), 1);
    assert_eq!(
        cards_paid(&w, &row["id"]),
        [("Harbour Card".to_string(), 300_000)]
    );
    assert_eq!(november(&w), (0, 0));

    let receipt = ("2026-11-10", "PAYMENT RECEIVED - THANK YOU", 2000, "3");
    let north = card_over(
        "Northway Card",
        "XXXX4417",
        ("2026-11-01", "2026-11-30"),
        &[receipt],
    );
    w.add("n2.pdf", &north);
    let row = paid(&w);
    assert_eq!(row["face"]["name"], "Card bills, 2 cards");
    assert_eq!(row["waiting"], Value::Null);
    assert_eq!(
        cards_paid(&w, &row["id"]),
        [
            ("Harbour Card".to_string(), 300_000),
            ("Northway Card".to_string(), 200_000)
        ]
    );
    assert_eq!(november(&w), (0, 0));
}

#[test]
fn a_waiting_payment_said_to_be_no_transfer_counts() {
    let w = awaiting_a_card();
    harbour_received(&w);
    let row = paid(&w);
    let one = w.query("transaction", json!({"id": row["id"]}));
    assert_eq!(one["canUnlink"], true);
    let apart = w.act("not_transfer", json!({"id": row["id"]}));
    assert_eq!(november(&w), (5000, 0));
    let out = w.rows().into_iter().find(|r| r["way"] == "out").unwrap();
    assert_eq!(out["waiting"], Value::Null);
    w.undo(&apart).unwrap();
    assert_eq!(november(&w), (0, 0));
}

/// What was paid to and received from the payee of the newest row.
fn paid_and_received(w: &World) -> (i64, i64) {
    let id = w.rows()[0]["face"]["id"].clone();
    let payee = w.query("payee", json!({ "id": id }));
    (
        payee["paid"].as_i64().unwrap(),
        payee["received"].as_i64().unwrap(),
    )
}

#[test]
fn a_purchase_moved_to_instalments_comes_off_what_was_paid() {
    let w = on_instalments();
    // The instalments alone.
    assert_eq!(paid_and_received(&w), (927_000, 0));
    let who = w.query("who", Value::Null);
    assert_eq!(who["names"][0]["total"], 927_000);
    assert_eq!(who["names"][0]["payments"], 4);
}

#[test]
fn a_partly_moved_purchase_comes_off_in_part_and_a_refund_stays_money_received() {
    let w = World::new();
    w.first(
        "c.pdf",
        &card(
            "Harbour Card",
            "XXXX5310",
            &[
                ("2026-11-04", "ZORBA TRADERS", -12_000, "1"),
                ("2026-11-06", "TRANSFER TO MERCHANT EMI", 9000, "2"),
                ("2026-11-09", "REVERSAL ZORBA TRADERS", 500, "3"),
                ("2026-11-17", "FP EMI 01/03(EXCL TAX 1.00)", -3100, "4"),
            ],
        ),
    );
    assert_eq!(paid_and_received(&w), (610_000, 50_000));
}
