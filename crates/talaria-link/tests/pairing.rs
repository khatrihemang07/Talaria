//! Pairing, through `Link` and `Companion` over real sockets.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::net::TcpListener;
use std::time::Duration;

use common::raw::{Answer, Raw, tcp};
use common::{Mac, MacSetup, Phone, pace};
use serde_json::{Value, json};
use talaria_core::ErrorCode;
use talaria_link::net::{hex, unhex};
use talaria_link::pair::exchange::{Exchange, Side};

fn refused(phone: &Phone, link: &str) -> String {
    phone.companion.pair_link(link).unwrap_err().message
}

fn wrong_code(digits: &str) -> String {
    let first = if digits.starts_with('0') { "1" } else { "0" };
    format!("{first}{}", &digits[1..])
}

/// The same link with another secret.
fn wrong_secret(link: &str) -> String {
    let (start, _) = link.split_once("&t=").unwrap();
    format!("{start}&t=AAAAAAAAAAAAAAAAAAAAAA")
}

#[test]
fn a_scanned_code_pairs_and_both_sides_keep_each_other() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let phone = Phone::new();
    let status = phone.companion.pair_link(&link).unwrap();
    assert!(status.paired && !status.removed);
    assert_eq!(status.engine_name.as_deref(), Some("Sam's Mac"));

    let view = mac.wait(|v| v["devices"][0]["connected"] == true);
    assert_eq!(view["devices"][0]["name"], "Sam's phone");
    assert_eq!(view["devices"][0]["kind"], "android");
    assert_eq!(view["devices"][0]["current"], false);
    assert!(
        view["devices"][0]["lastSeen"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
    assert_eq!(view["pairing"], Value::Null);
    let seen = phone.call("devices_list", Value::Null).unwrap();
    assert_eq!(seen["devices"][0]["current"], true);
}

#[test]
fn a_typed_address_and_code_pair_too() {
    let mac = Mac::new();
    let (_, digits) = mac.show_code();
    let view = mac.devices();
    let address = view["pairing"]["address"].as_str().unwrap();
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    assert_eq!(view["pairing"]["secondsLeft"], 60);
    assert!(
        view["pairing"]["qr"]
            .as_str()
            .unwrap()
            .starts_with("M0 0h7")
    );
    let phone = Phone::new();
    let status = phone.companion.pair_code(address, &digits).unwrap();
    assert!(status.paired);
    phone.wait_reachable();
}

#[test]
fn a_code_works_once() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let first = Phone::new();
    first.companion.pair_link(&link).unwrap();
    let second = Phone::new();
    assert_eq!(
        refused(&second, &link),
        "That code no longer works. Choose New code on your Mac."
    );
    assert!(!second.companion.status().paired);
    assert_eq!(mac.devices()["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn a_code_tried_by_many_at_once_pairs_one() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let phones: Vec<Phone> = (0..5).map(|_| Phone::new()).collect();
    let paired = std::thread::scope(|scope| {
        let tries: Vec<_> = phones
            .iter()
            .map(|p| {
                let (companion, link) = (p.companion.clone(), &link);
                scope.spawn(move || companion.pair_link(link).is_ok())
            })
            .collect();
        tries
            .into_iter()
            .filter_map(|t| t.join().ok()?.then_some(()))
            .count()
    });
    assert_eq!(paired, 1);
    assert_eq!(mac.devices()["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn the_third_wrong_try_ends_the_code_whichever_way_each_came() {
    let mac = Mac::new();
    let (link, digits) = mac.show_code();
    let address = mac.devices()["pairing"]["address"]
        .as_str()
        .unwrap()
        .to_owned();
    let phone = Phone::new();
    assert_eq!(
        refused(&phone, &wrong_secret(&link)),
        "That code is not right. 2 tries left."
    );
    let typed = phone.companion.pair_code(&address, &wrong_code(&digits));
    assert_eq!(
        typed.unwrap_err().message,
        "That code is not right. 1 try left."
    );
    assert_eq!(
        refused(&phone, &wrong_secret(&link)),
        "Three wrong tries, so that code no longer works. Choose New code on your Mac."
    );
    assert_eq!(mac.devices()["pairing"], Value::Null);
    // With nothing paired and no code, nothing listens.
    let error = phone.companion.pair_link(&link).unwrap_err();
    assert_eq!(error.code, ErrorCode::Unreachable);
}

/// Starts an exchange on `raw`, as a companion with `password` would.
fn start(raw: &mut Raw, password: &str) -> Exchange {
    let exchange = Exchange::start(Side::Companion, password);
    let body = json!({
        "step": "start", "by": "code", "sandbox": false, "spake": hex(exchange.message()),
    });
    let answer = raw.ask("POST", "/pair", &body.to_string()).unwrap();
    assert_eq!(answer.status, 200, "{}", answer.body);
    exchange
}

fn message(answer: &Answer) -> String {
    let body: Value = serde_json::from_str(&answer.body).unwrap();
    body["message"].as_str().unwrap().into()
}

#[test]
fn a_garbled_or_cut_off_proof_counts_as_a_try() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);

    let mut garbled = Raw::connect(port);
    start(&mut garbled, "00000000");
    let answer = garbled.ask("POST", "/pair", "{not json").unwrap();
    assert_eq!(answer.status, 400);

    // The head promises more than is ever sent, and the connection is dropped.
    let mut cut = Raw::connect(port);
    start(&mut cut, "00000000");
    assert!(cut.write(
        "POST /pair HTTP/1.1\r\nhost: talaria.local\r\ncontent-length: 200\r\n\r\n{\"step\":"
    ));
    cut.tls.sock.shutdown(std::net::Shutdown::Both).unwrap();
    drop(cut);

    let mut last = Raw::connect(port);
    start(&mut last, "00000000");
    // The cut off try is counted when the Mac notices; only then is this the third.
    let end = std::time::Instant::now() + Duration::from_secs(5);
    let phone = Phone::new();
    let mut said = refused(&phone, &wrong_secret(&link));
    while said == "That code is not right. 2 tries left." && std::time::Instant::now() < end {
        said = refused(&phone, &wrong_secret(&link));
    }
    assert!(
        said.starts_with("Three wrong tries") || said.starts_with("That code no longer works"),
        "{said}"
    );
    assert_eq!(mac.devices()["pairing"], Value::Null);
}

#[test]
fn a_proof_after_the_code_has_ended_is_refused_even_if_right() {
    let mac = Mac::new();
    let (link, digits) = mac.show_code();
    let port = Mac::port(&link);
    let digits: String = digits.split(' ').collect();
    let mut waiting = Raw::connect(port);
    let exchange = Exchange::start(Side::Companion, &digits);
    let body = json!({
        "step": "start", "by": "code", "sandbox": false, "spake": hex(exchange.message()),
    });
    let reply = waiting.ask("POST", "/pair", &body.to_string()).unwrap();
    let reply: Value = serde_json::from_str(&reply.body).unwrap();
    let theirs = unhex(reply["spake"].as_str().unwrap()).unwrap();
    let engine = waiting.engine_key();
    let shared = exchange
        .finish(&theirs, &waiting.identity.public_key(), &engine)
        .unwrap();
    mac.call("device_pair_cancel", Value::Null).unwrap();
    let proof = json!({
        "step": "finish", "proof": hex(&shared.proof(Side::Companion)), "name": "Late",
    });
    let answer = waiting.ask("POST", "/pair", &proof.to_string()).unwrap();
    assert_eq!(
        message(&answer),
        "That code no longer works. Choose New code on your Mac."
    );
    assert_eq!(mac.devices()["devices"], json!([]));
}

#[test]
fn an_expired_code_is_refused() {
    let mut quick = pace();
    quick.code_life = Duration::from_millis(100);
    let mac = Mac::with(MacSetup {
        pace: quick,
        ..MacSetup::default()
    });
    let (link, _) = mac.show_code();
    mac.wait(|v| v["pairing"] == Value::Null);
    let phone = Phone::new();
    let error = phone.companion.pair_link(&link).unwrap_err();
    assert_eq!(error.code, ErrorCode::Unreachable);
}

#[test]
fn a_cancelled_code_is_refused_while_another_device_keeps_the_mac_listening() {
    let mac = Mac::new();
    let _kept = Phone::paired(&mac);
    let (link, digits) = mac.show_code();
    let address = mac.devices()["pairing"]["address"]
        .as_str()
        .unwrap()
        .to_owned();
    mac.call("device_pair_cancel", Value::Null).unwrap();
    let phone = Phone::new();
    let gone = "That code no longer works. Choose New code on your Mac.";
    assert_eq!(refused(&phone, &link), gone);
    let typed = phone.companion.pair_code(&address, &digits);
    assert_eq!(typed.unwrap_err().message, gone);
}

#[test]
fn a_new_code_replaces_the_one_shown() {
    let mac = Mac::new();
    let (old, _) = mac.show_code();
    let (new, _) = mac.show_code();
    let phone = Phone::new();
    assert_eq!(
        refused(&phone, &old),
        "That code is not right. 2 tries left."
    );
    phone.companion.pair_link(&new).unwrap();
}

#[test]
fn the_sandbox_and_the_real_app_refuse_each_other_and_say_so() {
    let sandbox = Mac::with(MacSetup {
        sandbox: true,
        ..MacSetup::default()
    });
    let (link, digits) = sandbox.show_code();
    let address = sandbox.devices()["pairing"]["address"]
        .as_str()
        .unwrap()
        .to_owned();
    let real = Phone::new();
    let said =
        "That code is from Talaria Sandbox, and this is your real Talaria. They cannot be paired.";
    assert_eq!(refused(&real, &link), said);
    let typed = real.companion.pair_code(&address, &digits);
    assert_eq!(typed.unwrap_err().message, said);

    let real_mac = Mac::new();
    let (link, _) = real_mac.show_code();
    let sandbox_phone = Phone::with(true, pace());
    assert_eq!(
        refused(&sandbox_phone, &link),
        "That code is from your real Talaria, and this is the Sandbox. They cannot be paired."
    );
    // Neither cost a try.
    real.companion.pair_link(&link).unwrap();
}

#[test]
fn what_is_not_a_code_or_an_address_is_said_to_be_so() {
    let phone = Phone::new();
    let said = |r: Result<_, talaria_core::AppError>| {
        r.map(|_: talaria_link::CompanionStatus| ())
            .unwrap_err()
            .message
    };
    assert_eq!(
        said(phone.companion.pair_link("https://example.com")),
        "That is not a Talaria pairing code."
    );
    assert_eq!(
        said(phone.companion.pair_code("mac.local", "12")),
        "The code is 8 digits."
    );
    assert_eq!(
        said(phone.companion.pair_code("http://mac", "48210937")),
        "That isn’t a host name or an IP address."
    );
}

#[test]
fn nothing_listens_until_a_code_shows_or_a_device_is_paired() {
    // A port that is free now, to be the configured one.
    let port = TcpListener::bind("0.0.0.0:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mac = Mac::with(MacSetup {
        app_port: port,
        ..MacSetup::default()
    });
    let listening = || std::net::TcpStream::connect(("127.0.0.1", port)).is_ok();
    assert!(!listening());
    let (link, _) = mac.show_code();
    assert_eq!(Mac::port(&link), port);
    assert!(listening());
    mac.call("device_pair_cancel", Value::Null).unwrap();
    assert!(!listening());

    let phone = Phone::paired(&mac);
    assert!(listening());
    let id = mac.device_id("Sam's phone");
    mac.call("device_remove", json!({ "id": id })).unwrap();
    phone.wait("removal", |c| c.status().removed);
    mac.wait_closed(port);
}

#[test]
fn a_taken_port_gives_way_to_a_free_one_which_the_code_names() {
    let taken = TcpListener::bind("0.0.0.0:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let mac = Mac::with(MacSetup {
        app_port: port,
        ..MacSetup::default()
    });
    let (link, _) = mac.show_code();
    assert_ne!(Mac::port(&link), port);
    Phone::new().companion.pair_link(&link).unwrap();
}

