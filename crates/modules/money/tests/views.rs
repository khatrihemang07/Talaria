//! Months, usual, the sentence, the list and its search, what repeats, who is this, and Home.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::cards::{MAIN, NOV, OCT, SECOND, billed};
use common::{Line, World, answer, harbour, printed, section};
use serde_json::{Value, json};

/// Six months of Harbour Bank, June to November, each with rent and groceries. November has
/// more.
fn half_a_year() -> World {
    let w = World::new();
    let months = [
        ("2026-06", "30"),
        ("2026-07", "31"),
        ("2026-08", "31"),
        ("2026-09", "30"),
        ("2026-10", "31"),
        ("2026-11", "30"),
    ];
    for (n, (month, end)) in months.iter().enumerate() {
        let day = |d: &str| format!("{month}-{d}");
        let (rent, shop, extra, first, last) =
            (day("03"), day("10"), day("21"), day("01"), day(end));
        let reference = |k: usize| format!("9000000{n}{k:04}");
        let (r1, r2, r3) = (reference(1), reference(2), reference(3));
        let mut lines: Vec<Line> = vec![
            (&rent, "POS 412345/ZORBA LANDLORD", -20_000, &r1),
            (&shop, "POS 412345/QUILL GROCERS", -2_000, &r2),
        ];
        if n == 5 {
            lines.push((&extra, "POS 412345/BRIGHT GADGETS", -15_000, &r3));
        }
        let content = harbour(&first, &last, &lines);
        if n == 0 {
            w.first("jun.pdf", &content);
        } else {
            w.add(&format!("{month}.pdf"), &content);
        }
    }
    w
}

#[test]
fn a_month_is_compared_with_the_open_months_before_it() {
    let w = half_a_year();
    let month = w.month("2026-11");
    assert_eq!(month["total"]["spent"], 3_700_000);
    assert_eq!(month["pace"]["change"], 1_500_000);
    assert_eq!(
        month["pace"]["sentence"],
        "₹15,000 more than usual, mostly Not sorted."
    );
    assert_eq!(month["categories"][0]["category"], "unsorted");
    assert_eq!(month["categories"][0]["payments"], 3);
    assert_eq!(month["largest"][0]["amount"], 2_000_000);
    assert_eq!(
        w.month("2026-08")["pace"]["sentence"],
        "A usual month shows after three months."
    );
    assert_eq!(
        w.month("2026-09")["pace"]["sentence"],
        "About the same as usual."
    );
}

#[test]
fn categories_move_money_in_and_out_of_spent() {
    let w = half_a_year();
    let row = w.row("LANDLORD");
    w.act(
        "categorise",
        json!({"ids": [row["id"]], "category": "investments", "payee": true}),
    );
    assert_eq!(w.month("2026-11")["total"]["spent"], 3_700_000);
    w.act(
        "category_save",
        json!({"id": "investments", "new": false, "name": "Investments", "colour": "indigo",
            "icon": "rising", "counts": false}),
    );
    let month = w.month("2026-11");
    assert_eq!(month["total"]["spent"], 1_700_000);
    assert_eq!(month["uncounted"][0]["category"], "investments");
    assert_eq!(month["uncounted"][0]["amount"], 2_000_000);
}

#[test]
fn a_month_is_open_once_every_savings_account_reaches_its_end() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, "")],
        ),
    );
    w.first(
        "card.pdf",
        &answer(vec![section(
            "Harbour Card",
            "credit_card",
            "XXXX5310",
            "2026-11-01",
            "2026-11-17",
            &[("2026-11-04", "QUILL PAPER", -7, "")],
        )]),
    );
    let month = w.month("2026-11");
    assert_eq!(month["months"][0]["state"], "open");
    assert_eq!(
        month["cover"],
        "Harbour Card's statements go up to 17 November"
    );

    w.first(
        "other.pdf",
        &answer(vec![section(
            "Northway Bank",
            "savings",
            "XXXX2041",
            "2026-11-01",
            "2026-11-18",
            &[("2026-11-05", "POS 412345/ZORBA TRADERS", -5, "")],
        )]),
    );
    let month = w.month("2026-11");
    assert_eq!(month["months"][0]["state"], "partly");
    assert_eq!(month["cover"], "Bank statements go up to 18 November");
    assert_eq!(month["pace"]["to"], "2026-11-18");
}

