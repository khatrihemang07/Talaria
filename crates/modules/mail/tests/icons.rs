//! A sender's icon: fetched once from its own site, through the checks images pass.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::*;
use serde_json::{Value, json};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x10\0\0\0\x10\x08\x06\0\0\0";
const ICO: &[u8] = &[
    0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0, 40, 0, 0, 0, 22, 0, 0, 0, 40, 0, 0, 0, 16, 0, 0,
    0, 32, 0, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0,
];

type Asked = Arc<Mutex<Vec<String>>>;
type Answer = Option<(u16, Vec<(String, String)>, Vec<u8>)>;

/// Serves what `page` says for a path, and keeps the paths.
fn site(
    page: impl Fn(&str) -> Answer + Send + Sync + 'static,
) -> (String, Asked) {
    let asked: Asked = Arc::default();
    let kept = asked.clone();
    let url = serve(move |_, path, _, _| {
        kept.lock().unwrap().push(path.into());
        page(path).or_else(|| Some((404, Vec::new(), Vec::new())))
    });
    (url, asked)
}

#[allow(clippy::unnecessary_wraps)] // As `site` takes it.
fn file(kind: &str, bytes: &[u8]) -> Answer {
    let kind = vec![("Content-Type".into(), kind.into())];
    Some((200, kind, bytes.to_vec()))
}

fn mail(n: u32, from: &str) -> Message {
    let subject = format!("Letter {n}");
    Message::new(&format!("m{n}"), &format!("t{n}"), from, &subject, "Words.").ago(i64::from(n))
}

/// Connected, with sites at `url` and only its port in reach.
fn world(url: &str, messages: Vec<Message>) -> World {
    let mut world = World::new(messages);
    let port: u16 = url.rsplit(':').next().unwrap().parse().unwrap();
    world.reach = Some(Arc::new(move |to: std::net::SocketAddr| to.port() == port));
    let base = url.to_string();
    world.site = Some(Arc::new(move |domain: &str| format!("{base}/{domain}")));
    world.pace.images = Duration::from_millis(400);
    world.start();
    world.connect();
    world.ready();
    world
}

fn placed(world: &World, id: &str, section: &str) {
    world.act(
        "test_place",
        json!({"id": id, "reading": {"section": section}}),
    );
}

fn icon(world: &World, domain: &str) -> Value {
    world.query("icon", json!({ "domain": domain }))["picture"].clone()
}

fn shown(world: &World, domain: &str) -> String {
    until(|| icon(world, domain).as_str().map(String::from))
}

#[test]
fn an_icon_is_fetched_once_for_the_senders_own_domain_after_sorting_is_on() {
    let (url, asked) = site(|path| match path {
        "/shop.co.in/favicon.ico" => file("image/x-icon", ICO),
        _ => None,
    });
    let world = world(
        &url,
        vec![
            mail(1, "Shop <a@news.mail.shop.co.in>"),
            mail(2, "Shop <b@shop.co.in>"),
        ],
    );
    placed(&world, "t1", "reading");
    placed(&world, "t2", "reading");
    thread::sleep(Duration::from_millis(200));
    assert!(asked.lock().unwrap().is_empty());
    world.act("sorting_on", Value::Null);
    assert!(shown(&world, "shop.co.in").starts_with("data:image/x-icon;base64,AAAB"));
    assert_eq!(
        icon(&world, "news.mail.shop.co.in"),
        icon(&world, "shop.co.in")
    );
    thread::sleep(Duration::from_millis(200));
    assert_eq!(*asked.lock().unwrap(), ["/shop.co.in/favicon.ico"]);
}

#[test]
fn nothing_is_asked_for_free_mail_codes_junk_unsure_or_with_icons_off() {
    let (url, asked) = site(|_| file("image/png", PNG));
    let world = world(
        &url,
        vec![
            mail(1, "Sam <sam.r@gmail.com>"),
            mail(2, "Codes <a@codes.example>"),
            mail(3, "Junk <a@junk.example>"),
            mail(4, "Lost <a@lost.example>"),
            mail(5, "Off <a@off.example>"),
        ],
    );
    world.call(
        "module_setting_set",
        json!({"id": "mail", "key": "icons", "value": false}),
    );
    world.act("sorting_on", Value::Null);
    placed(&world, "t1", "people");
    placed(&world, "t2", "accounts/codes");
    placed(&world, "t3", "jobs/junk");
    placed(&world, "t5", "reading");
    thread::sleep(Duration::from_millis(200));
    assert!(asked.lock().unwrap().is_empty());
    world.call(
        "module_setting_set",
        json!({"id": "mail", "key": "icons", "value": true}),
    );
    shown(&world, "off.example");
    thread::sleep(Duration::from_millis(200));
    assert_eq!(*asked.lock().unwrap(), ["/off.example/favicon.ico"]);
}

