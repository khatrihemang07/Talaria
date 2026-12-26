//! Calls, changes and failures between a paired phone and the Mac.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::proxy::Proxy;
use common::raw::Raw;
use common::{Mac, Phone, act, list, pace};
use serde_json::{Value, json};
use talaria_core::ErrorCode;

fn added(mac: &Mac) -> usize {
    mac.book.added.load(Ordering::SeqCst)
}

/// A paired phone that knows the Mac only through a wire the test controls.
fn through_a_proxy(mac: &Mac, pace: talaria_link::Pace) -> (Phone, Proxy) {
    let (link, _) = mac.show_code();
    let proxy = Proxy::new(Mac::port(&link));
    // Given out from now on, so the phone learns no other way in.
    *mac.given.0.lock().unwrap() = vec![proxy.address()];
    let phone = Phone::with(false, pace);
    let (start, secret) = link.split_once("&a=").unwrap();
    let secret = secret.split_once("&t=").unwrap().1;
    let start = start.split_once("&p=").unwrap().0;
    let link = format!("{start}&p={}&a=127.0.0.1&t={secret}", proxy.port);
    phone.companion.pair_link(&link).unwrap();
    phone.wait_reachable();
    (phone, proxy)
}

#[test]
fn calls_reach_the_engine_as_the_device_and_changes_come_back() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    assert_eq!(phone.add("milk").unwrap()["message"], "Note added.");
    assert_eq!(phone.list().unwrap(), json!(["milk"]));
    let page = mac.call("activity_page", Value::Null).unwrap();
    assert_eq!(page["entries"][0]["title"], "Note added");
    assert_eq!(page["entries"][0]["device"], "Sam's phone");
    assert_eq!(page["entries"][0]["here"], false);

    phone.drain();
    mac.call("module_act", act("add", "eggs")).unwrap();
    assert!(phone.heard(), "the change never reached the phone");

    let empty = json!({ "module": "notes", "name": "add", "input": {} });
    let error = phone.call("module_act", empty).unwrap_err();
    assert_eq!(error.message, "A note needs some text.");
}

