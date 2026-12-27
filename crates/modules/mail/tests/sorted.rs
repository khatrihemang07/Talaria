//! Folders, records and what the user does with them, driven through `api::dispatch`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use talaria_core::{Caller, ErrorCode, api};

const BANK: &str = "Copperleaf Bank <cards@copperleaf.example>";

fn mail(id: &str, thread: &str, from: &str, subject: &str) -> Message {
    Message::new(id, thread, from, subject, "Hello from the invented world.")
}

fn bill(n: i64) -> Message {
    mail(
        &format!("m{n}"),
        &format!("t{n}"),
        BANK,
        &format!("Card statement {n}"),
    )
    .ago(n * 10)
}

/// Connected, with sorting turned on.
fn sorted(messages: Vec<Message>) -> World {
    let world = World::connected(messages);
    world.act("sorting_on", Value::Null);
    world
}

fn place(world: &World, id: &str, reading: Value) {
    world.act("test_place", json!({"id": id, "reading": reading}));
}

fn section(world: &World, id: &str, section: &str) {
    place(world, id, json!({"section": section}));
}

fn ids(items: &Value) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().into())
        .collect()
}

/// The ids in a section or a folder without sections.
fn within(world: &World, id: &str) -> Vec<String> {
    let folder = id.split('/').next().unwrap();
    let view = world.query("folder", json!({ "id": folder }));
    let sections = view["sections"].as_array().unwrap();
    let found = sections.iter().find(|s| s["id"] == id).unwrap();
    ids(&found["items"])
}

/// The folder sections that list a conversation.
fn places(world: &World, id: &str) -> Vec<String> {
    let overview = world.query("overview", Value::Null);
    let mut found = Vec::new();
    for folder in overview["folders"].as_array().unwrap() {
        let view = world.query("folder", json!({"id": folder["id"]}));
        for section in view["sections"].as_array().unwrap() {
            if ids(&section["items"]).iter().any(|i| i == id) {
                found.push(section["id"].as_str().unwrap().into());
            }
        }
    }
    found
}

fn needs(world: &World) -> Vec<String> {
    ids(&world.query("inbox", Value::Null)["needs"])
}

/// What lies in no folder: unsure, or not read yet.
fn unsure(world: &World) -> Vec<String> {
    let inbox = world.query("inbox", Value::Null);
    let mut found = ids(&inbox["unreadYet"]);
    found.extend(ids(&inbox["unsortedYet"]));
    found.extend(ids(&inbox["unsure"]));
    found
}

fn record(world: &World, id: &str) -> Value {
    world.conversation(id)["record"].clone()
}

fn need(say: &str, by: &str) -> Value {
    json!({"why": "job", "say": say, "by": by})
}

fn labels(world: &World, mail: &str) -> Vec<String> {
    let mut labels = world.google().labels_of(mail);
    labels.sort();
    labels
}

fn labelled(world: &World, mail: &str, wanted: &[&str]) {
    until(|| (labels(world, mail) == wanted).then_some(()));
}

fn starred(world: &World, id: &str) -> bool {
    let page = world.query("list", json!({"place": "starred"}));
    ids(&page["items"]).iter().any(|i| i == id)
}

#[test]
fn until_sorting_is_on_the_inbox_is_a_plain_list() {
    let world = World::connected(vec![bill(1)]);
    section(&world, "t1", "banking/to-pay");
    assert_eq!(unsure(&world), ["t1"]);
    let inbox = world.query("inbox", Value::Null);
    assert_eq!(inbox["unsure"][0]["headline"], "Card statement 1");
    assert_eq!(world.query("overview", Value::Null)["folders"], json!([]));
    assert_eq!(record(&world, "t1"), Value::Null);
    let sorting = world.query("sorting", Value::Null);
    assert_eq!(sorting["folders"][1]["count"], 1);
    let on = world.act("sorting_on", Value::Null);
    assert_eq!(unsure(&world), Vec::<String>::new());
    world.undo(&on).unwrap();
    assert_eq!(unsure(&world), ["t1"]);
}

#[test]
fn the_starting_folders_are_there() {
    let world = sorted(vec![bill(1)]);
    let folders = world.query("overview", Value::Null)["folders"].clone();
    assert_eq!(
        ids(&folders),
        [
            "jobs", "banking", "shopping", "travel", "accounts", "people", "reading", "social"
        ]
    );
    assert_eq!(
        ids(&folders[1]["sections"]),
        [
            "banking/to-pay",
            "banking/payments",
            "banking/statements",
            "banking/investments",
            "banking/offers"
        ]
    );
    assert_eq!(folders[1]["sections"][4]["folded"], true);
    assert_eq!(folders[5]["sections"], json!([]));
}