#[test]
fn the_start_page_names_an_icon_when_there_is_no_favicon() {
    let (url, _) = site(|path| match path {
        "/page.example/" => file(
            "text/html; charset=utf-8",
            b"<html><head><link rel=\"stylesheet\" href=\"a.css\">\
              <link href=\"art/mark.png\" rel=\"shortcut icon\"></head></html>",
        ),
        "/page.example/art/mark.png" => file("image/png", PNG),
        _ => None,
    });
    let world = world(&url, vec![mail(1, "Page <a@page.example>")]);
    world.act("sorting_on", Value::Null);
    placed(&world, "t1", "reading");
    assert!(shown(&world, "page.example").starts_with("data:image/png;base64,"));
}

/// Waits until a domain has been asked about: no picture comes of it.
fn nothing_for(world: &World, asked: &Asked, domain: &str) {
    let prefix = format!("/{domain}/");
    until(|| {
        let asked = asked.lock().unwrap();
        asked.contains(&prefix).then_some(())
    });
    thread::sleep(Duration::from_millis(600));
    assert!(icon(world, domain).is_null(), "{domain}");
}

#[test]
fn a_huge_a_slow_an_svg_or_a_bomb_is_no_icon_and_is_not_asked_again() {
    let (url, asked) = site(|path| {
        if path.starts_with("/huge.example/favicon") {
            let mut big = PNG.to_vec();
            big.resize(101 * 1024, 0);
            file("image/png", &big)
        } else if path.starts_with("/slow.example/favicon") {
            thread::sleep(Duration::from_secs(2));
            file("image/png", PNG)
        } else if path.starts_with("/svg.example/favicon") {
            file(
                "image/svg+xml",
                b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            )
        } else if path.starts_with("/bomb.example/favicon") {
            let mut bomb = PNG.to_vec();
            bomb[16..24].copy_from_slice(&[0, 0, 0x4e, 0x20, 0, 0, 0x4e, 0x20]);
            file("image/png", &bomb)
        } else {
            None
        }
    });
    let domains = [
        "huge.example",
        "slow.example",
        "svg.example",
        "bomb.example",
    ];
    let messages = (1..)
        .zip(domains)
        .map(|(n, d)| mail(n, &format!("X <a@{d}>")))
        .collect();
    let world = world(&url, messages);
    world.act("sorting_on", Value::Null);
    for n in 1..=4 {
        placed(&world, &format!("t{n}"), "reading");
    }
    until(|| {
        let asked = asked.lock().unwrap();
        domains
            .iter()
            .all(|d| {
                asked
                    .iter()
                    .any(|p| p.starts_with(&format!("/{d}/favicon")))
            })
            .then_some(())
    });
    thread::sleep(Duration::from_millis(1200));
    for domain in domains {
        assert!(icon(&world, domain).is_null(), "{domain}");
    }
    let before = asked.lock().unwrap().len();
    thread::sleep(Duration::from_millis(200));
    assert_eq!(asked.lock().unwrap().len(), before);
}

#[test]
fn an_icon_is_never_fetched_from_inside_the_local_network() {
    let (url, asked) = site(|_| file("image/png", PNG));
    let mut world = World::new(vec![mail(1, "Near <a@near.example>")]);
    let base = url.clone();
    world.site = Some(Arc::new(move |domain: &str| format!("{base}/{domain}")));
    // The real rule: this server is on this computer.
    world.start();
    world.connect();
    world.ready();
    world.act("sorting_on", Value::Null);
    placed(&world, "t1", "reading");
    thread::sleep(Duration::from_millis(400));
    assert!(asked.lock().unwrap().is_empty());
    assert!(icon(&world, "near.example").is_null());
}

#[test]
fn a_redirect_into_the_local_network_is_not_followed() {
    let (inside, reached) = site(|_| file("image/png", PNG));
    let (url, asked) = site(move |_| {
        let to = vec![("Location".into(), format!("{inside}/icon.png"))];
        Some((302, to, Vec::new()))
    });
    let world = world(&url, vec![mail(1, "Out <a@out.example>")]);
    world.act("sorting_on", Value::Null);
    placed(&world, "t1", "reading");
    nothing_for(&world, &asked, "out.example");
    assert!(reached.lock().unwrap().is_empty());
}
