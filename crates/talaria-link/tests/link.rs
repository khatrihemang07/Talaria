//! Calls, changes and failures between a paired phone and the Mac.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::proxy::Proxy;
use common::raw::Raw;
use common::{Mac, MacSetup, Phone, act, list, pace};
use serde_json::{Value, json};
use talaria_core::{Changes, ErrorCode, Touched};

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
fn a_changed_contract_drops_nothing_and_each_copy_says_what_it_was_read_under() {
    let mut mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.call("modules_list", Value::Null).unwrap();
    phone.list().unwrap();
    let info = phone.call("engine_info", Value::Null).unwrap();
    phone.call("home", Value::Null).unwrap();
    mac.link.stop();
    phone.wait("the Mac going", |c| !c.status().reachable);
    mac.contract = "v2";
    mac.restart();
    // Followed again, which asks the Mac nothing on the interface's behalf.
    phone.wait_reachable();
    mac.wait(|v| v["devices"][0]["connected"] == true);
    let saved = |method: &str, params: Value| phone.companion.saved(method, params).unwrap();
    let module = saved("module_query", list());
    assert_eq!(module.contract, "v1");
    let modules = saved("modules_list", Value::Null);
    assert_eq!(modules.value[0]["contract"], "v1");
    let home = saved("home", Value::Null);
    assert_eq!(Value::String(home.contract), info["contract"]);

    // Asked for again, the answer read now takes the old one's place.
    phone.list().unwrap();
    assert_eq!(saved("module_query", list()).contract, "v2");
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
    // Megabytes go through TLS here, which takes long on a busy Mac and unoptimised.
    let mut patient = pace();
    patient.request = Duration::from_mins(1);
    patient.answer = Duration::from_mins(1);
    patient.unread = Duration::from_mins(1);
    let mac = Mac::with(MacSetup {
        pace: patient.clone(),
        ..MacSetup::default()
    });
    let phone = Phone::paired_at(&mac, patient);
    let error = phone.add(&"x".repeat(1024 * 1024)).unwrap_err();
    assert_eq!(error.message, "That is too large to send.");
    assert_eq!(added(&mac), 0);
    mac.book.big.store(16 * 1024 * 1024, Ordering::SeqCst);
    let big = json!({ "module": "notes", "name": "big", "input": null });
    let error = phone.call("module_query", big).unwrap_err();
    assert_eq!(error.message, "That answer is too large to send.");
}

#[test]
fn unpaired_devices_get_only_a_few_places() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);
    // Four at once from one address.
    let mut held: Vec<Raw> = (0..4).map(|_| Raw::connect(port)).collect();
    for raw in &mut held {
        assert_eq!(raw.ask("GET", "/hello", "").unwrap().status, 200);
    }
    assert!(Raw::connect(port).ask("GET", "/hello", "").is_none());
}

#[test]
fn a_paired_device_gets_through_while_a_hundred_unknown_sockets_sit_open() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);
    // Half never start TLS; the others do, with keys nobody knows.
    let silent: Vec<_> = (0..50).map(|_| common::raw::tcp(port)).collect();
    let mut strangers: Vec<Raw> = (0..50).map(|_| Raw::connect(port)).collect();
    for stranger in &mut strangers {
        let _ = stranger.ask("GET", "/hello", "");
    }
    for n in 0..3 {
        phone.companion.network_changed();
        phone.add("milk").unwrap();
        assert_eq!(added(&mac), n + 1);
    }
    drop((silent, strangers));
}

/// Pace that leaves quiet connections open while a test fills the places.
fn unhurried() -> talaria_link::Pace {
    let mut unhurried = pace();
    unhurried.request = Duration::from_secs(20);
    unhurried
}