#[test]
fn a_reading_places_a_conversation_in_one_place_only() {
    let world = sorted(vec![bill(1)]);
    assert_eq!(unsure(&world), ["t1"]);
    place(
        &world,
        "t1",
        json!({"section": "banking/to-pay", "headline": "Card bill", "detail": "Due soon",
               "who": "Copperleaf", "facts": [["Amount", "₹18,240"]],
               "need": {"why": "money", "say": "Due 5 January", "by": "2027-01-05"}}),
    );
    assert_eq!(places(&world, "t1"), ["banking/to-pay"]);
    assert_eq!(needs(&world), ["t1"]);
    assert_eq!(unsure(&world), Vec::<String>::new());
    let item = world.query("inbox", Value::Null)["needs"][0].clone();
    assert_eq!(item["headline"], "Card bill");
    assert_eq!(item["amount"], "₹18,240");
    assert_eq!(item["big"]["over"], "Due 5 January");
    assert_eq!(item["place"], "banking/to-pay");
    assert_eq!(item["domain"], "copperleaf.example");
    section(&world, "t1", "banking/offers");
    assert_eq!(places(&world, "t1"), ["banking/offers"]);
    // A folder with sections and one there is not are both unsure.
    section(&world, "t1", "banking");
    assert_eq!(unsure(&world), ["t1"]);
    section(&world, "t1", "gardening");
    assert_eq!(unsure(&world), ["t1"]);
}

#[test]
fn the_first_to_answer_wins() {
    let world = sorted(vec![bill(1)]);
    place(
        &world,
        "t1",
        json!({"section": "banking/statements", "source": "rule"}),
    );
    // AI does not undo a rule about the same mail.
    section(&world, "t1", "banking/offers");
    assert_eq!(places(&world, "t1"), ["banking/statements"]);
    world.act(
        "move",
        json!({"ids": ["t1"], "section": "reading", "only": true}),
    );
    place(
        &world,
        "t1",
        json!({"section": "accounts/codes", "source": "codes"}),
    );
    assert_eq!(places(&world, "t1"), ["reading"]);
    assert_eq!(record(&world, "t1")["how"], "user");
}

#[test]
fn a_code_wins_over_a_correction_which_wins_over_a_rule() {
    let world = sorted(vec![bill(1), bill(2), bill(3)]);
    world.act(
        "move",
        json!({"ids": ["t1"], "section": "banking/statements", "only": false}),
    );
    place(
        &world,
        "t2",
        json!({"section": "banking/to-pay", "source": "rule"}),
    );
    assert_eq!(places(&world, "t2"), ["banking/statements"]);
    place(
        &world,
        "t3",
        json!({"section": "accounts/codes", "source": "codes"}),
    );
    assert_eq!(places(&world, "t3"), ["accounts/codes"]);
}

#[test]
fn moving_takes_along_the_same_sort_and_nothing_else_from_that_sender() {
    let world = sorted(vec![
        bill(1),
        bill(2),
        mail("m3", "t3", BANK, "A loan for you").ago(30),
        mail(
            "m4",
            "t4",
            "Other <other@lumen.example>",
            "Card statement 9",
        )
        .ago(40),
    ]);
    let moved = world.act(
        "move",
        json!({"ids": ["t1"], "section": "banking/statements", "only": false}),
    );
    assert_eq!(moved["message"], "Moved to Statements. 1 more like it too.");
    assert_eq!(within(&world, "banking/statements"), ["t1", "t2"]);
    assert_eq!(unsure(&world), ["t3", "t4"]);
    // Mail that comes later goes there too.
    world.google().add(bill(5).ago(1));
    world.check_until(|| (within(&world, "banking/statements").len() == 3).then_some(()));
    assert_eq!(within(&world, "banking/statements"), ["t5", "t1", "t2"]);
    world.undo(&moved).unwrap();
    assert_eq!(within(&world, "banking/statements"), ["t5"]);
    world.google().add(bill(6).ago(0));
    world.check_until(|| (unsure(&world).len() == 5).then_some(()));
}

#[test]
fn moving_only_these_writes_no_correction() {
    let world = sorted(vec![bill(1), bill(2)]);
    let moved = world.act(
        "move",
        json!({"ids": ["t1"], "section": "banking/statements", "only": true}),
    );
    assert_eq!(moved["message"], "Moved to Statements.");
    assert_eq!(within(&world, "banking/statements"), ["t1"]);
    assert_eq!(unsure(&world), ["t2"]);
    world.google().add(bill(3).ago(1));
    world.check_until(|| (unsure(&world) == ["t3", "t2"]).then_some(()));
    let refused = world
        .try_act(
            "move",
            json!({"ids": ["t2"], "section": "banking", "only": true}),
        )
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
}

