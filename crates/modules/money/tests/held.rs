//! What Transactions holds and how long it takes with a great many rows. Measurements, run by
//! hand: first `make`, then `measure` in a process of its own, with the same folder:
//!
//! `TALARIA_HELD=<folder> cargo test -p talaria-money --test held make -- --ignored`
//! `TALARIA_HELD=<folder> cargo test -p talaria-money --test held measure -- --ignored --nocapture`

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use common::{Line, World, answer, harbour, section};
use serde_json::{Value, json};

const MONTHS: u32 = 10;
const ROWS: u32 = 500;

fn folder() -> PathBuf {
    PathBuf::from(std::env::var("TALARIA_HELD").expect("TALARIA_HELD names a folder"))
}

/// Invented rows of the shapes banks print, no two alike.
fn text(month: u32, n: u32) -> String {
    let id = u64::from(month) * 1_000_000 + u64::from(n);
    let who = [
        "ZORBA TRADERS",
        "QUILL PAPER CO",
        "MARIGOLD CAFE",
        "PIP KUMAR",
    ];
    let who = who[n as usize % who.len()];
    let shop = n % 97;
    match n % 5 {
        0 => {
            format!("UPI/DR/{id:012}/{who}/HARB/shop{shop}@okharbour/note {id}//HRB{id}/03/11/2026")
        }
        1 => format!("POS 412345/{who} {shop} {id}"),
        2 => format!("NEFT*HARB0000001*N{id:012}*{who} {shop}"),
        3 => format!("ACH/{who} {shop}/{id}"),
        _ => format!("{id:012} UPI/{id:012}/lunch/pip{shop}@okharbour/Harbour"),
    }
}

fn card_text(n: u32) -> String {
    let shop = n % 89;
    match n % 3 {
        0 => format!("UPI-{n:012}-ZORBA TRADERS {shop} IN"),
        1 => format!("QUILL PAPER CO {shop} SPRINGFIELD IN"),
        _ => format!("MARIGOLD CAFE {shop} {n}"),
    }
}

#[test]
#[ignore = "makes the data for `measure`"]
fn make() {
    let w = World::new();
    for month in 1..=MONTHS {
        let from = format!("2026-{month:02}-01");
        let to = format!("2026-{month:02}-28");
        let rows: Vec<(String, String, i64, String)> = (0..ROWS)
            .map(|n| {
                (
                    format!("2026-{month:02}-{:02}", 1 + n % 28),
                    text(month, n),
                    -i64::from(1 + n % 900),
                    format!("{month:02}{n:010}"),
                )
            })
            .collect();
        let lines: Vec<Line> = rows
            .iter()
            .map(|r| (r.0.as_str(), r.1.as_str(), r.2, r.3.as_str()))
            .collect();
        let statement = harbour(&from, &to, &lines);
        w.send(&format!("{month}.pdf"), &statement).unwrap();
        if month == 1 {
            w.settle();
            w.accept();
        }
    }
    w.until("every statement", || {
        let o = w.overview();
        o["reading"]["now"].is_null() && o["reading"]["waiting"] == 0
    });
    // A card's rows are read by patterns of their own.
    let rows: Vec<(String, String)> = (0..ROWS)
        .map(|n| (format!("2026-10-{:02}", 1 + n % 28), card_text(n)))
        .collect();
    let lines: Vec<Line> = rows
        .iter()
        .map(|r| (r.0.as_str(), r.1.as_str(), -250, ""))
        .collect();
    let card = section(
        "Harbour Card",
        "card",
        "XXXXXXXXXXXX9012",
        "2026-10-01",
        "2026-10-28",
        &lines,
    );
    w.add("card.pdf", &answer(vec![card]));
    w.accept();
    w.keep(&folder());
}

fn footprint() -> String {
    let out = Command::new("footprint")
        .arg(std::process::id().to_string())
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("phys_footprint"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn timed<T>(what: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let got = what();
    (got, start.elapsed())
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort_unstable();
    times[times.len() / 2]
}

#[test]
#[ignore = "a measurement, after `make`"]
fn measure() {
    let (w, started) = timed(|| World::on(&folder()));
    println!("start: {started:?}, {}", footprint());
    let (_, first) = timed(|| w.overview());
    println!("first view: {first:?}, {}", footprint());

    println!("rows: {}", w.list(json!({}))["count"]);
    let row = w.rows()[0]["id"].clone();
    let changes = (0..11)
        .map(|n| {
            let category = if n % 2 == 0 {
                "food.groceries"
            } else {
                "shopping"
            };
            timed(|| {
                w.act(
                    "categorise",
                    json!({"ids": [row], "category": category, "payee": false}),
                );
                w.overview()
            })
            .1
        })
        .collect();
    println!("a change and its view: {:?}", median(changes));
    let views = (0..11)
        .map(|_| timed(|| w.query("holdings", Value::Null)).1)
        .collect();
    println!("holdings again: {:?}", median(views));
    println!("after: {}", footprint());
}