/// November, with the bank account in to its end.
fn november() -> World {
    let w = World::new();
    let paid = ("2026-11-03", "POS 412345/ZORBA TRADERS", -5, "");
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &[paid]));
    w
}

/// Adds a card of its own, with statements from `from` to `to`.
fn a_card(w: &World, issuer: &str, mask: &str, from: &str, to: &str) {
    let card = section(issuer, "credit_card", mask, from, to, &[]);
    w.first(&format!("{mask}.pdf"), &answer(vec![card]));
}

fn november_says(w: &World) -> Value {
    let month = w.month("2026-11");
    assert_eq!(month["months"][0]["state"], "open");
    month["cover"].clone()
}

#[test]
fn two_single_cards_behind_on_one_day_are_both_named() {
    let w = november();
    a_card(&w, "Harbour Card", "XXXX5310", "2026-11-01", "2026-11-17");
    a_card(&w, "Cedar Card", "XXXX6628", "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Statements of Harbour Card and Cedar Card go up to 17 November"
    );
    a_card(&w, "Quill Card", "XXXX2041", "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 17 November, 2 more behind"
    );
}

#[test]
fn cards_behind_on_different_days_name_the_furthest_and_count_the_rest() {
    let w = november();
    a_card(&w, "Cedar Card", "XXXX6628", "2026-11-01", "2026-11-24");
    a_card(&w, "Harbour Card", "XXXX5310", "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 17 November, 1 more behind"
    );
    a_card(&w, "Quill Card", "XXXX2041", "2026-11-01", "2026-11-20");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 17 November, 2 more behind"
    );
    // Two share the earliest day, then three.
    a_card(&w, "Northway Card", "XXXX7004", "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Statements of Harbour Card and Northway Card go up to 17 November, 2 more behind"
    );
    a_card(&w, "Lumen Card", "XXXX9012", "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 17 November, 4 more behind"
    );
}

#[test]
fn a_bill_counts_once_however_many_cards_it_lists() {
    let w = november();
    a_card(&w, "Harbour Card", "XXXX5310", "2026-11-01", "2026-11-17");
    let four = [
        ("Cedar Card", "XXXX2041"),
        ("Quill Card", "XXXX7004"),
        ("Lumen Card", "XXXX9012"),
        ("Northway Card", "XXXX4417"),
    ];
    one_bill(&w, "oct.pdf", &four, "2026-10-01", "2026-10-31");
    // Two of them are not used.
    one_bill(&w, "nov.pdf", &four[..2], "2026-11-01", "2026-11-28");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 17 November, 1 more behind"
    );
}

#[test]
fn a_bill_of_three_cards_or_more_is_counted_by_its_newest() {
    let w = november();
    let three = [HARBOUR, TRAVEL, ("Cedar Card", "XXXX2041")];
    one_bill(&w, "oct.pdf", &three, "2026-10-01", "2026-10-31");
    one_bill(&w, "nov.pdf", &three, "2026-11-01", "2026-11-17");
    a_card(&w, "Quill Card", "XXXX7004", "2026-11-01", "2026-11-17");
    // A bill of several is not named beside another.
    assert_eq!(
        november_says(&w),
        "Statements of 3 cards on one bill go up to 17 November, 1 more behind"
    );
}

#[test]
fn a_bill_goes_by_the_cards_on_the_newest() {
    let w = november();
    let three = [HARBOUR, TRAVEL, ("Cedar Card", "XXXX2041")];
    one_bill(&w, "oct.pdf", &three, "2026-10-01", "2026-10-31");
    one_bill(&w, "nov.pdf", &[TRAVEL], "2026-11-01", "2026-11-17");
    assert_eq!(
        november_says(&w),
        "Travel Card's statements go up to 17 November"
    );
}

/// November, with two cards that shared one bill in October.
fn a_shared_bill_in_october() -> World {
    let w = november();
    let bill = |mask| billed(mask, OCT, (0, 0), &[]);
    w.first("oct.pdf", &answer(vec![bill(MAIN), bill(SECOND)]));
    w
}

#[test]
fn a_card_not_used_on_a_shared_bill_is_not_behind() {
    let w = a_shared_bill_in_october();
    w.add("bill.pdf", &answer(vec![billed(MAIN, NOV, (0, 0), &[])]));
    assert_eq!(november_says(&w), Value::Null);
}