#[test]
fn done_archives_in_gmail_and_undo_brings_back_both() {
    let mut world = sorted(vec![bill(1), bill(2)]);
    place(
        &world,
        "t1",
        json!({"section": "jobs/to-do", "need": need("Reply", "2026-12-29")}),
    );
    let done = world.act("done", json!({"ids": ["t1"]}));
    assert_eq!(done["message"], "Done.");
    assert_eq!(needs(&world), Vec::<String>::new());
    assert_eq!(record(&world, "t1")["done"], true);
    labelled(&world, "m1", &["UNREAD"]);
    assert_eq!(labels(&world, "m2"), ["INBOX", "UNREAD"]);
    world.start();
    world.undo(&done).unwrap();
    assert_eq!(needs(&world), ["t1"]);
    labelled(&world, "m1", &["INBOX", "UNREAD"]);
    assert!(world.undo(&done).is_err());
}

#[test]
fn a_done_need_comes_back_only_with_a_new_ask() {
    let world = sorted(vec![bill(1).ago(100)]);
    let asked = json!({"section": "jobs/to-do", "need": need("Take the test", "2026-12-29")});
    place(&world, "t1", asked.clone());
    world.act("done", json!({"ids": ["t1"]}));
    place(&world, "t1", asked.clone());
    assert_eq!(needs(&world), Vec::<String>::new());
    // A reminder asks for the same.
    world
        .google()
        .add(mail("m2", "t1", BANK, "Reminder").ago(50));
    world.check_until(|| (world.conversation("t1")["messages"][1].is_object()).then_some(()));
    place(&world, "t1", asked);
    assert_eq!(needs(&world), Vec::<String>::new());
    world
        .google()
        .add(mail("m3", "t1", BANK, "Next step").ago(1));
    world.check_until(|| (world.conversation("t1")["messages"][2].is_object()).then_some(()));
    place(
        &world,
        "t1",
        json!({"section": "jobs/to-do", "need": need("Choose a time", "2026-12-30")}),
    );
    assert_eq!(needs(&world), ["t1"]);
    assert_eq!(record(&world, "t1")["done"], false);
}

#[test]
fn needs_are_soonest_first_and_over_when_their_time_has_passed() {
    let world = sorted(vec![bill(1), bill(2), bill(3), bill(4)]);
    place(&world, "t1", json!({"need": need("Later", "2027-01-09")}));
    place(
        &world,
        "t2",
        json!({"need": need("Sooner", "2026-12-28T09:00")}),
    );
    place(&world, "t3", json!({"need": need("Gone", "2026-12-20")}));
    place(
        &world,
        "t4",
        json!({"need": {"why": "money", "say": "Overdue", "by": "2026-12-20"}}),
    );
    assert_eq!(needs(&world), ["t4", "t2", "t1"]);
}

#[test]
fn archive_and_to_inbox_take_many_in_one_call_and_are_undone() {
    let world = sorted(vec![bill(1), bill(2)]);
    let archived = world.act("archive", json!({"ids": ["t1", "t2"]}));
    assert_eq!(archived["message"], "Archived: 2 of them.");
    labelled(&world, "m1", &["UNREAD"]);
    labelled(&world, "m2", &["UNREAD"]);
    assert_eq!(world.google().count("messages/batchModify"), 1);
    assert_eq!(unsure(&world), Vec::<String>::new());
    let back = world.act("to_inbox", json!({"ids": ["t1"]}));
    labelled(&world, "m1", &["INBOX", "UNREAD"]);
    world.undo(&back).unwrap();
    labelled(&world, "m1", &["UNREAD"]);
    world.undo(&archived).unwrap();
    labelled(&world, "m2", &["INBOX", "UNREAD"]);
}

#[test]
fn an_undo_after_gmail_refused_changes_nothing_there() {
    let world = sorted(vec![bill(1)]);
    world
        .google()
        .failures
        .push_back(("batchModify".into(), 400, "{}".into()));
    let archived = world.act("archive", json!({"ids": ["t1"]}));
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be changed".into())
            .then_some(())
    });
    assert_eq!(unsure(&world), ["t1"]);
    world.undo(&archived).unwrap();
    assert_eq!(unsure(&world), ["t1"]);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(world.google().count("batchModify"), 1);
    assert_eq!(labels(&world, "m1"), ["INBOX", "UNREAD"]);
}

#[test]
fn star_and_unread_reach_gmail_and_are_undone_after_a_restart() {
    let mut world = sorted(vec![bill(1).labels(&["INBOX"])]);
    let star = world.act("star", json!({"ids": ["t1"], "on": true}));
    let unread = world.act("unread", json!({"ids": ["t1"], "on": true}));
    assert!(starred(&world, "t1"));
    labelled(&world, "m1", &["INBOX", "STARRED", "UNREAD"]);
    world.start();
    assert!(starred(&world, "t1"));
    world.undo(&star).unwrap();
    world.undo(&unread).unwrap();
    assert!(!starred(&world, "t1"));
    labelled(&world, "m1", &["INBOX"]);
    let read = world.act("unread", json!({"ids": ["t1"], "on": false}));
    assert_eq!(read["undo"], Value::Null, "it was read already");
}

