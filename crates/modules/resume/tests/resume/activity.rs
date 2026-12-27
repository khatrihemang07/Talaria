//! What Activity says of a page, and what can be taken back.

use std::sync::atomic::Ordering;

use serde_json::json;
use talaria_core::{Caller, ErrorCode, api};

use crate::{World, edits, until};

#[test]
fn making_is_recorded_once_and_reworded_when_done() {
    let world = World::filled();
    let held = world.ai.hold("write");
    let role = world.overview()["general"][0]["id"].clone();
    let mut phone = Caller::here(world.engine());
    phone.device_id = Some("phone".into());
    phone.request = Some("7".into());
    let params = json!({"module": "resume", "name": "make", "input": {"id": role}});
    let first = api::dispatch(world.engine(), &phone, "module_act", params.clone()).unwrap();
    let again = api::dispatch(world.engine(), &phone, "module_act", params).unwrap();
    assert_eq!(first, again);
    let being = world.recorded("Resume being made");
    assert_eq!(being["detail"], "Software Engineer");
    held.store(true, Ordering::SeqCst);
    let made = world.recorded("Resume made");
    assert!(made["undo"].is_object(), "{made}");
    assert_eq!(world.ai.requests("write").len(), 1);
    assert!(
        !world
            .activity()
            .iter()
            .any(|e| e["title"] == "Resume being made")
    );
    let id = world.overview()["general"][0]["page"]["id"].clone();
    world.call("undo", json!({"undo": made["undo"]}));
    assert_eq!(
        world.overview()["general"][0]["page"],
        serde_json::Value::Null,
        "{id}"
    );
}

#[test]
fn a_page_that_could_not_be_made_offers_no_undo() {
    let mut world = World::filled();
    world.ai.answer("write", json!({}));
    let (id, _) = world.tailor("A posting.");
    let not = world.recorded("Resume not made: Backend Engineer at Maplewood");
    assert!(not["undo"].is_null(), "{not}");
    // Cut short by a restart, it says so too.
    let held = world.ai.hold("wants");
    world.id_act("make_again", &id);
    world.restart();
    held.store(true, Ordering::SeqCst);
    let not = world.recorded("Resume not made");
    assert!(not["undo"].is_null(), "{not}");
}

#[test]
fn the_same_change_asked_twice_is_written_once() {
    let world = World::filled();
    let (id, _) = world.general();
    let held = world.ai.hold("change");
    world.ai.answer("change", edits(vec![]));
    let say = json!({"id": id, "text": "Shorter"});
    world.act("change_say", say.clone());
    until(|| world.ai.requests("change").pop());
    world.act("change_say", say);
    held.store(true, Ordering::SeqCst);
    world.changed(&id);
    assert_eq!(world.ai.requests("change").len(), 1);
}

#[test]
fn a_token_of_a_database_that_was_set_aside_undoes_nothing() {
    let mut world = World::filled();
    let saved = world.act("skill_save", json!({"name": "Linux"}));
    let token = saved["undo"].clone();
    world.restart();
    let folder = world.dir.path().join("modules/resume");
    world.call(
        "module_set_enabled",
        json!({"id": "resume", "enabled": false}),
    );
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(folder.join(format!("resume.db{end}")));
    }
    std::fs::write(folder.join("resume.db"), "not a database at all").unwrap();
    world.call(
        "module_set_enabled",
        json!({"id": "resume", "enabled": true}),
    );
    // The new database hands out the same numbers again.
    world.entry("job", "Fieldnote", Some("2025-06"));
    world.act("skill_save", json!({"name": "Docker"}));
    let refused = world.try_call("undo", json!({"undo": token})).unwrap_err();
    assert_eq!(refused.code, ErrorCode::NotFound);
    assert_eq!(
        world.query("skills", serde_json::Value::Null)["skills"][0]["name"],
        "Docker"
    );
}