#[test]
fn a_card_not_used_is_only_as_far_as_the_shared_bill() {
    let w = a_shared_bill_in_october();
    let half = ("2026-11-01", "2026-11-17");
    w.add("bill.pdf", &answer(vec![billed(MAIN, half, (0, 0), &[])]));
    assert_eq!(
        november_says(&w),
        "Harbour Card 5310's statements go up to 17 November"
    );
}

/// Adds one bill that lists these cards.
fn one_bill(w: &World, file: &str, cards: &[(&str, &str)], from: &str, to: &str) {
    let sections = cards.iter().map(|(issuer, mask)| {
        let card = section(issuer, "credit_card", mask, from, to, &[]);
        printed(card, Some(0), Some(0), &[])
    });
    w.add(file, &answer(sections.collect()));
    if !w.stops().is_empty() {
        w.accept();
    }
}

const HARBOUR: (&str, &str) = ("Harbour Card", "XXXX5310");
const TRAVEL: (&str, &str) = ("Travel Card", "XXXX6628");

#[test]
fn a_bill_of_two_cards_names_both() {
    let w = november();
    one_bill(
        &w,
        "nov.pdf",
        &[HARBOUR, TRAVEL],
        "2026-11-01",
        "2026-11-17",
    );
    assert_eq!(
        november_says(&w),
        "Statements of Harbour Card and Travel Card go up to 17 November"
    );
}

#[test]
fn a_card_that_left_its_bill_is_only_as_far_as_its_own() {
    let w = a_shared_bill_in_october();
    w.add("bill.pdf", &answer(vec![billed(MAIN, NOV, (0, 0), &[])]));
    let own = ("2026-11-05", "2026-11-17");
    w.add("own.pdf", &answer(vec![billed(SECOND, own, (0, 0), &[])]));
    assert_eq!(
        november_says(&w),
        "Harbour Card 6628's statements go up to 17 November"
    );
}

#[test]
fn the_bills_of_a_card_that_left_do_not_cover_those_that_stayed() {
    let w = a_shared_bill_in_october();
    let half = ("2026-11-01", "2026-11-17");
    w.add("bill.pdf", &answer(vec![billed(MAIN, half, (0, 0), &[])]));
    w.add("own.pdf", &answer(vec![billed(SECOND, NOV, (0, 0), &[])]));
    assert_eq!(
        november_says(&w),
        "Harbour Card 5310's statements go up to 17 November"
    );
}

#[test]
fn a_card_long_silent_is_not_behind() {
    let w = november();
    // Sixty days before the month's end is 1 October.
    a_card(&w, "Cedar Card", "XXXX6628", "2026-09-01", "2026-09-30");
    assert_eq!(november_says(&w), Value::Null);
    a_card(&w, "Harbour Card", "XXXX5310", "2026-09-01", "2026-10-01");
    assert_eq!(
        november_says(&w),
        "Harbour Card's statements go up to 1 October"
    );
}

#[test]
fn nothing_is_said_where_every_card_is_in() {
    let w = november();
    a_card(&w, "Harbour Card", "XXXX5310", "2026-11-01", "2026-11-30");
    a_card(&w, "Cedar Card", "XXXX6628", "2026-11-01", "2026-12-17");
    assert_eq!(november_says(&w), Value::Null);
}

#[test]
fn an_account_long_silent_holds_no_month_up() {
    let w = World::new();
    w.first(
        "old.pdf",
        &answer(vec![section(
            "Northway Bank",
            "savings",
            "XXXX2041",
            "2026-07-01",
            "2026-07-31",
            &[("2026-07-05", "POS 412345/ZORBA TRADERS", -5, "")],
        )]),
    );
    w.first(
        "nov.pdf",
        &harbour(
            "2026-07-01",
            "2026-11-30",
            &[("2026-11-03", "POS 412345/ZORBA TRADERS", -5, "")],
        ),
    );
    assert_eq!(w.month("2026-07")["months"][0]["state"], "open");
    // Its statements ended more than 60 days before the newest: it holds nothing up.
    assert_eq!(w.month("2026-08")["months"][0]["state"], "open");
    assert_eq!(w.month("2026-09")["months"][0]["state"], "open");
    let old = w.query("balances", json!({}))["old"][0]["accounts"][0].clone();
    assert_eq!(old["name"], "Northway Bank");
    assert_eq!(old["to"], "2026-07-31");
}