#[test]
fn trash_leaves_what_is_held_and_undo_or_restore_brings_it_back() {
    let mut world = sorted(vec![bill(1), bill(2)]);
    let trashed = world.act("trash", json!({"ids": ["t1"]}));
    assert_eq!(trashed["message"], "Moved to the trash.");
    assert_eq!(world.ids("all"), ["t2"]);
    assert_eq!(unsure(&world), ["t2"]);
    until(|| (world.google().count("threads/t1/trash") == 1).then_some(()));
    labelled(&world, "m1", &["INBOX", "TRASH", "UNREAD"]);
    until(|| {
        world
            .try_call(
                "module_query",
                json!({"module": "mail", "name": "conversation", "input": {"id": "t1"}}),
            )
            .err()
    });
    world.start();
    world.undo(&trashed).unwrap();
    until(|| (world.ids("all") == ["t1", "t2"]).then_some(()));
    labelled(&world, "m1", &["INBOX", "UNREAD"]);
    world.act("trash", json!({"ids": ["t1"]}));
    until(|| (labels(&world, "m1").contains(&"TRASH".into())).then_some(()));
    let restored = world.act("restore", json!({"ids": ["t1"]}));
    until(|| (world.ids("all") == ["t1", "t2"]).then_some(()));
    world.undo(&restored).unwrap();
    assert_eq!(world.ids("all"), ["t2"]);
    until(|| (labels(&world, "m1").contains(&"TRASH".into())).then_some(()));
}

#[test]
fn a_trash_gmail_refuses_shows_the_conversation_again() {
    let world = sorted(vec![bill(1)]);
    world
        .google()
        .failures
        .push_back(("threads/t1/trash".into(), 400, "{}".into()));
    let trashed = world.act("trash", json!({"ids": ["t1"]}));
    until(|| {
        world
            .titles()
            .contains(&"Mail could not be changed".into())
            .then_some(())
    });
    until(|| (world.ids("all") == ["t1"]).then_some(()));
    world.undo(&trashed).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(world.google().count("untrash"), 0);
    assert_eq!(world.ids("all"), ["t1"]);
}

#[test]
fn not_doing_it_keeps_the_reason_and_reopen_takes_it_back() {
    let world = sorted(vec![bill(1)]);
    place(
        &world,
        "t1",
        json!({"section": "jobs/to-do", "need": need("Apply", "2026-12-29")}),
    );
    let dropped = world.act("drop", json!({"ids": ["t1"], "reason": "PRIVATE reason"}));
    assert_eq!(needs(&world), Vec::<String>::new());
    assert_eq!(record(&world, "t1")["reason"], "PRIVATE reason");
    labelled(&world, "m1", &["UNREAD"]);
    let reopened = world.act("reopen", json!({"ids": ["t1"]}));
    assert_eq!(needs(&world), ["t1"]);
    labelled(&world, "m1", &["INBOX", "UNREAD"]);
    world.undo(&reopened).unwrap();
    assert_eq!(record(&world, "t1")["dropped"], true);
    world.undo(&dropped).unwrap();
    assert_eq!(needs(&world), ["t1"]);
    assert_eq!(record(&world, "t1")["reason"], "");
    assert!(!World::bytes_of(&world.dir.path().join("data"), "activity").contains("PRIVATE"));
}

#[test]
fn the_box_understands_done_and_not_doing_it_and_keeps_the_rest() {
    let world = sorted(vec![bill(1), bill(2), bill(3)]);
    for id in ["t1", "t2", "t3"] {
        place(
            &world,
            id,
            json!({"section": "jobs/to-do", "who": "Initech", "need": need("Apply", "2026-12-29")}),
        );
    }
    let done = world.act("say", json!({"id": "t1", "text": "Done."}));
    assert_eq!(done["message"], "Marked done.");
    let dropped = world.act("say", json!({"id": "t2", "text": "Skip, it is a scam"}));
    assert_eq!(dropped["message"], "Not doing it.");
    assert_eq!(record(&world, "t2")["offerIgnore"], "Initech");
    assert_eq!(record(&world, "t2")["reason"], "Skip, it is a scam");
    let note = world.act("say", json!({"id": "t3", "text": "Is it done?"}));
    assert_eq!(note["message"], "Kept as a note.");
    assert_eq!(
        record(&world, "t3")["said"],
        json!([{"who": "you", "text": "Is it done?"}])
    );
    assert_eq!(needs(&world), ["t3"]);
    for outcome in [done, dropped, note] {
        world.undo(&outcome).unwrap();
    }
    assert_eq!(needs(&world).len(), 3);
    assert_eq!(record(&world, "t3")["said"], json!([]));
    assert_eq!(record(&world, "t2")["offerIgnore"], Value::Null);
}

