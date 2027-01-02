//! AI guesses a shop's category (ADR 0026): only shop names leave, each is asked once, and the
//! user's word comes first. Everyone and everything here is invented.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::{World, answer, harbour, section};
use serde_json::{Value, json};
use talaria_core::{
    AiAccess, AiAnswer, AiFound, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AppError, ErrorCode,
};

/// Answers each shop from a list of its own; one not listed is `unsure`.
#[derive(Default)]
struct Fake {
    /// Shop name to category and confidence.
    says: Mutex<BTreeMap<String, (String, String)>>,
    asked: Mutex<Vec<AiRequest>>,
    fails: AtomicBool,
    garbled: AtomicBool,
    hold: AtomicBool,
}

/// The shop lines of a request, `1: Name`.
fn shops(prompt: &str) -> Vec<(u64, String)> {
    let (_, list) = prompt.split_once("\nSHOPS\n").unwrap();
    list.lines()
        .map_while(|line| line.split_once(": "))
        .map(|(n, name)| (n.parse().unwrap(), name.to_owned()))
        .collect()
}

impl AiRunner for Fake {
    fn tools(&self) -> bool {
        true
    }

    fn found(&self) -> Vec<AiFound> {
        vec![AiFound {
            tool: AiTool::Claude,
            signed_in: Some(true),
        }]
    }

    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        Ok(target.clone())
    }

    fn models(&self, _address: &str, _key: Option<&str>) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }

    fn has_key(&self, _connection: &str) -> bool {
        false
    }

    fn key(&self, _connection: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    fn set_key(&self, _connection: &str, _key: Option<&str>) -> Result<(), AppError> {
        Ok(())
    }

    fn run(
        &self,
        _connection: &str,
        _target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.asked.lock().unwrap().push(request.clone());
        while self.hold.load(Ordering::SeqCst) && !stop.stopped() {
            thread::sleep(Duration::from_millis(5));
        }
        if self.fails.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Ai, "The usage limit was reached."));
        }
        if self.garbled.load(Ordering::SeqCst) {
            return Ok(AiAnswer {
                text: "Happy to help!".into(),
                ..AiAnswer::default()
            });
        }
        let says = self.says.lock().unwrap();
        let answered: Vec<Value> = shops(&request.prompt)
            .into_iter()
            .map(|(n, name)| {
                let (category, confidence) = says
                    .get(&name)
                    .cloned()
                    .unwrap_or_else(|| ("unsure".into(), "low".into()));
                json!({"n": n, "category": category, "confidence": confidence})
            })
            .collect();
        Ok(AiAnswer {
            value: Some(json!({ "shops": answered })),
            ..AiAnswer::default()
        })
    }
}

impl Fake {
    fn says(&self, name: &str, category: &str, confidence: &str) {
        let said = (category.to_owned(), confidence.to_owned());
        self.says.lock().unwrap().insert(name.to_owned(), said);
    }

    fn requests(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    /// The shop names of one request.
    fn names(&self, at: usize) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        shops(&asked[at].prompt).into_iter().map(|s| s.1).collect()
    }
}

/// A world with a connection to the fake, and the setting as it comes: off.
fn connected() -> (World, Arc<Fake>) {
    let ai = Arc::new(Fake::default());
    let w = World::with_ai(ai.clone());
    connect(&w);
    (w, ai)
}

fn connect(w: &World) {
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    w.call("ai_connection_save", json!({ "draft": draft }))
        .unwrap();
}

fn turn(w: &World, on: bool) {
    w.call(
        "module_setting_set",
        json!({"id": "money", "key": "guess_categories", "value": on}),
    )
    .unwrap();
}

/// A statement of card purchases in November: shop, rupees and reference.
fn bought(shops: &[(&str, i64, &str)]) -> String {
    let texts: Vec<String> = shops
        .iter()
        .map(|s| format!("POS 412345/{}", s.0))
        .collect();
    let lines: Vec<(&str, &str, i64, &str)> = texts
        .iter()
        .zip(shops)
        .map(|(text, s)| ("2026-11-03", text.as_str(), -s.1, s.2))
        .collect();
    harbour("2026-11-01", "2026-11-30", &lines)
}

