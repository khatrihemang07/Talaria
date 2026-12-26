//! Browsers: the listener on 127.0.0.1 and what is asked of Tailscale.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::Write;
use std::net::{TcpListener, TcpStream};

use common::raw::{Answer, read_answer, request, tcp};
use common::{Mac, MacSetup, Phone, RUNNING};
use serde_json::{Value, json};
use talaria_link::TailscaleError;

const HOST: &str = "sams-mac.example.ts.net:47413";
const ORIGIN: &str = "https://sams-mac.example.ts.net:47413";

/// Turns browser access on and returns the port the listener took.
fn turn_on(mac: &Mac) -> u16 {
    let view = mac
        .call("browser_access_set", json!({ "enabled": true }))
        .unwrap();
    assert_eq!(view["browser"]["state"], "ready", "{view}");
    assert_eq!(view["browser"]["address"], ORIGIN);
    let asked = mac.tailscale.changes();
    let target = asked.last().unwrap().rsplit(':').next().unwrap();
    target.parse().unwrap()
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Answer {
    let mut stream = tcp(port);
    stream
        .write_all(request(method, path, headers, body).as_bytes())
        .unwrap();
    read_answer(&mut stream).unwrap()
}

/// A request as the interface's own page makes it.
fn post(port: u16, path: &str, cookie: &str, body: &str) -> Answer {
    let mut headers = vec![
        ("host", HOST),
        ("origin", ORIGIN),
        ("content-type", "application/json"),
        ("user-agent", "Mozilla/5.0 (iPad)"),
    ];
    if !cookie.is_empty() {
        headers.push(("cookie", cookie));
    }
    send(port, "POST", path, &headers, body)
}

fn start_pairing(mac: &Mac) -> (String, String) {
    let view = mac
        .call("device_pair_start", json!({ "kind": "browser" }))
        .unwrap();
    let pairing = &view["pairing"];
    assert_eq!(pairing["address"], format!("{ORIGIN}/pair"));
    let digits = pairing["code"].as_str().unwrap().to_owned();
    (digits, pairing["qr"].as_str().unwrap().to_owned())
}

/// Pairs and returns the cookie.
fn pair(mac: &Mac, port: u16) -> String {
    let (digits, _) = start_pairing(mac);
    let answer = post(port, "/pair", "", &json!({ "code": digits }).to_string());
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body, r#"{"name":"Sam's Mac"}"#);
    let cookie = answer.header("raw-cookie").unwrap();
    assert!(cookie.starts_with("__Host-talaria-47413="), "{cookie}");
    let wanted = "; Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age=34560000";
    assert!(cookie.ends_with(wanted), "{cookie}");
    cookie.split(';').next().unwrap().to_owned()
}

#[test]
fn turning_access_on_serves_our_port_only() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    assert_eq!(
        mac.tailscale.changes(),
        [format!("serve --bg --https=47413 http://127.0.0.1:{port}")]
    );
    mac.call("browser_access_set", json!({ "enabled": false }))
        .unwrap();
    assert_eq!(mac.tailscale.changes()[1], "serve --https=47413 off");
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    assert_eq!(mac.devices()["browser"]["state"], "off");
}