#[test]
fn an_ignored_company_no_longer_needs_the_user() {
    let world = sorted(vec![bill(1)]);
    let asked =
        json!({"section": "jobs/to-do", "who": "Initech", "need": need("Apply", "2026-12-29")});
    place(&world, "t1", asked.clone());
    let ignored = world.act("ignore", json!({"company": "Initech"}));
    assert_eq!(needs(&world), Vec::<String>::new());
    place(&world, "t1", asked);
    assert_eq!(places(&world, "t1"), ["jobs/to-do"]);
    assert_eq!(record(&world, "t1")["ignored"], true);
    let back = world.act("unignore", json!({"company": "initech"}));
    assert_eq!(needs(&world), ["t1"]);
    world.undo(&back).unwrap();
    assert_eq!(needs(&world), Vec::<String>::new());
    world.undo(&ignored).unwrap();
    assert_eq!(needs(&world), ["t1"]);
}

#[test]
fn folders_are_added_merged_ordered_hidden_and_removed_with_undo() {
    let mut world = sorted(vec![bill(1), bill(2)]);
    let added = world.act(
        "folder_save",
        json!({"name": "Garden club", "about": "The allotment", "ids": ["t1"]}),
    );
    assert_eq!(within(&world, "garden-club"), ["t1"]);
    let section_added = world.act(
        "folder_save",
        json!({"name": "Seeds", "about": "Seed orders", "parent": "garden-club"}),
    );
    assert_eq!(within(&world, "garden-club/seeds"), ["t1"]);
    world.undo(&section_added).unwrap();
    assert_eq!(within(&world, "garden-club"), ["t1"]);
    let refused = world
        .try_act("folder_remove", json!({"id": "garden-club"}))
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
    let merged = world.act(
        "folder_merge",
        json!({"from": "garden-club", "into": "reading"}),
    );
    assert_eq!(within(&world, "reading"), ["t1"]);
    // Readings that still name the merged one follow it.
    section(&world, "t2", "garden-club");
    assert_eq!(within(&world, "reading"), ["t1", "t2"]);
    world.start();
    world.undo(&merged).unwrap();
    assert_eq!(within(&world, "garden-club"), ["t1"]);
    let order = world.act(
        "folder_order",
        json!({"id": "social", "parent": null, "before": "jobs"}),
    );
    let folders = || ids(&world.query("overview", Value::Null)["folders"]);
    assert_eq!(folders()[0], "social");
    world.undo(&order).unwrap();
    assert_eq!(folders()[0], "jobs");
    let hidden = world.act("folder_hide", json!({"id": "social", "on": true}));
    let social = || world.query("overview", Value::Null)["folders"][7].clone();
    assert_eq!(social()["hidden"], true);
    world.undo(&hidden).unwrap();
    assert_eq!(social()["hidden"], false);
    let removed = world.act("folder_remove", json!({"id": "social"}));
    assert!(!folders().contains(&"social".into()));
    world.undo(&removed).unwrap();
    assert!(folders().contains(&"social".into()));
    world.undo(&added).unwrap();
    assert!(!folders().contains(&"garden-club".into()));
    assert_eq!(unsure(&world), ["t1"]);
}

#[test]
fn a_folder_with_sections_is_merged_into_a_section() {
    let world = sorted(vec![bill(1)]);
    section(&world, "t1", "travel/coming");
    let merged = world.act(
        "folder_merge",
        json!({"from": "travel", "into": "banking/offers"}),
    );
    assert_eq!(within(&world, "banking/offers"), ["t1"]);
    world.undo(&merged).unwrap();
    assert_eq!(within(&world, "travel/coming"), ["t1"]);
}

#[test]
fn two_hundred_at_once_are_one_change_in_few_calls() {
    let messages: Vec<_> = (1..=200).map(bill).collect();
    let world = sorted(messages);
    let all: Vec<String> = (1..=200).map(|n| format!("t{n}")).collect();
    let done = world.act("done", json!({ "ids": all }));
    until(|| (labels(&world, "m200") == ["UNREAD"]).then_some(()));
    assert_eq!(world.google().count("messages/batchModify"), 1);
    world.undo(&done).unwrap();
    until(|| (labels(&world, "m200") == ["INBOX", "UNREAD"]).then_some(()));
    assert_eq!(world.google().count("messages/batchModify"), 2);
    let too_many: Vec<String> = (1..=201).map(|n| format!("t{n}")).collect();
    let refused = world
        .try_act("done", json!({ "ids": too_many }))
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::Validation);
}

#[test]
fn a_phone_asking_the_same_change_twice_makes_it_once() {
    let world = sorted(vec![bill(1)]);
    let phone = Caller {
        device_id: Some("phone".into()),
        device: "Phone".into(),
        request: Some("41".into()),
    };
    let ask = || {
        api::dispatch(
            world.engine(),
            &phone,
            "module_act",
            json!({"module": "mail", "name": "say", "input": {"id": "t1", "text": "Ask Jonas"}}),
        )
        .unwrap()
    };
    assert_eq!(ask(), ask());
    assert_eq!(record(&world, "t1")["said"].as_array().unwrap().len(), 1);
}