const SHOPS: &[(&str, i64, &str)] = &[
    ("ZORBA TRADERS", 1_500, "1"),
    ("QUILL AGENCIES", 300, "2"),
    ("LUMEN STORES", 2_000, "3"),
];

/// The category of a payee's row, and whether it is said to be guessed.
fn filed(w: &World, name: &str) -> (String, bool) {
    let row = w.row(name);
    (
        row["category"].as_str().unwrap().to_owned(),
        row["guessed"].as_bool().unwrap(),
    )
}

fn guessed(category: &str) -> (String, bool) {
    (category.into(), true)
}

fn said(category: &str) -> (String, bool) {
    (category.into(), false)
}

/// Waits until so many requests were made and the last is dealt with.
fn done(w: &World, ai: &Fake, requests: usize) {
    w.until("the guesses", || {
        ai.requests() >= requests && w.overview()["guessing"]["asking"] == false
    });
}

/// A moment in which nothing is to happen.
fn quiet() {
    thread::sleep(Duration::from_millis(300));
}

#[test]
fn it_is_off_until_turned_on() {
    let (w, ai) = connected();
    w.first("nov.pdf", &bought(SHOPS));
    quiet();
    assert_eq!(ai.requests(), 0);
    assert_eq!(
        w.overview()["guessing"],
        json!({"on": false, "asking": false, "trouble": null})
    );
    turn(&w, true);
    done(&w, &ai, 1);
    assert_eq!(ai.requests(), 1);
    assert_eq!(w.overview()["guessing"]["on"], true);
}

const PROMPT: &str = "CATEGORIES
food: Food
food.groceries: Food > Groceries
food.eating_out: Food > Eating out
home: Home
home.rent: Home > Rent
home.domestic_help: Home > Domestic help
home.electricity: Home > Electricity
home.gas: Home > Gas
home.water: Home > Water
bills: Bills
bills.mobile: Bills > Mobile
bills.internet: Bills > Internet
bills.subscriptions: Bills > Subscriptions
transport: Transport
transport.fuel: Transport > Fuel
transport.cabs: Transport > Cabs
transport.tolls: Transport > Tolls
trips: Travel
trips.trains: Travel > Trains
trips.bus: Travel > Bus
trips.flights: Travel > Flights
trips.hotels: Travel > Hotels
shopping: Shopping
health.pharmacy: Health > Pharmacy
health.doctor: Health > Doctor
leisure: Leisure
leisure.sports: Leisure > Sports
leisure.gym: Leisure > Gym
leisure.movies: Leisure > Movies
leisure.events: Leisure > Events
insurance: Insurance
loans: Loans
other: Other
other.cash: Other > Cash
other.charges: Other > Charges
other.taxes: Other > Taxes

SHOPS
1: Quill Agencies
2: Zorba Traders

Answer for every shop, by its n.";