#[test]
fn paired_devices_have_sixty_four_places() {
    let mac = Mac::with(MacSetup {
        pace: unhurried(),
        ..MacSetup::default()
    });
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);
    let identity = common::raw::pair(&link);
    let connect = || {
        let mut raw = Raw::with(port, identity.clone());
        let answered = raw.ask("GET", "/hello", "").is_some();
        answered.then_some(raw)
    };
    let mut held: Vec<Raw> = (0..64).filter_map(|_| connect()).collect();
    assert_eq!(held.len(), 64);
    assert!(connect().is_none());
    // A place given up is taken again.
    held.pop();
    let end = Instant::now() + Duration::from_secs(5);
    while connect().is_none() {
        assert!(Instant::now() < end, "the place never came free");
        std::thread::yield_now();
    }
}

#[test]
fn a_body_that_stops_coming_is_given_up() {
    let mut brief = pace();
    brief.request = Duration::from_millis(300);
    let mac = Mac::with(MacSetup {
        pace: brief,
        ..MacSetup::default()
    });
    let (link, _) = mac.show_code();
    let identity = common::raw::pair(&link);
    let mut raw = Raw::with(Mac::port(&link), identity);
    let started = Instant::now();
    raw.write("POST /call HTTP/1.1\r\nhost: talaria.local\r\ncontent-length: 100\r\n\r\n{\"me");
    let answer = common::raw::read_answer(&mut raw.tls).unwrap();
    assert_eq!(answer.status, 408);
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_peer_that_does_not_read_loses_its_connection() {
    let mut brief = pace();
    brief.unread = Duration::from_millis(300);
    let mac = Mac::with(MacSetup {
        pace: brief,
        ..MacSetup::default()
    });
    // Far more than the sockets hold.
    let size = 8 * 1024 * 1024;
    mac.book.big.store(size, Ordering::SeqCst);
    let (link, _) = mac.show_code();
    let identity = common::raw::pair(&link);
    let mut raw = Raw::with(Mac::port(&link), identity);
    let call = r#"{"method":"module_query","params":{"module":"notes","name":"big"}}"#;
    let headers = [("host", "talaria.local")];
    assert!(raw.write(&common::raw::request("POST", "/call", &headers, call)));
    // Once the answer has begun, not reading it is the thing under test.
    // Writing so large an answer takes a debug build a while, more so on a busy machine.
    raw.tls
        .sock
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    raw.tls.sock.peek(&mut [0]).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let mut read = 0;
    let mut buffer = vec![0; 64 * 1024];
    while let Ok(more @ 1..) = std::io::Read::read(&mut raw.tls, &mut buffer) {
        read += more;
    }
    assert!(read < size, "the whole answer was still sent: {read}");
}

#[test]
fn a_change_still_running_is_waited_for_however_long_it_takes() {
    let mac = Mac::new();
    let mut brief = pace();
    brief.answer = Duration::from_millis(200);
    brief.retry_for = Duration::from_millis(400);
    let (link, _) = mac.show_code();
    let phone = Phone::with(false, brief);
    phone.companion.pair_link(&link).unwrap();
    let (started, release) = mac.book.hold();
    let companion = phone.companion.clone();
    let call = std::thread::spawn(move || companion.call("module_act", act("add_slowly", "milk")));
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    // Several times what an unanswered change is given.
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!call.is_finished());
    release.send(()).unwrap();
    assert_eq!(call.join().unwrap().unwrap()["message"], "Note added.");
    assert_eq!(added(&mac), 1);
}

#[test]
fn a_call_does_not_wait_for_the_next_attempt_to_follow() {
    let mut mac = Mac::new();
    let (link, _) = mac.show_code();
    let mut slow = pace();
    slow.backoff = vec![];
    slow.backoff_steady = Duration::from_mins(5);
    let phone = Phone::with(false, slow);
    phone.companion.pair_link(&link).unwrap();
    mac.wait(|v| v["devices"][0]["connected"] == true);
    mac.link.stop();
    phone.wait("the Mac going", |c| !c.status().reachable);
    mac.restart();
    phone.list().unwrap();
    // Following again did not wait five minutes either.
    mac.wait(|v| v["devices"][0]["connected"] == true);
}