#[test]
fn an_unknown_key_reaches_only_hello_and_pairing_and_only_while_a_code_shows() {
    let mac = Mac::new();
    let _kept = Phone::paired(&mac);
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);

    let hello = Raw::connect(port).ask("GET", "/hello", "").unwrap();
    assert_eq!(hello.status, 200);
    let hello: Value = serde_json::from_str(&hello.body).unwrap();
    assert_eq!(hello["product"], "talaria");
    assert_eq!(hello["protocol"], 1);
    assert_eq!(hello["sandbox"], false);
    for (method, path) in [("POST", "/call"), ("GET", "/changes"), ("GET", "/other")] {
        let call = r#"{"method":"home"}"#;
        let body = if method == "POST" { call } else { "" };
        let answer = Raw::connect(port).ask(method, path, body).unwrap();
        assert_eq!(answer.status, 403, "{path}");
        assert_eq!(answer.body, "", "{path}");
    }

    let mut open_from_before = Raw::connect(port);
    assert_eq!(
        open_from_before.ask("GET", "/hello", "").unwrap().status,
        200
    );
    mac.call("device_pair_cancel", Value::Null).unwrap();
    // The connection made while the code showed is worth nothing now.
    assert_eq!(
        open_from_before.ask("GET", "/hello", "").unwrap().status,
        403
    );
    assert!(Raw::connect(port).ask("GET", "/hello", "").is_none());
}