#[test]
fn only_shop_names_and_the_category_list_leave() {
    let (w, ai) = connected();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-03", "POS 412345/ZORBA TRADERS", -7_413, "1"),
                // A number inside a shop's name stays here.
                (
                    "2026-11-04",
                    "POS 412345/QUILL AGENCIES 9845012345",
                    -862,
                    "2",
                ),
                // A person, with a note.
                (
                    "2026-11-05",
                    "UPI/DR/633600000001/ASHA VELLORE/NWBK/asha.vellore@nw/for the sofa",
                    -5_150,
                    "633600000001",
                ),
                // A known shop, and a shop whose name says what it sells.
                ("2026-11-06", "POS 412345/OPAL PHARMACY", -431, "4"),
                // Money in from a shop never paid.
                (
                    "2026-11-07",
                    "NEFT CR-NWBK0000001-TAMARIND TRADERS-REF",
                    990,
                    "5",
                ),
                // A shop paid in cash: the bank names no one.
                ("2026-11-08", "ATM WDL HARBOUR ROAD", -2_000, "6"),
            ],
        ),
    );
    // The user's own under Family and People are names of relatives and friends.
    for (id, name, parent) in [("c1", "Amma", "family"), ("c2", "Devika", "people")] {
        w.act(
            "category_save",
            json!({"id": id, "new": true, "name": name, "parent": parent, "colour": "red",
                "icon": "heart", "counts": true}),
        );
    }
    // Any the user added or renamed may hold one too, and one that does not count is not offered.
    let save = |id: &str, new: bool, name: &str, parent: Option<&str>, counts: bool| {
        w.act(
            "category_save",
            json!({"id": id, "new": new, "name": name, "parent": parent, "colour": "red",
                "icon": "heart", "counts": counts}),
        );
    };
    save("c3", true, "Devika fund", None, true);
    save("food.delivery", false, "Amma tiffin", Some("food"), true);
    save("health", false, "Devika health", None, true);
    save("investments", false, "Investments", None, false);
    let id = w.row("zorba")["id"].clone();
    w.act("note", json!({"id": id, "text": "Present for Devika"}));
    turn(&w, true);
    done(&w, &ai, 1);
    let asked = ai.asked.lock().unwrap();
    let request = &asked[0];
    assert_eq!(request.prompt, PROMPT);
    assert_eq!(request.access, AiAccess::Answer);
    assert_eq!(request.purpose, "categories");
    let schema = request.schema.as_ref().unwrap().to_string();
    let everything = format!("{}\n{schema}", request.instructions).to_lowercase();
    for private in [
        "asha", "amma", "devika", "sofa", "present", "zorba", "harbour", "family", "people",
        "7413", "7,413", "2026", "9845", "7788",
    ] {
        assert!(!everything.contains(private), "{private}: {everything}");
    }
}

/// Payments that Talaria reads as a shop's, most of which may be a person's.
fn maybe_people() -> World {
    let w = World::new();
    add_maybe_people(&w);
    w
}

fn add_maybe_people(w: &World) {
    let savings = [
        // A UPI ID that only looks like a business's.
        "UPI/DR/633600000011/RAVI K/NWBK/sunilkumart@nw/upi",
        "UPI/DR/633600000012/BINU T/NWBK/bishop.thomas@nw/upi",
        // A cut surname, alone and joined with the whole one.
        "UPI/DR/633600000013/ANIL PRI/NWBK/anil@nw/upi",
        "MMT/IMPS/633600000014/rent share/Anil Priyadarshan",
        // Drivers.
        "RAJU AUTO UPI/RAJU AUT/raju@nw/fare/NWBK/633600000015/ICI",
        "UPI/DR/633600000016/MOHAN AUTO/NWBK/mohan@nw/upi",
        "MMT/IMPS/633600000017/fare/Mohan Autorickshaw",
        // A cut name, whatever it ends in.
        "UPI/DR/633600000018/KAVYA MART/NWBK/kavya@nw/upi",
        "MMT/IMPS/633600000020/fare/Kavya Martin",
        // Shops: a whole business word, and a card at a counter.
        "NILA TRADERS UPI/NILA TRAD/nila@nw/order/NWBK/633600000019/ICI",
        "POS 412345/ORRIN CORNER",
    ];
    let references: Vec<String> = (0..savings.len()).map(|n| format!("s{n}")).collect();
    let lines: Vec<(&str, &str, i64, &str)> = savings
        .iter()
        .zip(&references)
        .map(|(text, reference)| ("2026-11-03", *text, -50, reference.as_str()))
        .collect();
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &lines));
    let card = section(
        "Harbour",
        "credit_card",
        "4000XXXXXXXX5310",
        "2026-11-01",
        "2026-11-30",
        &[
            ("2026-11-05", "NILA CRAFTS BENGALURU IN", -60, "c1"),
            // Paid by UPI from the card: it may be anybody.
            ("2026-11-06", "UPI-633600000021-MEENA VELLORE IN", -70, "c2"),
        ],
    );
    w.first("card.pdf", &answer(vec![card]));
}