/// Counts what `on_checking` says.
fn checks(phone: &Phone) -> std::sync::mpsc::Receiver<()> {
    let (tell, told) = std::sync::mpsc::channel();
    phone.companion.on_checking(move || {
        let _ = tell.send(());
    });
    told
}

#[test]
fn a_lost_answer_is_said_to_be_checked_once() {
    let mac = Mac::new();
    let (phone, proxy) = through_a_proxy(&mac, pace());
    let checked = checks(&phone);
    phone.list().unwrap();
    // Several askings fail before one gets through.
    proxy.cut_replies();
    proxy.refuse(true);
    let companion = phone.companion.clone();
    let call = std::thread::spawn(move || companion.call("module_act", act("add", "milk")));
    checked.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    proxy.refuse(false);
    call.join().unwrap().unwrap();
    assert_eq!(added(&mac), 1);
    assert!(checked.try_recv().is_err(), "said twice");
}

#[test]
fn a_change_that_is_only_slow_is_not_said_to_be_checked() {
    let mac = Mac::new();
    let mut brief = pace();
    // Each asking has ample time to be told "still running", or it would rightly count as not
    // reached.
    brief.answer = Duration::from_millis(600);
    let (phone, _proxy) = through_a_proxy(&mac, brief);
    let checked = checks(&phone);
    let (started, release) = mac.book.hold();
    let companion = phone.companion.clone();
    let call = std::thread::spawn(move || companion.call("module_act", act("add_slowly", "milk")));
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    // Given up on and asked for again several times over.
    std::thread::sleep(Duration::from_secs(2));
    release.send(()).unwrap();
    call.join().unwrap().unwrap();
    assert!(checked.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn a_removal_whose_answer_is_lost_is_heard_at_the_next_asking() {
    let mut pace_of_mac = pace();
    pace_of_mac.told_grace = Duration::from_secs(2);
    let mac = Mac::with(MacSetup {
        pace: pace_of_mac,
        ..MacSetup::default()
    });
    let (phone, proxy) = through_a_proxy(&mac, pace());
    mac.wait(|v| v["devices"][0]["connected"] == true);
    let id = mac.device_id("Sam's phone");
    let dir = phone.close();
    mac.wait(|v| v["devices"][0]["connected"] == false);
    mac.call("device_remove", json!({ "id": id })).unwrap();

    proxy.lose_first_answer();
    let phone = Phone::opened(dir);
    phone.wait("removal", |c| c.status().removed);
    assert_eq!(proxy.cut(), 1, "the first answer was not lost");
}

#[test]
fn a_removal_the_phone_asked_for_is_not_announced_to_it() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let _other = Phone::paired(&mac);
    let own = |phone: &Phone| {
        let view = phone.call("devices_list", Value::Null).unwrap();
        let all = view["devices"].as_array().unwrap();
        all.iter().find(|d| d["current"] == true).unwrap()["id"].clone()
    };
    phone.list().unwrap();
    let view = phone
        .call("device_remove", json!({ "id": own(&phone) }))
        .unwrap();
    assert_eq!(view["devices"], json!([]));
    let status = phone.companion.status();
    assert!(!status.paired && !status.removed, "{status:?}");
    assert!(!phone.dir.path().join("saved").exists());

    // One made on the Mac is announced, until the phone is paired again.
    let (link, _) = mac.show_code();
    phone.companion.pair_link(&link).unwrap();
    mac.call("device_remove", json!({ "id": own(&phone) }))
        .unwrap();
    phone.wait("removal", |c| c.status().removed);
    let (link, _) = mac.show_code();
    let status = phone.companion.pair_link(&link).unwrap();
    assert!(status.paired && !status.removed);
}

/// Whether the copy of the notes' list is known to be what the Mac has.
fn current(phone: &Phone) -> Option<bool> {
    phone
        .companion
        .saved("module_query", list())
        .and_then(|copy| copy.current)
}

fn wait_current(phone: &Phone, what: &str, wanted: bool) {
    phone.wait(what, |c| {
        c.saved("module_query", list())
            .is_some_and(|copy| copy.current == Some(wanted))
    });
}

#[test]
fn a_saved_copy_is_current_until_something_changes_on_the_mac() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.list().unwrap();
    wait_current(&phone, "its copy as current", true);

    mac.call("module_act", act("add", "eggs")).unwrap();
    wait_current(&phone, "its copy as old", false);

    phone.list().unwrap();
    wait_current(&phone, "the new copy as current", true);
}