#[test]
fn an_oversized_or_unfinished_request_is_dropped() {
    let mac = Mac::new();
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);

    let long = format!(
        "GET /hello HTTP/1.1\r\nhost: talaria.local\r\nx: {}\r\n\r\n",
        "a".repeat(20_000)
    );
    let mut head = Raw::connect(port);
    head.write(&long);
    let answer = common::raw::read_answer(&mut head.tls);
    assert!(answer.is_none_or(|a| a.status == 431));

    let big = "a".repeat(8 * 1024);
    let answer = Raw::connect(port).ask("POST", "/pair", &big);
    assert!(answer.is_none_or(|a| a.status == 413));

    // Saying nothing, before or after the handshake, is cut off.
    let mut silent = Raw::connect(port);
    silent.write("GET /hel");
    assert!(common::raw::read_answer(&mut silent.tls).is_none());
    let mut plain = tcp(port);
    let mut buffer = [0; 16];
    assert!(matches!(
        std::io::Read::read(&mut plain, &mut buffer),
        Ok(0)
    ));
}

#[test]
fn the_link_key_and_the_device_list_are_private_files() {
    use std::os::unix::fs::PermissionsExt;
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    for file in [
        mac.dir.path().join("link/link-key.pk8"),
        mac.dir.path().join("link/devices.json"),
        phone.dir.path().join("companion-key.pk8"),
        phone.dir.path().join("companion.json"),
    ] {
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{file:?}");
    }
}