#[test]
fn nobody_who_may_be_a_person_is_named() {
    let ai = Arc::new(Fake::default());
    let w = World::with_ai(ai.clone());
    connect(&w);
    add_maybe_people(&w);
    turn(&w, true);
    done(&w, &ai, 1);
    assert_eq!(ai.names(0), ["Nila Crafts", "Nila Traders", "Orrin Corner"]);
    quiet();
    assert_eq!(ai.requests(), 1);
}

/// One account's card statement of these lines.
fn card_of(lines: &[&str]) -> String {
    let references: Vec<String> = (0..lines.len()).map(|n| format!("k{n}")).collect();
    let rows: Vec<(&str, &str, i64, &str)> = lines
        .iter()
        .zip(&references)
        .map(|(text, reference)| ("2026-11-05", *text, -60, reference.as_str()))
        .collect();
    answer(vec![section(
        "Harbour",
        "credit_card",
        "4000XXXXXXXX5310",
        "2026-11-01",
        "2026-11-30",
        &rows,
    )])
}

/// What is sent for a savings statement and a card statement of these lines.
fn sent_for(savings: &[&str], card: &[&str]) -> Vec<String> {
    let ai = Arc::new(Fake::default());
    let w = World::with_ai(ai.clone());
    connect(&w);
    let references: Vec<String> = (0..savings.len()).map(|n| format!("s{n}")).collect();
    let lines: Vec<(&str, &str, i64, &str)> = savings
        .iter()
        .zip(&references)
        .map(|(text, reference)| ("2026-11-03", *text, -50, reference.as_str()))
        .collect();
    w.first("nov.pdf", &harbour("2026-11-01", "2026-11-30", &lines));
    w.first("card.pdf", &card_of(card));
    turn(&w, true);
    done(&w, &ai, 1);
    ai.names(0)
}

#[test]
fn only_a_purchase_is_asked_about() {
    let sent = sent_for(
        &[
            // A bank transfer, whoever it went to.
            "NEFT-N633600000031-LUMEN TRADERS",
            "MMT/IMPS/633600000032/order/Quill Traders",
        ],
        &[
            "PRINCIPAL AMOUNT AMORTIZATION",
            "INTEREST AMOUNT AMORTIZATION",
            "OFFUS EMI PRINCIPAL ZORBA STORES",
            "INSTALMENT CONVERSION ZORBA STORES",
            "FCY MARKUP",
            "FOREIGN CURRENCY CONVERSION MARK UP",
            "IGST ON MARKUP",
            "ANNUAL FEE",
            "LOAN PROCESSING CHARGES",
            "REWARD POINTS REDEMPTION",
            "REWARD POINT ADJUSTMENT",
            "BONUS POINTS REDEMPTION",
            "IMPS TRANSFER TO SAVINGS",
            "ORRIN CORNER BENGALURU IN",
            // A shop with "point" in its name.
            "DOSA POINT BENGALURU IN",
        ],
    );
    assert_eq!(sent, ["Dosa Point", "Orrin Corner"]);
}