#[test]
fn one_silent_route_does_not_hold_up_the_others() {
    let mac = Mac::new();
    // Takes connections and never says a word.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let silent = silent.local_addr().map(|a| (silent, a.port())).unwrap();
    *mac.given.0.lock().unwrap() = vec![format!("127.0.0.1:{}", silent.1), "127.0.0.1".into()];
    let started = Instant::now();
    let phone = Phone::paired(&mac);
    phone.list().unwrap();
    assert!(
        started.elapsed() < pace().connect,
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn another_device_at_an_old_address_is_passed_over() {
    let mac = Mac::new();
    let stranger = Mac::new();
    let (other, _) = stranger.show_code();
    let old = format!("127.0.0.1:{}", Mac::port(&other));
    *mac.given.0.lock().unwrap() = vec![old, "127.0.0.1".into()];
    let phone = Phone::paired(&mac);
    phone.add("milk").unwrap();
    assert_eq!(added(&mac), 1);
    assert_eq!(added(&stranger), 0);
}

#[test]
fn the_mac_restarting_is_taken_in_stride() {
    let mut mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.add("milk").unwrap();
    mac.link.stop();
    phone.wait("the Mac going", |c| !c.status().reachable);
    let error = phone.list().unwrap_err();
    assert_eq!(error.code, ErrorCode::Unreachable);
    let error = phone.add("eggs").unwrap_err();
    assert_eq!(error.code, ErrorCode::Unreachable, "nothing was sent");

    mac.restart();
    phone.wait_reachable();
    assert_eq!(phone.list().unwrap(), json!(["milk"]));
    phone.add("eggs").unwrap();
    assert_eq!(added(&mac), 2);
}

#[test]
fn a_stream_that_dies_without_closing_is_given_up_and_remade() {
    let mac = Mac::new();
    let (phone, proxy) = through_a_proxy(&mac, pace());
    proxy.black_hole();
    phone.wait("silence", |c| !c.status().reachable);
    proxy.mend();
    phone.wait_reachable();
    phone.drain();
    mac.call("module_act", act("add", "eggs")).unwrap();
    assert!(phone.heard());
}

#[test]
fn an_answer_lost_after_the_change_ran_gives_exactly_one_change() {
    let mac = Mac::new();
    let (phone, proxy) = through_a_proxy(&mac, pace());
    phone.list().unwrap();
    proxy.cut_replies();
    assert_eq!(phone.add("milk").unwrap()["message"], "Note added.");
    assert!(proxy.cut() >= 1, "no answer was lost");
    assert_eq!(added(&mac), 1);
}

#[test]
fn an_answer_lost_as_the_mac_restarts_still_gives_one_change() {
    let mut mac = Mac::new();
    let (phone, proxy) = through_a_proxy(&mac, pace());
    let port = Mac::port(&mac.show_code().0);
    mac.call("device_pair_cancel", Value::Null).unwrap();
    phone.list().unwrap();
    proxy.cut_replies();
    proxy.refuse(true);
    let companion = phone.companion.clone();
    let call = std::thread::spawn(move || companion.call("module_act", act("add", "milk")));
    let end = Instant::now() + Duration::from_secs(5);
    while added(&mac) == 0 || proxy.cut() == 0 {
        assert!(Instant::now() < end, "the change never ran");
        std::thread::yield_now();
    }
    mac.restart();
    // The same port, so the wire still leads there.
    assert_eq!(Mac::port(&mac.show_code().0), port);
    mac.call("device_pair_cancel", Value::Null).unwrap();
    proxy.refuse(false);
    assert_eq!(call.join().unwrap().unwrap()["message"], "Note added.");
    assert_eq!(added(&mac), 1);
}

#[test]
fn a_change_that_cannot_be_confirmed_says_so() {
    let mac = Mac::new();
    let mut brief = pace();
    brief.retry_for = Duration::from_millis(300);
    let (phone, proxy) = through_a_proxy(&mac, brief);
    phone.list().unwrap();
    proxy.cut_replies();
    proxy.refuse(true);
    let error = phone.add("milk").unwrap_err();
    assert_eq!(error.code, ErrorCode::Unconfirmed);
    assert_eq!(
        error.message,
        "Your Mac did not confirm this. Check before trying again."
    );
    assert_eq!(added(&mac), 1);
}

#[test]
fn dead_kept_connections_are_dropped_on_resume_and_on_a_new_network() {
    let mac = Mac::new();
    // A call that used a dead connection would hang far longer than this test allows.
    let mut patient = pace();
    patient.answer = Duration::from_mins(1);
    patient.silence = Duration::from_mins(1);
    let (phone, proxy) = through_a_proxy(&mac, patient);
    let wakers: [&dyn Fn(); 2] = [&|| phone.companion.foreground(true), &|| {
        phone.companion.network_changed();
    }];
    for wake in wakers {
        phone.list().unwrap();
        proxy.stall();
        wake();
        let started = Instant::now();
        phone.add("milk").unwrap();
        phone.list().unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
    }
    assert_eq!(added(&mac), 2);
}

#[test]
fn removal_ends_the_stream_refuses_the_next_call_and_erases_the_copy() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    // Another device keeps the Mac listening.
    let other = Phone::paired(&mac);
    let id = phone.call("devices_list", Value::Null).unwrap()["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["current"] == true)
        .unwrap()["id"]
        .clone();
    phone.list().unwrap();
    assert!(phone.companion.saved("module_query", list()).is_some());
    mac.call("device_remove", json!({ "id": id })).unwrap();
    phone.wait("removal", |c| c.status().removed);
    let status = phone.companion.status();
    assert!(!status.paired && !status.reachable);
    assert_eq!(status.engine_name.as_deref(), Some("Sam's Mac"));
    assert!(phone.companion.saved("module_query", list()).is_none());
    assert!(!phone.dir.path().join("saved").exists());
    assert!(!phone.dir.path().join("companion-key.pk8").exists());
    assert_eq!(phone.list().unwrap_err().code, ErrorCode::NotPaired);
    other.list().unwrap();
    assert_eq!(mac.devices()["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn a_device_removed_while_away_is_told_when_it_comes_back() {
    let mac = Mac::new();
    let mut phone = Phone::paired(&mac);
    let _other = Phone::paired(&mac);
    let id = phone.call("devices_list", Value::Null).unwrap()["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["current"] == true)
        .unwrap()["id"]
        .clone();
    phone.companion.foreground(false);
    mac.wait(|v| {
        v["devices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == id && d["connected"] == false)
    });
    mac.call("device_remove", json!({ "id": id })).unwrap();
    phone.reopen(7);
    phone.wait("removal", |c| c.status().removed);
}

#[test]
fn removal_while_a_call_is_in_flight_ends_it_as_not_paired() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let id = mac.device_id("Sam's phone");
    let (started, release) = mac.book.hold();
    let companion = phone.companion.clone();
    let call = std::thread::spawn(move || companion.call("module_act", act("add_slowly", "milk")));
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    mac.call("device_remove", json!({ "id": id })).unwrap();
    phone.wait("removal", |c| c.status().removed);
    release.send(()).unwrap();
    assert_eq!(call.join().unwrap().unwrap_err().code, ErrorCode::NotPaired);
}

#[test]
fn leaving_tells_the_mac_and_erases_everything() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.list().unwrap();
    phone.companion.unpair();
    let status = phone.companion.status();
    assert!(!status.paired && !status.removed && status.engine_name.is_none());
    assert_eq!(mac.devices()["devices"], json!([]));
    assert!(!phone.dir.path().join("saved").exists());
    assert!(!phone.dir.path().join("companion-key.pk8").exists());
}

#[test]
fn the_saved_copy_is_read_while_the_mac_is_away_and_only_with_its_key() {
    let mac = Mac::new();
    let mut phone = Phone::paired(&mac);
    phone.add("milk").unwrap();
    phone.list().unwrap();
    phone.call("home", Value::Null).unwrap();
    mac.link.stop();
    phone.reopen(7);
    let saved = phone.companion.saved("module_query", list()).unwrap();
    assert_eq!(saved.value, json!(["milk"]));
    assert!(saved.at > 1_700_000_000_000);
    assert!(phone.companion.saved("home", Value::Null).is_some());
    assert!(
        phone
            .companion
            .saved("module_act", act("add", "milk"))
            .is_none()
    );
    // Encrypted: the note is nowhere to be read.
    for file in std::fs::read_dir(phone.dir.path().join("saved")).unwrap() {
        let file = file.unwrap();
        let bytes = std::fs::read(file.path()).unwrap();
        assert!(!bytes.windows(4).any(|w| w == b"milk"));
        assert!(!file.file_name().to_string_lossy().contains("notes"));
    }
    phone.reopen(8);
    assert!(phone.companion.saved("module_query", list()).is_none());
}

#[test]
fn a_new_module_contract_drops_what_that_module_said() {
    let mut mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.call("modules_list", Value::Null).unwrap();
    phone.list().unwrap();
    phone.call("home", Value::Null).unwrap();
    mac.link.stop();
    phone.wait("the Mac going", |c| !c.status().reachable);
    mac.contract = "v2";
    mac.restart();
    phone.wait("the drop", |c| c.saved("module_query", list()).is_none());
    // What is not the module's stays.
    assert!(phone.companion.saved("home", Value::Null).is_some());
}

#[test]
fn only_the_newest_two_hundred_other_answers_are_kept_beside_the_lists() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let one = |id: usize| json!({ "module": "notes", "name": "one", "input": { "id": id } });
    phone.list().unwrap();
    for id in 0..202 {
        phone.call("module_query", one(id)).unwrap();
    }
    let kept = |id| phone.companion.saved("module_query", one(id)).is_some();
    assert!(!kept(0) && !kept(1));
    assert!(kept(2) && kept(201));
    assert!(phone.companion.saved("module_query", list()).is_some());
}

#[test]
fn what_is_too_large_is_refused_in_both_directions() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let error = phone.add(&"x".repeat(1024 * 1024)).unwrap_err();
    assert_eq!(error.message, "That is too large to send.");
    assert_eq!(added(&mac), 0);
    mac.book.big.store(16 * 1024 * 1024, Ordering::SeqCst);
    let big = json!({ "module": "notes", "name": "big", "input": null });
    let error = phone.call("module_query", big).unwrap_err();
    assert_eq!(error.message, "That answer is too large to send.");
}

#[test]
fn only_so_many_connections_are_taken() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);
    // Eight strangers may be connected at once.
    let mut held: Vec<Raw> = (0..8).map(|_| Raw::connect(port)).collect();
    for raw in &mut held {
        assert_eq!(raw.ask("GET", "/hello", "").unwrap().status, 200);
    }
    assert!(Raw::connect(port).ask("GET", "/hello", "").is_none());
}