#[test]
fn an_account_says_what_is_missing() {
    let w = World::new();
    w.first("jan.pdf", &harbour("2026-01-01", "2026-02-28", &[]));
    w.add("apr.pdf", &harbour("2026-04-01", "2026-04-30", &[]));
    let account = w.query("balances", json!({}))["bank"][0]["accounts"][0].clone();
    assert_eq!(account["from"], "2026-01-01");
    assert_eq!(account["gap"], "Nothing for March 2026");
}

#[test]
fn the_list_is_filtered_searched_and_paged_by_whole_days() {
    let w = World::new();
    let dates: Vec<String> = (1..=3).map(|d| format!("2026-11-{d:02}")).collect();
    let mut lines: Vec<Line> = Vec::new();
    // Sixty rows a day: a page takes two whole days.
    for date in &dates {
        for _ in 0..60 {
            lines.push((date, "POS 412345/ZORBA TRADERS", -10, ""));
        }
    }
    lines.push(("2026-11-01", "POS 412345/QUILL PAPER CO", -1_499, ""));
    lines.push(("2026-11-01", "NEFT-AB00001-LUMEN SYSTEMS PAY", 5_000, ""));
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &lines));

    let page = w.list(json!({}));
    assert_eq!(page["count"], 182);
    assert_eq!(page["out"], 329_900);
    assert_eq!(page["moneyIn"], 500_000);
    assert_eq!(page["days"].as_array().unwrap().len(), 2);
    assert_eq!(page["days"][0]["date"], "2026-11-03");
    assert_eq!(page["days"][0]["out"], 60_000);
    let rest = w.list(json!({"after": page["next"]}));
    assert_eq!(rest["days"].as_array().unwrap().len(), 1);
    assert_eq!(rest["days"][0]["rows"].as_array().unwrap().len(), 62);
    assert_eq!(rest["next"], Value::Null);
    assert_eq!(rest["count"], 182);

    for search in ["quill", "1499", "1,499", "₹1,499", "paper quill"] {
        assert_eq!(w.list(json!({"search": search}))["count"], 1, "{search}");
    }
    assert_eq!(w.list(json!({"direction": "in"}))["count"], 1);
    assert_eq!(w.list(json!({"direction": "out"}))["count"], 181);
    assert_eq!(w.list(json!({"to": "2026-10-31"}))["count"], 0);
    assert_eq!(w.list(json!({"category": "unsorted"}))["count"], 181);
    let payee = w.row("ZORBA")["face"]["id"].clone();
    assert_eq!(w.list(json!({"payee": payee}))["count"], 180);
    assert_eq!(w.list(json!({"payee": "p0"}))["count"], 0);
}

#[test]
fn account_numbers_and_pans_are_hidden_everywhere() {
    let w = World::new();
    let text = "NEFT TO 123456789012345 PAN ABCDE1234F REF 600000000001";
    w.first(
        "acct 50100123456789.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-03", text, -5, "600000000001")],
        ),
    );
    let row = w.rows()[0].clone();
    let one = w.query("transaction", json!({"id": row["id"]}));
    let said = format!(
        "{}{one}{}{}{:?}",
        w.list(json!({})),
        w.holdings(),
        w.overview(),
        w.activity()
    );
    for hidden in ["123456789012345", "ABCDE1234F", "50100123456789"] {
        assert!(!said.to_uppercase().contains(hidden), "{hidden}");
    }
    assert!(
        one["printed"][0]["text"]
            .as_str()
            .unwrap()
            .contains("XXXX2345")
    );
    assert!(
        one["printed"][0]["text"]
            .as_str()
            .unwrap()
            .contains("600000000001")
    );
    assert_eq!(w.list(json!({"search": "123456789012345"}))["count"], 0);
}

#[test]
fn small_payments_are_marked() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-03", "POS 412345/ZORBA TRADERS", -200, ""),
                ("2026-11-04", "POS 412345/QUILL PAPER CO", -201, ""),
            ],
        ),
    );
    assert_eq!(w.row("ZORBA")["small"], true);
    assert_eq!(w.row("QUILL")["small"], false);
    w.act(
        "place",
        json!({"id": w.row("ZORBA")["face"]["id"], "category": "food.eating_out"}),
    );
    assert_eq!(w.row("ZORBA")["small"], false);
}