#[test]
fn a_medium_answer_is_only_a_suggestion_in_the_sorting_window() {
    let (w, ai) = connected();
    ai.says("Quill Agencies", "shopping", "medium");
    ai.says("Zorba Traders", "food.groceries", "low");
    ai.says("Lumen Stores", "family", "medium");
    w.first("nov.pdf", &bought(SHOPS));
    turn(&w, true);
    done(&w, &ai, 1);
    let suggested = || {
        let who = w.query("who", Value::Null);
        let names = who["names"].as_array().unwrap().clone();
        names
            .iter()
            .map(|n| {
                assert_eq!(n["guess"], Value::Null);
                (
                    n["face"]["name"].as_str().unwrap().to_owned(),
                    n["suggested"].as_str().map(str::to_owned),
                )
            })
            .collect::<Vec<_>>()
    };
    let none = |name: &str| (name.to_owned(), None);
    let shopping = ("Quill Agencies".to_owned(), Some("shopping".to_owned()));
    assert_eq!(
        suggested(),
        [
            none("Lumen Stores"),
            none("Zorba Traders"),
            shopping.clone()
        ]
    );
    // It changes nothing anywhere else.
    assert_eq!(filed(&w, "quill"), said("unsorted"));
    assert_eq!(w.overview()["who"]["guessed"], 0);
    let id = w.row("quill")["face"]["id"].clone();
    let payee = w.query("payee", json!({ "id": id }));
    assert_eq!(
        (&payee["category"], &payee["placed"], &payee["guessed"]),
        (&json!("unsorted"), &json!(false), &json!(false))
    );
    assert!(
        w.activity()
            .iter()
            .all(|e| e["title"] != "Categories guessed")
    );
    // It stays, off and restarted, and is not asked for again.
    turn(&w, false);
    turn(&w, true);
    quiet();
    assert_eq!(ai.requests(), 1);
    assert_eq!(suggested()[2], shopping);
    // Ignored once the user chooses.
    let placed = w.act("place", json!({"id": id, "category": "food"}));
    assert_eq!(suggested(), [none("Lumen Stores"), none("Zorba Traders")]);
    w.undo(&placed).unwrap();
    assert_eq!(suggested()[2], shopping);
    // And once its category is gone.
    w.act("category_remove", json!({"id": "shopping", "to": "other"}));
    assert_eq!(suggested()[2], none("Quill Agencies"));
    assert_eq!(filed(&w, "quill"), said("unsorted"));
}

#[test]
fn a_name_like_the_holders_or_a_persons_is_not_sent() {
    let sent = sent_for(
        &[
            "NEFT OF MR TARUN VELK",
            "UPI/DR/633600000041/ASHA VELLORE/NWBK/asha@nw/upi",
        ],
        &[
            "TARUN VELK BENGALURU IN",
            "VELK STORES BENGALURU IN",
            "VELLORE ASHA BOUTIQUE BENGALURU IN",
            // One word of a person's name is not that person.
            "ASHA SILKS BENGALURU IN",
        ],
    );
    assert_eq!(sent, ["Asha Silks"]);
}

#[test]
fn no_amount_or_currency_goes_with_a_name() {
    let sent = sent_for(
        &["ATM WDL HARBOUR ROAD"],
        &[
            "ZORBA DECOR USD 12.50",
            "LUMEN BOOKS EUR12,00",
            "QUILL PRESS 45",
            "USD 20.00",
            "AB 7 SGD",
        ],
    );
    assert_eq!(sent, ["Lumen Books", "Quill Press", "Zorba Decor"]);
}

/// The test above would say nothing if these were not read as shops.
#[test]
fn those_left_out_are_read_as_shops() {
    let w = maybe_people();
    // "Anil" is `ANIL PRI`, whose end reads as a company's.
    for name in [
        "Ravi K",
        "Binu T",
        "Anil",
        "Raju Auto",
        "Mohan Autorickshaw",
        "Kavya Martin",
        "Meena Vellore",
    ] {
        let rows = w.rows();
        let row = rows.iter().find(|r| r["face"]["name"] == name);
        assert_eq!(row.expect(name)["face"]["kind"], "shop", "{name}");
    }
}

#[test]
fn a_guess_takes_nothing_out_of_spent() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    w.first("nov.pdf", &bought(&SHOPS[..1]));
    turn(&w, true);
    done(&w, &ai, 1);
    let food = |counts: bool| {
        w.act(
            "category_save",
            json!({"id": "food", "new": false, "name": "Food", "colour": "gold", "icon": "fork",
                "counts": counts}),
        );
    };
    food(false);
    assert_eq!(filed(&w, "zorba"), said("unsorted"));
    assert_eq!(w.month("2026-11")["total"]["spent"], 150_000);
    food(true);
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
}