#[test]
fn keep_from_ai_and_read_again_are_undone() {
    let world = sorted(vec![bill(1)]);
    section(&world, "t1", "reading");
    let left = || world.query("sorting", Value::Null)["left"].clone();
    assert_eq!(left(), 0);
    let kept = world.act(
        "keep_from_ai",
        json!({"address": "cards@copperleaf.example", "on": true}),
    );
    assert_eq!(record(&world, "t1")["keptFromAi"], true);
    world.undo(&kept).unwrap();
    assert_eq!(record(&world, "t1")["keptFromAi"], false);
    for (name, input) in [
        ("read_again", json!({"id": "t1"})),
        ("sorting_again", Value::Null),
    ] {
        let again = world.act(name, input);
        assert_eq!(left(), 1);
        world.undo(&again).unwrap();
        assert_eq!(left(), 0);
    }
}

#[test]
fn a_thing_is_one_row_that_moves_with_its_state() {
    let world = sorted(vec![bill(1).ago(100), bill(2).ago(5)]);
    let order = |state: &str, mail: &str| {
        json!({"section": "shopping/arriving", "state": state, "headline": mail,
               "thing": {"kind": "order", "key": "CS-1", "title": "Headphones",
                         "steps": [{"name": "Ordered", "done": true}]}})
    };
    // The newest is read first, as AI does.
    place(&world, "t2", order("delivered", "Delivered"));
    place(&world, "t1", order("ordered", "Ordered"));
    let view = world.query("folder", json!({"id": "shopping"}));
    let delivered = &view["sections"][1]["items"];
    assert_eq!(delivered.as_array().unwrap().len(), 1);
    assert_eq!(delivered[0]["count"], 2);
    assert_eq!(delivered[0]["state"], "delivered");
    assert_eq!(delivered[0]["headline"], "Delivered");
    assert_eq!(view["sections"][0]["items"], json!([]));
    let id = delivered[0]["id"].as_str().unwrap().to_string();
    assert_eq!(delivered[0]["thing"], delivered[0]["id"]);
    let open = world.conversation(&id);
    assert_eq!(open["thing"]["conversations"], json!(["t1", "t2"]));
    assert_eq!(open["messages"][0]["id"], "m1");
    let done = world.act("done", json!({"ids": [id]}));
    labelled(&world, "m1", &["UNREAD"]);
    labelled(&world, "m2", &["UNREAD"]);
    world.undo(&done).unwrap();
    labelled(&world, "m1", &["INBOX", "UNREAD"]);
}

#[test]
fn a_bill_paid_and_a_trip_over_move_unless_the_user_placed_them() {
    let world = sorted(vec![bill(1), bill(2), bill(3)]);
    place(
        &world,
        "t1",
        json!({"section": "banking/to-pay", "state": "paid"}),
    );
    assert_eq!(places(&world, "t1"), ["banking/statements"]);
    place(
        &world,
        "t2",
        json!({"section": "travel/coming", "day": "2026-12-27"}),
    );
    world.act(
        "move",
        json!({"ids": ["t3"], "section": "travel/coming", "only": true}),
    );
    place(&world, "t3", json!({"day": "2026-12-27"}));
    assert_eq!(within(&world, "travel/coming"), ["t2", "t3"]);
    world.now.fetch_add(3 * 24 * 60 * 60, Ordering::SeqCst);
    assert_eq!(within(&world, "travel/past"), ["t2"]);
    assert_eq!(within(&world, "travel/coming"), ["t3"]);
}

#[test]
fn a_code_is_given_only_while_it_is_good() {
    let world = sorted(vec![bill(1).ago(1)]);
    place(
        &world,
        "t1",
        json!({"section": "accounts/codes", "source": "codes", "facts": [["Code", "482913"]]}),
    );
    let code = || {
        world.query("folder", json!({"id": "accounts"}))["sections"][1]["items"][0]["code"].clone()
    };
    assert_eq!(code(), "482913");
    assert_eq!(record(&world, "t1")["facts"], json!([]));
    world.now.fetch_add(31 * 60, Ordering::SeqCst);
    assert_eq!(code(), Value::Null);
}

#[test]
fn a_record_outlives_its_mail() {
    let world = sorted(vec![bill(1).ago(29 * 24 * 60)]);
    place(
        &world,
        "t1",
        json!({"section": "banking/to-pay", "headline": "Water bill", "summary": "For the allotment",
               "need": {"why": "money", "say": "Pay", "by": "2027-01-05"}}),
    );
    world.now.fetch_add(2 * 24 * 60 * 60, Ordering::SeqCst);
    world.check_until(|| world.ids("all").is_empty().then_some(()));
    assert_eq!(needs(&world), ["t1"]);
    let found = world.query("search", json!({"text": "allotment water"}));
    assert_eq!(ids(&found["items"]), ["t1"]);
    assert_eq!(world.conversation("t1")["messages"], json!([]));
    assert_eq!(world.conversation("t1")["record"]["headline"], "Water bill");
}

