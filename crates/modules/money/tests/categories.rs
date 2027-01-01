//! Categories and their subcategories: the ones there are, the user's own, what the views say of
//! them, the move from the old list, and who is still to be placed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{World, harbour};
use rusqlite::Connection;
use serde_json::{Value, json};

fn categories(w: &World) -> Vec<Value> {
    w.overview()["categories"].as_array().unwrap().clone()
}

fn category(w: &World, id: &str) -> Option<Value> {
    categories(w).into_iter().find(|c| c["id"] == id)
}

/// `id name parent colour`, and `off` where it does not count.
fn said(c: &Value) -> String {
    let parent = c["parent"].as_str().unwrap_or("-");
    let off = if c["counts"] == false { " off" } else { "" };
    format!("{} {} {parent} {}{off}", c["id"], c["name"], c["colour"]).replace('"', "")
}

fn named(w: &World, id: &str) -> String {
    category(w, id).map_or_else(String::new, |c| said(&c))
}

#[test]
fn the_categories_are_a_list_of_two_levels() {
    let w = World::new();
    let all: Vec<String> = categories(&w)
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect();
    let expected = "food food.groceries food.eating_out food.delivery \
        home home.rent home.domestic_help home.electricity home.gas home.water \
        bills bills.mobile bills.internet bills.subscriptions \
        transport transport.fuel transport.cabs transport.tolls \
        trips trips.trains trips.bus trips.flights trips.hotels \
        shopping health health.pharmacy health.doctor \
        leisure leisure.sports leisure.gym leisure.movies leisure.events \
        insurance loans investments investments.mutual_funds investments.stocks \
        family people people.friends other other.cash other.charges other.taxes unsorted";
    assert_eq!(all, expected.split_whitespace().collect::<Vec<_>>());
    for (id, expected) in [
        ("food", "food Food - gold"),
        ("food.delivery", "food.delivery Delivery food gold"),
        ("bills", "bills Bills - cyan"),
        ("trips", "trips Travel - brown"),
        ("transport", "transport Transport - teal"),
        ("leisure.gym", "leisure.gym Gym leisure lime"),
        ("insurance", "insurance Insurance - slate"),
        ("people.friends", "people.friends Friends people violet"),
    ] {
        assert_eq!(named(&w, id), expected);
    }
}

fn save(id: &str, new: bool, name: &str, parent: Option<&str>, counts: bool) -> Value {
    json!({"id": id, "new": new, "name": name, "colour": "orange", "icon": "heart",
        "counts": counts, "parent": parent})
}

#[test]
fn a_subcategory_is_added_moved_and_kept_to_two_levels() {
    let w = World::new();
    w.act(
        "category_save",
        save("mum", true, "Mum", Some("family"), true),
    );
    assert_eq!(named(&w, "mum"), "mum Mum family orange");
    let ids: Vec<Value> = categories(&w).iter().map(|c| c["id"].clone()).collect();
    let family = ids.iter().position(|id| id == "family").unwrap();
    assert_eq!(ids[family + 1], "mum", "under its category");
    // A shipped one is edited by its id.
    w.act(
        "category_save",
        save("food.delivery", false, "Take away", Some("food"), true),
    );
    for (input, words) in [
        (save("a", true, "A", Some("mum"), true), "two levels"),
        (save("a", true, "A", Some("nowhere"), true), "not here"),
        (save("a", true, "A", Some("unsorted"), true), "not here"),
        (save("mum", false, "Mum", Some("mum"), true), "two levels"),
        (
            save("food", false, "Food", Some("home"), true),
            "two levels",
        ),
        (save("a", true, "mum", None, true), "that name"),
    ] {
        let refused = w.try_act("category_save", input).unwrap_err();
        assert!(refused.to_string().contains(words), "{refused}");
    }
    // Only a top one says whether it counts, for all under it.
    w.act(
        "category_save",
        save("family", false, "Family", None, false),
    );
    assert_eq!(named(&w, "mum"), "mum Mum family orange off");
    w.act("category_save", save("mum", false, "Mum", None, true));
    assert_eq!(named(&w, "mum"), "mum Mum - orange");
}