#[test]
fn only_a_confident_listed_answer_applies_and_each_shop_is_asked_once() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    ai.says("Quill Agencies", "shopping", "medium");
    ai.says("Lumen Stores", "family", "high");
    ai.says("Often Traders", "no such thing", "high");
    let mut all = SHOPS.to_vec();
    all.push(("OFTEN TRADERS", 80, "4"));
    w.first("nov.pdf", &bought(&all));
    turn(&w, true);
    done(&w, &ai, 1);
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
    for name in ["quill", "lumen", "often"] {
        assert_eq!(filed(&w, name), said("unsorted"), "{name}");
    }
    w.add(
        "dec.pdf",
        &harbour(
            "2026-12-01",
            "2026-12-20",
            &[
                ("2026-12-03", "POS 412345/QUILL AGENCIES", -40, "11"),
                ("2026-12-04", "POS 412345/NEWLY TRADERS", -50, "12"),
            ],
        ),
    );
    done(&w, &ai, 2);
    assert_eq!(ai.names(1), ["Newly Traders"]);
    turn(&w, false);
    turn(&w, true);
    quiet();
    assert_eq!(ai.requests(), 2);
}

#[test]
fn many_shops_go_in_batches() {
    let (w, ai) = connected();
    let names: Vec<String> = (0..45)
        .map(|n| {
            let letter = |n: u8| char::from(b'A' + n);
            format!("{}{}ON TRADERS", letter(n / 26), letter(n % 26))
        })
        .collect();
    let references: Vec<String> = (0..45).map(|n| n.to_string()).collect();
    let all: Vec<(&str, i64, &str)> = names
        .iter()
        .zip(&references)
        .map(|(name, reference)| (name.as_str(), 10, reference.as_str()))
        .collect();
    w.first("nov.pdf", &bought(&all));
    turn(&w, true);
    done(&w, &ai, 2);
    quiet();
    assert_eq!(ai.requests(), 2);
    assert_eq!((ai.names(0).len(), ai.names(1).len()), (40, 5));
}

