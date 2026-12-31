//! Mail with nothing to do sleeps, and what there is to do starts at once. The safety net that
//! would wake it in time all the same is set a minute out here, past what `until` waits.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x10\0\0\0\x10\x08\x06\0\0\0";

fn mail(n: u32, text: &str) -> Message {
    let from = format!("Shop {n} <news@shop{n}.example>");
    let subject = format!("Letter {n}");
    Message::new(&format!("m{n}"), &format!("t{n}"), &from, &subject, text).ago(i64::from(n))
}

/// Sites and images from one server of our own, and no safety net to speak of.
fn world(messages: Vec<Message>) -> (World, String, Arc<Mutex<Vec<String>>>) {
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = asked.clone();
    let url = serve(move |_, path, _, _| {
        kept.lock().unwrap().push(path.into());
        let kind = vec![("Content-Type".into(), "image/png".into())];
        Some((200, kind, PNG.to_vec()))
    });
    let mut world = World::new(messages);
    let port: u16 = url.rsplit(':').next().unwrap().parse().unwrap();
    world.reach = Some(Arc::new(move |to: std::net::SocketAddr| to.port() == port));
    let base = url.clone();
    world.site = Some(Arc::new(move |domain: &str| format!("{base}/{domain}")));
    world.pace.minute = Duration::from_mins(1);
    (world, url, asked)
}

fn begin(world: &mut World) {
    world.start();
    world.connect();
    world.ready();
}

/// Long enough for what a change woke to have looked and gone to sleep.
fn quiet() {
    thread::sleep(Duration::from_millis(800));
}

#[test]
fn an_idle_mail_looks_at_nothing() {
    let (mut world, ..) = world(vec![mail(1, "Words."), mail(2, "More words.")]);
    let looks = Arc::new(AtomicUsize::new(0));
    let (counted, now) = (looks.clone(), world.now.clone());
    world.clock = Some(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        now.load(Ordering::SeqCst)
    }));
    begin(&mut world);
    world.act("sorting_on", Value::Null);
    quiet();
    let before = looks.load(Ordering::SeqCst);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(looks.load(Ordering::SeqCst), before);
}

#[test]
fn a_send_an_archive_and_a_check_start_at_once() {
    let (mut world, ..) = world(vec![mail(1, "Words.")]);
    begin(&mut world);
    quiet();
    world.act(
        "send",
        json!({"to": "jo@example.com", "subject": "Hello", "body": "Hallo"}),
    );
    until(|| (world.google().sent.len() == 1).then_some(()));
    quiet();
    world.act("archive", json!({"id": "t1"}));
    until(|| (!world.google().labels_of("m1").contains(&"INBOX".into())).then_some(()));
    quiet();
    world.google().add(mail(2, "Later words."));
    world.check_until(|| world.ids("all").contains(&"t2".into()).then_some(()));
}

#[test]
fn an_image_and_a_file_start_at_once() {
    let (mut world, url, _) = world(Vec::new());
    let mut message = mail(1, "Words.");
    message.html = Some(format!("<img src=\"{url}/picture.png\">"));
    message.files = vec![(
        "2".into(),
        "notes.txt".into(),
        "text/plain".into(),
        b"invented".to_vec(),
    )];
    world.google().add(message);
    begin(&mut world);
    quiet();
    world.act("opened", json!({"id": "t1"}));
    until(|| (world.conversation("t1")["messages"][0]["images"] == "loaded").then_some(()));
    quiet();
    world.act("file_save", json!({"message": "m1", "file": "2"}));
    until(|| world.documents().join("notes.txt").exists().then_some(()));
}

#[test]
fn a_new_senders_icon_and_a_setting_turned_on_start_at_once() {
    let (mut world, _, asked) = world(vec![mail(1, "Words.")]);
    begin(&mut world);
    world.act("sorting_on", Value::Null);
    let place = |world: &World, id: &str| {
        world.act(
            "test_place",
            json!({"id": id, "reading": {"section": "reading"}}),
        );
    };
    let shown = |domain: &str| {
        let path = format!("/{domain}/favicon.ico");
        asked.lock().unwrap().contains(&path).then_some(())
    };
    quiet();
    place(&world, "t1");
    until(|| shown("shop1.example"));

    let icons = |on: bool| json!({"id": "mail", "key": "icons", "value": on});
    world.call("module_setting_set", icons(false));
    world.google().add(mail(2, "Later words."));
    world.check_until(|| world.ids("all").contains(&"t2".into()).then_some(()));
    place(&world, "t2");
    quiet();
    assert!(shown("shop2.example").is_none(), "asked while turned off");
    // Past the moment the setting is looked at again after it was changed.
    thread::sleep(Duration::from_millis(400));
    world.call("module_setting_set", icons(true));
    until(|| shown("shop2.example"));
}

#[test]
fn a_setting_stored_a_while_after_it_was_accepted_is_still_seen() {
    let (mut world, _, asked) = world(vec![mail(1, "Words.")]);
    // The workers that scan rest this long between two looks.
    world.pace.retry = Duration::from_secs(1);
    world.stored_late = Some(Duration::from_millis(300));
    begin(&mut world);
    let icons = |on: bool| json!({"id": "mail", "key": "icons", "value": on});
    world.call("module_setting_set", icons(false));
    world.act("sorting_on", Value::Null);
    world.act(
        "test_place",
        json!({"id": "t1", "reading": {"section": "reading"}}),
    );
    // Every worker is asleep: none hears the change only after it was stored.
    thread::sleep(Duration::from_secs(3));
    assert!(asked.lock().unwrap().is_empty(), "asked while turned off");
    world.call("module_setting_set", icons(true));
    until(|| (!asked.lock().unwrap().is_empty()).then_some(()));
}