#[test]
fn the_secret_in_the_qr_code_pairs_one_browser() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    start_pairing(&mac);
    let link = mac.link.pairing_link().unwrap();
    let secret = link.strip_prefix(&format!("{ORIGIN}/pair#")).unwrap();
    let body = json!({ "secret": secret }).to_string();
    assert_eq!(post(port, "/pair", "", &body).status, 200);
    let again = post(port, "/pair", "", &body);
    assert_eq!(again.status, 400);
    assert!(again.body.contains("That code no longer works"));
    assert_eq!(mac.devices()["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn our_entry_from_the_last_run_is_recognised_and_kept() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    drop(taken);
    let serving = json!({
        "TCP": { "47413": { "HTTPS": true } },
        "Web": { HOST: { "Handlers": { "/": { "Proxy": format!("http://127.0.0.1:{port}") } } } },
    });
    let mac = Mac::with(MacSetup {
        browser_port: port,
        serving: serving.to_string(),
        ..MacSetup::default()
    });
    let view = mac
        .call("browser_access_set", json!({ "enabled": true }))
        .unwrap();
    assert_eq!(view["browser"]["state"], "ready");
    assert_eq!(mac.tailscale.changes(), Vec::<String>::new());
}

#[test]
fn each_reason_tailscale_cannot_serve_is_told_apart() {
    let cases: [(Result<&str, TailscaleError>, &str); 6] = [
        (Err(TailscaleError::NotInstalled), "not_installed"),
        (Err(TailscaleError::Failed), "failed"),
        (Ok("not json"), "failed"),
        (Ok(r#"{"BackendState":"NeedsLogin"}"#), "signed_out"),
        (Ok(r#"{"BackendState":"Stopped"}"#), "signed_out"),
        (
            Ok(
                r#"{"BackendState":"Running","CertDomains":null,"Self":{"DNSName":"a.example.ts.net."}}"#,
            ),
            "no_certificates",
        ),
    ];
    for (status, state) in cases {
        let mac = Mac::new();
        *mac.tailscale.status.lock().unwrap() = status.map(str::to_owned);
        let view = mac
            .call("browser_access_set", json!({ "enabled": true }))
            .unwrap();
        assert_eq!(view["browser"]["state"], state);
        assert_eq!(view["browser"]["enabled"], true);
        assert_eq!(view["browser"]["address"], Value::Null);
        assert_eq!(mac.tailscale.changes(), Vec::<String>::new(), "{state}");
        // Put right, it is noticed at the next look.
        *mac.tailscale.status.lock().unwrap() = Ok(RUNNING.into());
        assert_eq!(mac.devices()["browser"]["state"], "ready");
    }
}

#[test]
fn a_port_used_by_something_else_is_left_alone() {
    let other = r#"{"TCP":{"47413":{"HTTPS":true}},"Web":{"sams-mac.example.ts.net:47413":
        {"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}}}"#;
    let funnelled = r#"{"AllowFunnel":{"sams-mac.example.ts.net:47413":true}}"#;
    let session = r#"{"Foreground":{"abc":{"TCP":{"47413":{"HTTPS":true}}}}}"#;
    let forward = r#"{"TCP":{"47413":{"TCPForward":"127.0.0.1:22"}}}"#;
    for serving in [other, funnelled, session, forward] {
        let mac = Mac::new();
        *mac.tailscale.serve.lock().unwrap() = serving.into();
        let view = mac
            .call("browser_access_set", json!({ "enabled": true }))
            .unwrap();
        assert_eq!(view["browser"]["state"], "port_in_use", "{serving}");
        mac.call("browser_access_set", json!({ "enabled": false }))
            .unwrap();
        assert_eq!(mac.tailscale.changes(), Vec::<String>::new(), "{serving}");
    }
}

#[test]
fn a_browser_pairs_once_and_then_calls_with_its_cookie() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    let (digits, _) = start_pairing(&mac);
    let body = json!({ "code": digits }).to_string();
    let first = post(port, "/pair", "", &body);
    assert_eq!(first.status, 200);
    let again = post(port, "/pair", "", &body);
    assert_eq!(again.status, 400);
    assert!(again.body.contains("That code no longer works"));

    let cookie = first.header("raw-cookie").unwrap();
    let cookie = cookie.split(';').next().unwrap();
    let act = r#"{"method":"module_act","params":{"module":"notes","name":"add","input":{"text":"milk"}}}"#;
    let answer = post(port, "/call", cookie, act);
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(answer.header("raw-cookie").is_some(), "renewed on use");
    let view = mac.devices();
    assert_eq!(view["devices"][0]["name"], "iPad browser");
    assert_eq!(view["devices"][0]["kind"], "browser");

    // Only the token's hash is kept.
    let stored = std::fs::read_to_string(mac.dir.path().join("link/devices.json")).unwrap();
    let token = cookie.split_once('=').unwrap().1;
    assert_eq!(token.len(), 43);
    assert!(!stored.contains(token));
}

#[test]
fn a_request_from_elsewhere_or_without_the_cookie_is_refused() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    let cookie = pair(&mac, port);
    let call = r#"{"method":"home"}"#;
    let json_type = ("content-type", "application/json");
    let ours = ("cookie", cookie.as_str());
    let refused = [
        (vec![("host", "evil.example.com"), json_type, ours], 421),
        (vec![("host", "127.0.0.1"), json_type, ours], 421),
        (vec![json_type, ours], 421),
        (
            vec![
                ("host", HOST),
                ("host", "evil.example.com"),
                json_type,
                ours,
            ],
            421,
        ),
        (
            vec![
                ("host", HOST),
                ("origin", "https://evil.example.com"),
                json_type,
                ours,
            ],
            403,
        ),
        (
            vec![("host", HOST), ("origin", "null"), json_type, ours],
            403,
        ),
        (vec![("host", HOST), ours], 415),
        (
            vec![("host", HOST), ("content-type", "text/plain"), ours],
            415,
        ),
        (vec![("host", HOST), json_type], 401),
        (
            vec![
                ("host", HOST),
                json_type,
                ("cookie", "__Host-talaria-47413=guess"),
            ],
            401,
        ),
    ];
    for (headers, status) in refused {
        let answer = send(port, "POST", "/call", &headers, call);
        assert_eq!(answer.status, status, "{headers:?}");
    }
    let stream = send(port, "GET", "/changes", &[("host", HOST)], "");
    assert_eq!(stream.status, 401);
    assert!(stream.body.contains("not_paired"));
    assert_eq!(post(port, "/call", &cookie, call).status, 200);
}

#[test]
fn interface_files_are_public_and_every_answer_is_locked_down() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    for path in ["/", "/pair", "/index.html"] {
        let page = send(port, "GET", path, &[("host", HOST)], "");
        assert_eq!(
            (page.status, page.header("content-type")),
            (200, Some("text/html")),
            "{path}"
        );
    }
    let hello = send(port, "GET", "/hello", &[("host", HOST)], "");
    assert!(hello.body.contains(r#""product":"talaria""#));
    for (path, status) in [("/app.js", 200), ("/secret", 404)] {
        let answer = send(port, "GET", path, &[("host", HOST)], "");
        assert_eq!(answer.status, status);
        let policy = answer.header("content-security-policy").unwrap();
        assert!(policy.contains("default-src 'self'"));
        assert!(policy.contains("frame-ancestors 'none'"));
        assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(answer.header("referrer-policy"), Some("no-referrer"));
    }
}

#[test]
fn wrong_browser_codes_are_counted_and_the_third_ends_it() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    let (digits, _) = start_pairing(&mac);
    for body in [r#"{"secret":"guess"}"#, "not json", "{}"] {
        assert_eq!(post(port, "/pair", "", body).status, 400, "{body}");
    }
    assert_eq!(mac.devices()["pairing"], Value::Null);
    let right = post(port, "/pair", "", &json!({ "code": digits }).to_string());
    assert_eq!(right.status, 400);
    assert_eq!(mac.devices()["devices"], json!([]));
}

#[test]
fn a_browser_code_does_not_pair_a_phone_and_needs_access_on() {
    let mac = Mac::new();
    let error = mac
        .call("device_pair_start", json!({ "kind": "browser" }))
        .unwrap_err();
    assert_eq!(error.message, "Turn on access from browsers first.");

    let port = turn_on(&mac);
    mac.show_code();
    let answer = post(port, "/pair", "", r#"{"code":"00000000"}"#);
    assert!(answer.body.contains("That code no longer works"));
    start_pairing(&mac);
    let phone = Phone::new();
    let link = mac.link.pairing_link().unwrap();
    let error = phone.companion.pair_link(&link).unwrap_err();
    assert_eq!(error.message, "That is not a Talaria pairing code.");
}

#[test]
fn a_removed_browser_is_refused_and_its_stream_ends() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    let cookie = pair(&mac, port);
    let mut stream = tcp(port);
    let headers = [("host", HOST), ("cookie", cookie.as_str())];
    stream
        .write_all(request("GET", "/changes", &headers, "").as_bytes())
        .unwrap();
    mac.wait(|v| v["devices"][0]["connected"] == true);
    let id = mac.device_id("iPad browser");
    mac.call("device_remove", json!({ "id": id })).unwrap();
    let mut said = String::new();
    let mut buffer = [0; 1024];
    while let Ok(read @ 1..) = std::io::Read::read(&mut stream, &mut buffer) {
        said.push_str(&String::from_utf8_lossy(&buffer[..read]));
        if said.contains("event: removed") {
            break;
        }
    }
    assert!(said.contains("event: removed"), "{said}");
    assert_eq!(
        post(port, "/call", &cookie, r#"{"method":"home"}"#).status,
        401
    );
}

#[test]
fn an_ipad_that_calls_itself_a_mac_is_named_an_ipad_when_it_is_touched() {
    let mac = Mac::new();
    let port = turn_on(&mac);
    let headers = [
        ("host", HOST),
        ("origin", ORIGIN),
        ("content-type", "application/json"),
        (
            "user-agent",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
        ),
    ];
    for touch in [true, false] {
        let (digits, _) = start_pairing(&mac);
        let body = json!({ "code": digits, "touch": touch }).to_string();
        let answer = send(port, "POST", "/pair", &headers, &body);
        assert_eq!(answer.status, 200, "{}", answer.body);
    }
    let view = mac.devices();
    assert_eq!(view["devices"][0]["name"], "iPad browser");
    assert_eq!(view["devices"][1]["name"], "Mac browser");
}

/// The newest entry of Activity.
fn newest(mac: &Mac) -> Value {
    mac.call("activity_page", Value::Null).unwrap()["entries"][0].clone()
}

#[test]
fn turning_access_on_is_recorded_as_it_went() {
    let mac = Mac::new();
    turn_on(&mac);
    let entry = newest(&mac);
    assert_eq!(entry["title"], "Browser access");
    assert_eq!(
        (&entry["state"], &entry["detail"]),
        (&json!("done"), &json!("Turned on"))
    );

    let taken = r#"{"TCP":{"47413":{"TCPForward":"127.0.0.1:22"}}}"#;
    let cases = [
        (
            Ok(RUNNING),
            taken,
            "The port Talaria serves browsers on is already in use.",
        ),
        (
            Err(TailscaleError::NotInstalled),
            "{}",
            "Tailscale is not installed on this Mac.",
        ),
        (
            Err(TailscaleError::Failed),
            "{}",
            "Tailscale could not serve Talaria.",
        ),
    ];
    for (status, serving, reason) in cases {
        let mac = Mac::new();
        *mac.tailscale.status.lock().unwrap() = status.map(str::to_owned);
        *mac.tailscale.serve.lock().unwrap() = serving.into();
        let view = mac
            .call("browser_access_set", json!({ "enabled": true }))
            .unwrap();
        // The choice stands, so that it works once the reason is gone.
        assert_eq!(view["browser"]["enabled"], true);
        let entry = newest(&mac);
        assert_eq!(
            (&entry["state"], &entry["detail"]),
            (&json!("failed"), &json!(reason))
        );
    }
}