#[test]
fn the_users_word_and_a_note_come_before_a_guess() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "shopping", "high");
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-03", "POS 412345/ZORBA TRADERS", -1_500, "1"),
                (
                    "2026-11-04",
                    "UPI/DR/633600000002/ZORBA TRADERS/NWBK/zorba@nw/gym",
                    -700,
                    "633600000002",
                ),
            ],
        ),
    );
    turn(&w, true);
    done(&w, &ai, 1);
    let rows = w.rows();
    let of = |amount: i64| {
        let row = rows.iter().find(|r| r["amount"] == amount).unwrap();
        (
            row["category"].as_str().unwrap().to_owned(),
            row["guessed"].as_bool().unwrap(),
        )
    };
    assert_eq!(of(150_000), guessed("shopping"));
    assert_eq!(of(70_000), said("leisure.gym"));
    let payee = w.row("zorba")["face"]["id"].clone();
    w.act("place", json!({"id": payee, "category": "food"}));
    assert_eq!(filed(&w, "zorba"), said("food"));
    let one = w.query("payee", json!({ "id": payee }));
    assert_eq!(
        (&one["guessed"], &one["placed"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn a_large_guess_is_asked_about_until_confirmed() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    ai.says("Quill Agencies", "shopping", "high");
    w.first("nov.pdf", &bought(&SHOPS[..2]));
    turn(&w, true);
    done(&w, &ai, 1);
    let who = w.query("who", Value::Null);
    let names = who["names"].as_array().unwrap();
    // ₹1,500 is asked about, ₹300 is not.
    assert_eq!(names.len(), 1);
    assert_eq!(names[0]["face"]["name"], "Zorba Traders");
    assert_eq!(names[0]["guess"], "food.groceries");
    assert_eq!(w.overview()["who"]["count"], 1);
    let payee = w.query("payee", json!({"id": names[0]["face"]["id"]}));
    assert_eq!(payee["category"], "food.groceries");
    assert_eq!(payee["guessed"], true);
    let confirmed = w.act(
        "place",
        json!({"id": names[0]["face"]["id"], "category": "food.groceries"}),
    );
    assert_eq!(filed(&w, "zorba"), said("food.groceries"));
    assert_eq!(w.query("who", Value::Null)["names"], json!([]));
    // Taken back, it is a guess again.
    w.undo(&confirmed).unwrap();
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
}

#[test]
fn activity_says_how_many_and_undo_takes_them_back_for_good() {
    let (mut w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    ai.says("Quill Agencies", "shopping", "high");
    w.first("nov.pdf", &bought(SHOPS));
    turn(&w, true);
    done(&w, &ai, 1);
    let entry = w.entry("Categories guessed");
    assert_eq!(entry["detail"], "2 shops");
    turn(&w, false);
    w.restart();
    // A guess outlives the setting and a restart.
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
    w.call("undo", json!({"undo": entry["undo"]})).unwrap();
    assert_eq!(filed(&w, "zorba"), said("unsorted"));
    turn(&w, true);
    quiet();
    assert_eq!(ai.requests(), 1);
}

#[test]
fn a_failure_is_said_and_tried_again_later() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    ai.fails.store(true, Ordering::SeqCst);
    w.first("nov.pdf", &bought(&SHOPS[..1]));
    turn(&w, true);
    done(&w, &ai, 1);
    assert_eq!(
        w.overview()["guessing"]["trouble"],
        "The usage limit was reached."
    );
    assert_eq!(
        w.entry("Categories not guessed")["detail"],
        "The usage limit was reached."
    );
    w.add(
        "dec.pdf",
        &harbour(
            "2026-12-01",
            "2026-12-20",
            &[("2026-12-04", "POS 412345/NEWLY TRADERS", -50, "12")],
        ),
    );
    quiet();
    assert_eq!(ai.requests(), 1);
    ai.fails.store(false, Ordering::SeqCst);
    w.later.fetch_add(3_601, Ordering::SeqCst);
    done(&w, &ai, 2);
    assert_eq!(ai.names(1), ["Newly Traders", "Zorba Traders"]);
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
    assert_eq!(w.overview()["guessing"]["trouble"], Value::Null);
}

#[test]
fn an_answer_that_is_no_answer_is_a_failure() {
    let (w, ai) = connected();
    ai.garbled.store(true, Ordering::SeqCst);
    w.first("nov.pdf", &bought(SHOPS));
    turn(&w, true);
    done(&w, &ai, 1);
    assert_eq!(
        w.overview()["guessing"]["trouble"],
        "The answer could not be used."
    );
    quiet();
    assert_eq!(ai.requests(), 1);
}

#[test]
fn with_no_connection_it_says_so_and_does_nothing() {
    let ai = Arc::new(Fake::default());
    let w = World::with_ai(ai.clone());
    w.first("nov.pdf", &bought(SHOPS));
    turn(&w, true);
    quiet();
    assert_eq!(ai.requests(), 0);
    let trouble = w.overview()["guessing"]["trouble"].clone();
    assert!(trouble.as_str().unwrap().contains("AI"), "{trouble}");
    assert!(
        w.activity()
            .iter()
            .all(|e| e["title"] != "Categories not guessed")
    );
}

#[test]
fn nothing_waits_while_ai_is_asked_and_turning_it_off_drops_the_answer() {
    let (w, ai) = connected();
    ai.says("Zorba Traders", "food.groceries", "high");
    ai.hold.store(true, Ordering::SeqCst);
    w.first("nov.pdf", &bought(SHOPS));
    turn(&w, true);
    w.until("the request", || ai.requests() == 1);
    // The module answers meanwhile.
    assert_eq!(w.overview()["guessing"]["asking"], true);
    assert_eq!(filed(&w, "zorba"), said("unsorted"));
    turn(&w, false);
    w.until("it to stop", || w.overview()["guessing"]["asking"] == false);
    ai.hold.store(false, Ordering::SeqCst);
    quiet();
    assert_eq!(filed(&w, "zorba"), said("unsorted"));
    // What was never answered is asked again.
    turn(&w, true);
    done(&w, &ai, 2);
    assert_eq!(filed(&w, "zorba"), guessed("food.groceries"));
}