#[test]
fn what_is_paid_every_month_is_listed() {
    let w = half_a_year();
    let monthly = w.query("monthly", Value::Null);
    assert_eq!(monthly["month"], "2026-11");
    assert_eq!((&monthly["of"], &monthly["seen"]), (&json!(2), &json!(2)));
    assert_eq!(monthly["total"], 2_200_000);
    let rows = &monthly["groups"][0]["rows"];
    assert_eq!(rows[0]["day"], "Around the 3rd");
    assert_eq!(rows[0]["amount"], 2_000_000);
    let dots = rows[0]["dots"].as_array().unwrap();
    assert_eq!(dots[5], "before");
    assert_eq!(dots[6], "seen");
    assert_eq!(w.row("LANDLORD")["monthly"], true);
    assert_eq!(w.row("GADGETS")["monthly"], false);
    let payee = w.query("payee", json!({"id": rows[0]["face"]["id"]}));
    assert_eq!(
        payee["monthly"],
        "₹20,000 every month, around the 3rd, since June"
    );
    assert_eq!(payee["payments"], 6);
    assert_eq!(payee["paid"], 12_000_000);
    assert_eq!(payee["columns"].as_array().unwrap().len(), 12);
}

#[test]
fn who_is_this_asks_about_the_largest_unplaced_names() {
    let w = half_a_year();
    let who = w.query("who", Value::Null);
    let names = who["names"].as_array().unwrap();
    assert_eq!(names.len(), 3);
    assert_eq!(names[0]["total"], 12_000_000);
    assert_eq!(names[0]["payments"], 6);
    assert_eq!(names[0]["since"], "2026-06");
    assert_eq!(names[0]["latest"].as_array().unwrap().len(), 3);
    assert_eq!(w.overview()["who"]["count"], 3);
    w.act(
        "place",
        json!({"id": names[0]["face"]["id"], "category": "people.friends"}),
    );
    assert_eq!(
        w.query("who", Value::Null)["names"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_payee_with_no_name_of_its_own_is_not_asked_about() {
    let w = World::new();
    let savings = harbour(
        "2026-11-01",
        "2026-11-30",
        &[
            (
                "2026-11-03",
                "UPI/DR/633600000051/BHARATPE/NWBK/bharatpe@nw/upi",
                -700,
                "633600000051",
            ),
            ("2026-11-04", "POS 412345/ZORBA TRADERS", -200, "z"),
        ],
    );
    w.first("nov.pdf", &savings);
    let card = section(
        "Harbour",
        "credit_card",
        "4000XXXXXXXX5310",
        "2026-11-01",
        "2026-11-30",
        &[("2026-11-05", "BHARATPE BENGALURU IN", -900, "c1")],
    );
    w.first("card.pdf", &answer(vec![card]));
    let names = || {
        let who = w.query("who", Value::Null);
        let names = who["names"].as_array().unwrap().clone();
        names
            .iter()
            .map(|n| n["face"]["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(), ["Zorba Traders"]);
    let strip = w.overview()["who"].clone();
    assert_eq!(
        (&strip["count"], &strip["total"]),
        (&json!(1), &json!(20_000))
    );
    // Its payments are still sorted one by one.
    let rows = w.rows();
    let nameless = rows
        .iter()
        .find(|r| r["face"]["name"] == "UPI payment")
        .expect("a UPI payment");
    assert!(rows.iter().any(|r| r["face"]["name"] == "Card payment"));
    // A name the user gives it is its own.
    w.act(
        "rename_payee",
        json!({"id": nameless["face"]["id"], "name": "Tea cart"}),
    );
    assert_eq!(names(), ["Tea cart", "Zorba Traders"]);
}

#[test]
fn home_has_the_latest_open_month_and_what_waits() {
    let w = half_a_year();
    w.add("locked.pdf", "LOCKED x\n{}");
    let home = w.call("home", Value::Null).unwrap();
    let figure = &home["figures"][0]["figure"];
    assert_eq!(figure["value"], "₹37,000");
    assert_eq!(figure["unit"], "spent in November");
    assert_eq!(figure["detail"], "₹15,000 more than usual");
    assert_eq!(figure["bar"]["segments"][0]["label"], "Not sorted");
    assert_eq!(figure["bar"]["segments"][0]["colour"], "grey");
    assert_eq!(figure["bar"]["segments"][0]["display"], "₹37,000");
    assert_eq!(home["waiting"][0]["title"], "A statement needs a password");
    assert_eq!(home["waiting"][0]["action"], "Enter password");
    assert_eq!(home["waiting"][0]["since"], "today");
    // What the interface opens: it knows a statement that waits by its beginning.
    let stop = w.stops()[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(home["waiting"][0]["item"]["module"], "money");
    assert_eq!(home["waiting"][0]["item"]["id"], format!("stop:{stop}"));
}

#[test]
fn what_comes_on_any_day_or_often_is_not_monthly() {
    let w = World::new();
    w.first(
        "q.pdf",
        &harbour(
            "2026-09-01",
            "2026-11-30",
            &[
                ("2026-09-02", "POS 412345/ANY DAY TRADERS", -500, "1"),
                ("2026-10-14", "POS 412345/ANY DAY TRADERS", -500, "2"),
                ("2026-11-27", "POS 412345/ANY DAY TRADERS", -500, "3"),
                ("2026-09-05", "POS 412345/OFTEN STORES", -10, "4"),
                ("2026-09-06", "POS 412345/OFTEN STORES", -10, "5"),
                ("2026-09-07", "POS 412345/OFTEN STORES", -10, "6"),
                ("2026-10-05", "POS 412345/OFTEN STORES", -10, "7"),
                ("2026-11-05", "POS 412345/OFTEN STORES", -10, "8"),
                ("2026-09-30", "POS 412345/MONTH END RENT CO", -900, "9"),
                ("2026-10-31", "POS 412345/MONTH END RENT CO", -900, "10"),
                ("2026-11-29", "POS 412345/MONTH END RENT CO", -900, "11"),
            ],
        ),
    );
    let monthly = w.query("monthly", Value::Null);
    assert_eq!(monthly["of"], 1);
    assert_eq!(monthly["total"], 90_000);
}

#[test]
fn a_loan_account_counts_nowhere() {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[("2026-11-05", "ACH D- EMI TO LENDER", -4000, "1")],
        ),
    );
    w.first(
        "loan.pdf",
        &answer(vec![section(
            "Northway",
            "loan",
            "XXXX9082",
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-05", "EMI RECEIVED", 4000, "2"),
                ("2026-11-20", "INTEREST", -700, "3"),
            ],
        )]),
    );
    let month = w.month("2026-11");
    let total = &month["total"];
    assert_eq!(
        (&total["spent"], &total["moneyIn"]),
        (&json!(400_000), &json!(0))
    );
    assert_eq!(month["categories"][0]["category"], "loans");
    assert_eq!(
        month["categories"][0]["amount"], 400_000,
        "what left the bank for the loan"
    );
    assert_eq!(w.row("Northway Loan")["way"], "loan");
    assert_eq!(w.row("Northway Loan")["category"], Value::Null);
    let one = w.query("transaction", json!({"id": w.row("LENDER")["id"]}));
    assert_eq!(one["account"], "Harbour Bank, ending 7788");
}

#[test]
fn the_categories_are_marked_as_designed_and_in_order() {
    let w = World::new();
    let categories = w.overview()["categories"].clone();
    let said: Vec<String> = categories
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["parent"].is_null())
        .map(|c| format!("{} {} {}", c["id"], c["colour"], c["icon"]).replace('"', ""))
        .collect();
    assert_eq!(
        said,
        [
            "food green fork",
            "home blue house",
            "bills lime phone",
            "transport teal train",
            "trips brown plane",
            "shopping pink bag",
            "health cyan pill",
            "leisure gold ticket",
            "insurance slate shield",
            "loans red bank",
            "investments indigo rising",
            "family orange heart",
            "people violet people",
            "other grey dots",
            "unsorted grey question",
        ]
    );
}

#[test]
fn a_gap_of_one_day_or_of_another_year_says_its_year() {
    let w = World::new();
    w.first("a.pdf", &harbour("2025-10-01", "2025-10-31", &[]));
    w.add("b.pdf", &harbour("2025-11-10", "2026-10-30", &[]));
    w.add("c.pdf", &harbour("2026-11-01", "2026-11-30", &[]));
    let account = w.query("balances", json!({}))["bank"][0]["accounts"][0].clone();
    assert_eq!(
        account["gap"],
        "Nothing for 1 November 2025 to 9 November 2025, 31 October 2026"
    );
}