#[test]
fn search_and_the_lists_by_time() {
    let world = sorted(vec![
        bill(1),
        bill(2).labels(&["INBOX", "STARRED"]),
        bill(3).labels(&["SENT"]),
    ]);
    let list = |place: &str| ids(&world.query("list", json!({ "place": place }))["items"]);
    assert_eq!(list("all"), ["t1", "t2", "t3"]);
    assert_eq!(list("unread"), ["t1"]);
    assert_eq!(list("starred"), ["t2"]);
    assert_eq!(list("sent"), ["t3"]);
    let found = world.query("search", json!({"text": "STATEMENT 2"}));
    assert_eq!(ids(&found["items"]), ["t2"]);
}

#[test]
fn records_stay_through_a_disconnect_and_belong_to_their_address() {
    let mut world = sorted(vec![bill(1)]);
    section(&world, "t1", "reading");
    world.act("disconnect", Value::Null);
    assert!(world.module_dir().join("record.db").exists());
    world.connect();
    world.ready();
    assert_eq!(within(&world, "reading"), ["t1"]);
    world.act("disconnect", Value::Null);
    world.google().address = "robin@example.com".into();
    world.connect();
    world.ready();
    assert_eq!(world.query("sorting", Value::Null)["on"], false);
    assert_eq!(world.query("sorting", Value::Null)["left"], 1);
    world.act("sorting_on", Value::Null);
    assert_eq!(within(&world, "reading"), Vec::<String>::new());
    world.start();
    world.call("module_data_remove", json!({"id": "mail"}));
    assert!(!world.module_dir().join("record.db").exists());
}

#[test]
fn a_damaged_record_file_is_set_aside() {
    let mut world = sorted(vec![bill(1)]);
    world.quit();
    std::fs::write(world.module_dir().join("record.db"), "not a database").unwrap();
    let _ = std::fs::remove_file(world.module_dir().join("record.db-wal"));
    world.start();
    assert!(world.module_dir().join("record.db.damaged").exists());
    assert!(
        world
            .titles()
            .contains(&"Mail's records could not be read".into())
    );
    assert_eq!(world.ids("all"), ["t1"]);
}

#[test]
fn a_mail_waiting_to_be_sent_survives_the_upgrade() {
    let mut world = World::new(vec![bill(1)]);
    world.pace.send = Duration::from_secs(3);
    world.start();
    world.connect();
    world.ready();
    world.act(
        "send",
        json!({"to": "jonas@weld.example", "subject": "Seeds", "body": "Shall we?"}),
    );
    world.quit();
    // `mail.db` as the version before left it: no records beside it, no undo in it.
    let dir = world.module_dir();
    for file in ["record.db", "record.db-wal", "record.db-shm"] {
        let _ = std::fs::remove_file(dir.join(file));
    }
    rusqlite::Connection::open(dir.join("mail.db"))
        .unwrap()
        .execute_batch("DROP TABLE undo;")
        .unwrap();
    world.start();
    until(|| (world.google().sent.len() == 1).then_some(()));
    assert!(!world.titles().contains(&"Mail was loaded again".into()));
}

#[test]
fn a_mail_trashed_in_gmail_itself_asks_nothing_any_more() {
    let world = sorted(vec![bill(1)]);
    place(&world, "t1", json!({"need": need("Reply", "2026-12-29")}));
    {
        let mut google = world.google();
        google.messages[0].labels.push("TRASH".into());
        google.touch("t1");
    }
    world.check_until(|| needs(&world).is_empty().then_some(()));
}

#[test]
fn a_conversation_on_its_way_to_the_trash_stays_out_of_sight() {
    let world = sorted(vec![bill(1)]);
    place(&world, "t1", json!({"need": need("Reply", "2026-12-29")}));
    world
        .google()
        .failures
        .push_back(("threads/t1/trash".into(), 503, "{}".into()));
    world.google().slow = Some(("threads/t1/trash".into(), Duration::from_secs(2)));
    world.act("trash", json!({"ids": ["t1"]}));
    world.google().touch("t1");
    world.google().add(bill(2).ago(1));
    world.check_until(|| (world.ids("all").contains(&"t2".into())).then_some(()));
    assert_eq!(needs(&world), Vec::<String>::new());
    assert_eq!(unsure(&world), ["t2"]);
}

#[test]
fn a_conversation_that_left_the_thirty_days_while_changing_is_not_taken_for_trashed() {
    let world = sorted(vec![bill(1).ago(29 * 24 * 60)]);
    place(&world, "t1", json!({"need": need("Reply", "2027-01-09")}));
    world.now.fetch_add(2 * 24 * 60 * 60, Ordering::SeqCst);
    world.google().touch("t1");
    world.check_until(|| world.ids("all").is_empty().then_some(()));
    assert_eq!(needs(&world), ["t1"]);
}