#[test]
fn a_new_colour_is_taken_by_the_subcategories_that_had_the_old() {
    let w = World::new();
    let colour = |id: &str, colour: &str, parent: Option<&str>| {
        let name = category(&w, id).unwrap()["name"].clone();
        w.act(
            "category_save",
            json!({"id": id, "new": false, "name": name, "colour": colour, "icon": "fork",
                "counts": true, "parent": parent}),
        )
    };
    colour("food.delivery", "red", Some("food"));
    colour("food", "teal", None);
    assert_eq!(
        named(&w, "food.groceries"),
        "food.groceries Groceries food teal"
    );
    assert_eq!(
        named(&w, "food.delivery"),
        "food.delivery Delivery food red"
    );
}

fn three_shops() -> World {
    let w = World::new();
    w.first(
        "nov.pdf",
        &harbour(
            "2026-11-01",
            "2026-11-30",
            &[
                ("2026-11-03", "POS 412345/ZORBA TRADERS", -700, "1"),
                ("2026-11-04", "POS 412345/QUILL PAPER CO", -900, "2"),
                ("2026-11-05", "POS 412345/OFTEN STORES", -100, "3"),
                ("2026-11-06", "POS 412345/LUMEN AGENCIES", -50, "4"),
            ],
        ),
    );
    w
}

fn place(w: &World, name: &str, category: &str) {
    let id = w.row(name)["face"]["id"].clone();
    w.act("place", json!({"id": id, "category": category}));
}

fn filed(w: &World) {
    place(w, "ZORBA", "food.delivery");
    place(w, "QUILL", "food.groceries");
    place(w, "OFTEN", "food");
}