#[test]
fn a_phone_that_was_away_takes_no_copy_for_current_until_it_hears_the_mac() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.list().unwrap();
    wait_current(&phone, "its copy as current", true);

    phone.companion.foreground(false);
    assert_eq!(current(&phone), Some(false), "nothing is heard while away");
    phone.companion.foreground(true);
    wait_current(&phone, "nothing changed while it was away", true);

    phone.companion.foreground(false);
    mac.call("module_act", act("add", "eggs")).unwrap();
    phone.drain();
    phone.companion.foreground(true);
    assert!(phone.heard(), "the phone never listened again");
    assert_eq!(current(&phone), Some(false));
}

#[test]
fn a_restarted_mac_leaves_every_copy_unsure_until_it_is_read_again() {
    let mut mac = Mac::new();
    let phone = Phone::paired(&mac);
    phone.list().unwrap();
    wait_current(&phone, "its copy as current", true);

    mac.link.stop();
    phone.wait("the Mac going", |c| !c.status().reachable);
    assert_eq!(current(&phone), Some(false));
    mac.restart();
    phone.wait_reachable();
    assert_eq!(current(&phone), Some(false), "another start of the engine");
    phone.list().unwrap();
    wait_current(&phone, "the new copy as current", true);
}

#[test]
fn a_phone_started_again_learns_that_its_copies_are_still_current() {
    let mac = Mac::new();
    let mut phone = Phone::paired(&mac);
    phone.list().unwrap();
    wait_current(&phone, "its copy as current", true);
    phone.reopen(7);
    wait_current(&phone, "the copy of before as current", true);
}

/// What the phone has heard changed, put together, from the next change on.
fn listening(phone: &Phone) -> impl Fn() -> Changes {
    let heard = Arc::new(Mutex::new(Changes::default()));
    let into = heard.clone();
    phone
        .companion
        .on_change(move |changes| into.lock().unwrap().merge(changes));
    move || heard.lock().unwrap().clone()
}

#[test]
fn a_change_that_names_its_module_leaves_other_copies_current() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let home = |phone: &Phone| {
        let copy = phone.companion.saved("home", Value::Null);
        copy.and_then(|copy| copy.current)
    };
    phone.list().unwrap();
    phone.call("home", Value::Null).unwrap();
    wait_current(&phone, "its copy as current", true);
    let heard = listening(&phone);

    mac.link.changed(Touched::Module("other"));
    phone.wait("the change", |_| !heard().is_empty());
    assert_eq!(heard().modules(), Some(vec!["other".to_owned()]));
    assert_eq!(current(&phone), Some(true), "its module was not touched");
    assert_eq!(home(&phone), Some(false), "Home may show any module");

    mac.call("module_act", act("add", "eggs")).unwrap();
    wait_current(&phone, "its copy as old", false);
    mac.link.changed(Touched::Module("other"));
    phone.list().unwrap();
    wait_current(&phone, "the new copy as current", true);

    mac.link.changed(Touched::Everything);
    wait_current(&phone, "every copy as old", false);
    phone.wait("everything", |_| heard().modules().is_none());
}

#[test]
fn many_changes_at_once_are_all_heard() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let heard = listening(&phone);
    for _ in 0..500 {
        mac.link.changed(Touched::Module("first"));
    }
    mac.link.changed(Touched::Module("last"));
    // Named, or too far behind to be: never left out.
    phone.wait("the last of them", |_| {
        heard()
            .modules()
            .is_none_or(|modules| modules.contains(&"last".to_owned()))
    });
}