#[test]
fn what_could_not_be_sent_is_among_the_needs() {
    let world = sorted(vec![bill(1)]);
    world
        .google()
        .failures
        .push_back(("drafts/send".into(), 400, "{}".into()));
    world.act(
        "send",
        json!({"to": "jonas@weld.example", "subject": "Seeds", "body": "Shall we?"}),
    );
    until(|| {
        let needs = world.query("inbox", Value::Null)["needs"].clone();
        (needs[0]["unsent"] == true && needs[0]["headline"] == "Seeds").then_some(())
    });
}

#[test]
fn moving_one_conversation_of_a_thing_moves_the_thing() {
    let world = sorted(vec![bill(1).ago(100), bill(2).ago(5)]);
    for id in ["t2", "t1"] {
        place(
            &world,
            id,
            json!({"section": "shopping/arriving",
                   "thing": {"kind": "order", "key": "CS-1", "title": "Headphones"}}),
        );
    }
    let moved = world.act(
        "move",
        json!({"ids": ["t1"], "section": "reading", "only": true}),
    );
    let view = world.query("folder", json!({"id": "reading"}));
    assert_eq!(view["sections"][0]["items"][0]["count"], 2);
    world.undo(&moved).unwrap();
    let view = world.query("folder", json!({"id": "shopping"}));
    assert_eq!(view["sections"][0]["items"][0]["count"], 2);
}

#[test]
fn a_trashed_thing_is_restored_by_its_own_id_and_keeps_its_talk() {
    let world = sorted(vec![bill(1).ago(100), bill(2).ago(5)]);
    for id in ["t2", "t1"] {
        place(
            &world,
            id,
            json!({"section": "shopping/arriving",
                   "thing": {"kind": "order", "key": "CS-1", "title": "Headphones"}}),
        );
    }
    world.act("say", json!({"id": "t1", "text": "Wrong colour"}));
    let view = world.query("folder", json!({"id": "shopping"}));
    let thing = view["sections"][0]["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(record(&world, &thing)["said"][0]["text"], "Wrong colour");
    world.act("trash", json!({"ids": [thing]}));
    until(|| (labels(&world, "m2").contains(&"TRASH".into())).then_some(()));
    world.act("restore", json!({"ids": [thing]}));
    until(|| (world.ids("all") == ["t2", "t1"]).then_some(()));
}

#[test]
fn sorting_shows_what_is_unsure_and_who_is_kept_from_ai() {
    let world = World::connected((1..=7).map(bill).collect());
    for n in 1..=6 {
        place(&world, &format!("t{n}"), json!({}));
    }
    section(&world, "t1", "reading");
    for of in ["zed@weld.example", "Ada@weld.example"] {
        world.act("keep_from_ai", json!({"address": of, "on": true}));
    }
    let sorting = world.query("sorting", Value::Null);
    // Not the one in a folder, nor the one not read yet.
    assert_eq!(ids(&sorting["unsure"]), ["t2", "t3", "t4", "t5", "t6"]);
    assert_eq!(sorting["unsureCount"], 5);
    assert_eq!(
        sorting["kept"],
        json!(["ada@weld.example", "zed@weld.example"])
    );
}

#[test]
fn sorting_is_turned_off_and_on_again_without_losing_anything() {
    let world = sorted(vec![bill(1), bill(2)]);
    place(
        &world,
        "t1",
        json!({"section": "banking/to-pay", "need": need("Pay", "2026-12-29")}),
    );
    section(&world, "t2", "reading");
    world.act("say", json!({"id": "t2", "text": "Ask Priya."}));
    world.act(
        "move",
        json!({"ids": ["t2"], "section": "social", "only": false}),
    );
    let shown = |world: &World| {
        (
            world.query("overview", Value::Null)["folders"].clone(),
            world.query("inbox", Value::Null),
            record(world, "t1"),
            record(world, "t2"),
        )
    };
    let before = shown(&world);

    let off = world.act("sorting_off", Value::Null);
    assert_eq!(world.titles()[0], "Sorting turned off");
    assert_eq!(world.query("overview", Value::Null)["folders"], json!([]));
    assert_eq!(world.query("overview", Value::Null)["needs"], 0);
    assert_eq!(needs(&world), Vec::<String>::new());
    assert_eq!(unsure(&world), ["t1", "t2"]);
    assert_eq!(record(&world, "t2"), Value::Null);
    let found = world.query("search", json!({"text": "priya"}));
    assert_eq!(ids(&found["items"]), Vec::<String>::new());
    assert_eq!(world.query("sorting", Value::Null)["on"], false);
    let again = world.act("sorting_off", Value::Null);
    assert!(again["undo"].is_null(), "off twice changes nothing");

    world.act("sorting_on", Value::Null);
    assert_eq!(shown(&world), before);
    let twice = world.act("sorting_on", Value::Null);
    assert!(twice["undo"].is_null(), "on twice changes nothing");

    world.act("sorting_off", Value::Null);
    world.undo(&off).unwrap();
    assert_eq!(shown(&world), before);
}