#[test]
fn views_group_by_category_and_break_it_down() {
    let w = three_shops();
    filed(&w);
    let month = w.month("2026-11");
    let food = &month["categories"][0];
    assert_eq!(
        (&food["category"], &food["amount"], &food["payments"]),
        (&json!("food"), &json!(170_000), &json!(3))
    );
    let subs: Vec<(&Value, &Value)> = food["subcategories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (&s["category"], &s["amount"]))
        .collect();
    assert_eq!(
        subs,
        [
            (&json!("food.groceries"), &json!(90_000)),
            (&json!("food.delivery"), &json!(70_000)),
        ]
    );
    assert_eq!(
        month["total"]["parts"][0],
        json!({"category": "food", "amount": 170_000})
    );
    // Opened, a category names who got its own payments, and each subcategory its own.
    let paid = |c: &Value| {
        let all = c["payees"].as_array().unwrap();
        all.iter().map(|p| p["amount"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(paid(food), [json!(10_000)]);
    assert_eq!(paid(&food["subcategories"][0]), [json!(90_000)]);
    // The most used are of placed payees, shops and people apart.
    let most = w.overview()["used"].clone();
    assert_eq!(
        most["shops"],
        json!(["food", "food.delivery", "food.groceries"])
    );
    assert_eq!(most["people"], json!([]));
    // A row and a payee say the most exact one.
    assert_eq!(w.row("ZORBA")["category"], "food.delivery");
    for (input, count) in [
        (json!({"category": "food"}), 3),
        (json!({"category": "food.delivery"}), 1),
        (json!({"search": "food"}), 3),
        (json!({"search": "delivery"}), 1),
    ] {
        assert_eq!(w.list(input.clone())["count"], count, "{input}");
    }
    let uses = w.holdings()["categories"].clone();
    let count = |id: &str| {
        let mut all = uses.as_array().unwrap().iter();
        let found = all.find(|u| u["category"]["id"] == id).unwrap();
        (found["payees"].clone(), found["transactions"].clone())
    };
    assert_eq!(count("food"), (json!(3), json!(3)));
    assert_eq!(count("food.delivery"), (json!(1), json!(1)));
    let home = w.call("home", Value::Null).unwrap();
    let bar = &home["figures"][0]["figure"]["bar"]["segments"];
    assert_eq!(bar[0]["label"], "Food");
    assert_eq!(bar[0]["display"], "₹1,700");
    let account = w.overview()["accounts"][0]["id"].clone();
    let page = w.query(
        "account",
        json!({"id": account, "kind": "custom",
            "span": {"from": "2026-11-01", "to": "2026-11-30"}}),
    );
    assert_eq!(page["categories"][0]["category"], "food");
    assert_eq!(page["categories"][0]["amount"], 170_000);
    assert_eq!(
        page["categories"][0]["subcategories"][1]["category"],
        "food.delivery"
    );
}

#[test]
fn removing_a_category_takes_its_subcategories_and_all_goes_to_one_place() {
    let w = three_shops();
    filed(&w);
    let refused = w
        .try_act(
            "category_remove",
            json!({"id": "food", "to": "food.delivery"}),
        )
        .unwrap_err();
    assert!(refused.to_string().contains("where its payments go"));
    let removed = w.act("category_remove", json!({"id": "food", "to": "shopping"}));
    for name in ["ZORBA", "QUILL", "OFTEN"] {
        assert_eq!(w.row(name)["category"], "shopping", "{name}");
    }
    assert!(categories(&w).iter().all(|c| c["parent"] != "food"));
    assert!(category(&w, "food").is_none());
    w.undo(&removed).unwrap();
    assert_eq!(w.row("ZORBA")["category"], "food.delivery");
    assert_eq!(
        named(&w, "food.delivery"),
        "food.delivery Delivery food gold"
    );
    // A subcategory alone.
    w.act(
        "category_remove",
        json!({"id": "food.delivery", "to": "food"}),
    );
    assert_eq!(w.row("ZORBA")["category"], "food");
    assert_eq!(w.row("QUILL")["category"], "food.groceries");
}

#[test]
fn a_category_added_is_not_undone_from_under_its_subcategory() {
    let w = World::new();
    let pets = w.act("category_save", save("pets", true, "Pets", None, true));
    w.act(
        "category_save",
        save("cat", true, "Cat", Some("pets"), true),
    );
    let refused = w.undo(&pets).unwrap_err();
    assert!(refused.to_string().contains("subcategories"), "{refused}");
}

#[test]
fn who_lists_every_unplaced_payee_of_all_time() {
    let w = World::new();
    let old = [("2025-03-03", "POS 412345/OLD AGENCIES", -40_000, "900")];
    w.first("old.pdf", &harbour("2025-03-01", "2025-03-31", &old));
    let names = [
        "ALDER", "BIRCH", "CEDAR", "DAHLIA", "ELDER", "FERN", "GORSE", "HAZEL", "IRIS", "JUNIPER",
        "KOWHAI", "LARCH",
    ];
    let texts: Vec<String> = names
        .iter()
        .map(|n| format!("POS 412345/{n} TRADERS"))
        .collect();
    let references: Vec<String> = (0..names.len()).map(|n| format!("{n}")).collect();
    let lines: Vec<(&str, &str, i64, &str)> = texts
        .iter()
        .zip(&references)
        .zip(1..)
        .map(|((text, reference), n)| ("2026-11-03", text.as_str(), -n, reference.as_str()))
        .collect();
    w.add("nov.pdf", &harbour("2026-11-01", "2026-11-30", &lines));
    let who = w.query("who", Value::Null);
    let all = who["names"].as_array().unwrap();
    assert_eq!(all.len(), 13);
    assert_eq!(all[0]["total"], 4_000_000);
    assert_eq!(all[0]["since"], "2025-03");
    assert_eq!(all[12]["total"], 100);
    assert_eq!(w.overview()["who"]["count"], 13);
}

// ---------- the move from the old list ----------

const OLD: [(&str, &str, &str, &str); 10] = [
    ("family", "Family", "orange", "heart"),
    ("home", "Home and bills", "blue", "house"),
    ("groceries", "Groceries", "green", "basket"),
    ("eating_out", "Eating out", "gold", "fork"),
    ("travel", "Travel and transport", "teal", "train"),
    ("shopping", "Shopping", "pink", "bag"),
    ("friends", "Friends and others", "violet", "people"),
    ("loans", "Loans", "red", "bank"),
    ("investments", "Investments", "indigo", "rising"),
    ("other", "Other", "grey", "dots"),
];

fn database(w: &World) -> Connection {
    Connection::open(w.data().join("money.db")).unwrap()
}

/// Holds the old ten categories, as a database from before them all does, but not yet due to be
/// moved.
fn with_the_old_list(w: &mut World) {
    let db = database(w);
    db.execute("DELETE FROM thing WHERE kind = 'category'", [])
        .unwrap();
    for (order, (id, name, colour, icon)) in OLD.iter().enumerate() {
        let data = json!({"id": id, "name": name, "colour": colour, "icon": icon,
            "counts": true, "order": order});
        db.execute(
            "INSERT INTO thing (kind, id, data) VALUES ('category', ?1, ?2)",
            [(*id).to_owned(), data.to_string()],
        )
        .unwrap();
    }
    drop(db);
    w.restart();
}

/// Starts again as the new version does on such a database.
fn moved(w: &mut World) {
    database(w)
        .execute("DELETE FROM meta WHERE key = 'subcategories'", [])
        .unwrap();
    w.restart();
}

fn old_save(id: &str, name: &str, colour: &str, icon: &str, counts: bool) -> Value {
    json!({"id": id, "new": false, "name": name, "colour": colour, "icon": icon,
        "counts": counts})
}

#[test]
fn the_old_list_becomes_the_new_one_and_choices_follow() {
    let fresh = World::new();
    let mut w = three_shops();
    with_the_old_list(&mut w);
    place(&w, "ZORBA", "groceries");
    place(&w, "QUILL", "travel");
    place(&w, "OFTEN", "friends");
    place(&w, "LUMEN", "eating_out");
    moved(&mut w);
    let now: Vec<String> = categories(&w).iter().map(said).collect();
    assert_eq!(now, categories(&fresh).iter().map(said).collect::<Vec<_>>());
    for (name, id) in [
        ("ZORBA", "food.groceries"),
        ("QUILL", "transport"),
        ("OFTEN", "people.friends"),
        ("LUMEN", "food.eating_out"),
    ] {
        assert_eq!(w.row(name)["category"], id, "{name}");
    }
    // Only once: what the user does afterwards stays.
    w.act("category_remove", json!({"id": "insurance", "to": "other"}));
    w.restart();
    assert!(category(&w, "insurance").is_none());
}

#[test]
fn what_the_user_made_or_changed_is_kept() {
    let mut w = three_shops();
    with_the_old_list(&mut w);
    w.act(
        "category_save",
        old_save("home", "House", "teal", "house", true),
    );
    w.act(
        "category_save",
        old_save("groceries", "Kirana", "pink", "paw", true),
    );
    w.act(
        "category_save",
        old_save("eating_out", "Eating out", "gold", "fork", false),
    );
    w.act(
        "category_save",
        old_save("travel", "Travel and transport", "teal", "train", false),
    );
    w.act(
        "category_save",
        json!({"id": "c1", "new": true, "name": "Rent", "colour": "red", "icon": "paw",
            "counts": true}),
    );
    w.act("category_remove", json!({"id": "shopping", "to": "other"}));
    place(&w, "ZORBA", "eating_out");
    place(&w, "QUILL", "c1");
    moved(&mut w);
    for (id, expected) in [
        ("home", "home House - teal"),
        ("food.groceries", "food.groceries Kirana food pink"),
        ("eating_out", "eating_out Eating out - gold off"),
        ("transport", "transport Transport - teal off"),
        ("transport.cabs", "transport.cabs Cabs transport teal off"),
        ("trips", "trips Travel - brown off"),
        ("c1", "c1 Rent - red"),
        ("home.rent", ""),
        ("food.eating_out", ""),
        ("shopping", ""),
        ("groceries", ""),
    ] {
        assert_eq!(named(&w, id), expected, "{id}");
    }
    assert_eq!(w.row("ZORBA")["category"], "eating_out");
    assert_eq!(w.row("QUILL")["category"], "c1");
}

#[test]
fn undo_of_a_change_made_before_the_move_still_works() {
    let mut w = three_shops();
    with_the_old_list(&mut w);
    let renamed = w.act(
        "category_save",
        old_save("groceries", "Kirana", "green", "basket", true),
    );
    let home = w.act(
        "category_save",
        old_save("home", "Home and bills", "teal", "house", true),
    );
    moved(&mut w);
    // A colour the user left as it was is the new one's.
    assert_eq!(
        named(&w, "food.groceries"),
        "food.groceries Kirana food gold"
    );
    assert_eq!(named(&w, "home"), "home Home - teal");
    w.undo(&renamed).unwrap();
    assert_eq!(
        named(&w, "food.groceries"),
        "food.groceries Groceries food gold"
    );
    assert!(category(&w, "groceries").is_none());
    w.undo(&home).unwrap();
    assert_eq!(named(&w, "home"), "home Home - blue");
}