#[test]
fn a_phone_removed_while_closed_is_still_told_after_a_restart() {
    let mut mac = Mac::new();
    let phone = Phone::paired(&mac);
    let (link, _) = mac.show_code();
    let port = Mac::port(&link);
    mac.call("device_pair_cancel", Value::Null).unwrap();
    phone.call("home", Value::Null).unwrap();
    let id = mac.device_id("Sam's phone");
    let dir = phone.close();
    mac.wait(|v| v["devices"][0]["connected"] == false);
    mac.call("device_remove", json!({ "id": id })).unwrap();
    mac.restart();
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());

    let phone = Phone::opened(dir);
    phone.wait("removal", |c| c.status().removed);
    assert!(!phone.dir.path().join("saved").exists());
    assert!(!phone.dir.path().join("companion-key.pk8").exists());
    mac.wait_closed(port);
}

#[test]
fn a_phone_that_leaves_has_been_told_so_nothing_keeps_listening() {
    let mac = Mac::new();
    let phone = Phone::paired(&mac);
    let (link, _) = mac.show_code();
    mac.call("device_pair_cancel", Value::Null).unwrap();
    phone.companion.unpair();
    mac.wait_closed(Mac::port(&link));
}

#[test]
fn a_port_taken_for_a_moment_is_not_held_against_the_usual_one() {
    let taken = TcpListener::bind("0.0.0.0:0").unwrap();
    let usual = taken.local_addr().unwrap().port();
    let mut mac = Mac::with(MacSetup {
        app_port: usual,
        ..MacSetup::default()
    });
    let stored = |mac: &Mac| {
        let file = mac.dir.path().join("link/devices.json");
        let text = std::fs::read_to_string(file).unwrap_or_else(|_| "{}".into());
        serde_json::from_str::<Value>(&text).unwrap()["appPort"].clone()
    };
    let (link, _) = mac.show_code();
    assert_ne!(Mac::port(&link), usual);
    assert_eq!(stored(&mac), Value::Null);
    mac.call("device_pair_cancel", Value::Null).unwrap();

    // With a phone paired on the other port it is kept, and dropped with the phone.
    let phone = Phone::paired(&mac);
    let other = stored(&mac);
    assert!(
        other.as_u64().is_some_and(|p| p != u64::from(usual)),
        "{other}"
    );
    phone.companion.unpair();
    mac.wait(|v| v["devices"] == json!([]));
    mac.wait_closed(u16::try_from(other.as_u64().unwrap()).unwrap());
    drop(taken);
    mac.restart();
    assert_eq!(stored(&mac), Value::Null);
    let (link, _) = mac.show_code();
    assert_eq!(Mac::port(&link), usual);
}
