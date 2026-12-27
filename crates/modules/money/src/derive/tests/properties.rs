//! What holds whatever the statements say, and how fast.

use std::time::Instant;

use super::*;

/// A spread of shapes, people and shops, by position alone.
fn many(count: i64) -> Vec<Held> {
    let first = [
        "ASHA", "TARUN", "ORLA", "QUILL", "NIMBUS", "LUMEN", "PIPPA", "ZED",
    ];
    (0..count)
        .map(|i| {
            let n = usize::try_from(i).unwrap_or(0);
            let who = format!("{} {}", first[n % 8], first[(n / 8) % 8]);
            let cut: String = who.chars().take(8).collect();
            let date = format!("2026-{:02}-{:02}", 1 + n % 12, 1 + n % 28);
            let rupees = 10 + i % 97;
            let id = i + 1;
            let mut held = match n % 9 {
                0 => paid(
                    id,
                    &date,
                    rupees,
                    &upi(&cut, &format!("u{}@okx", n % 40), "lunch"),
                ),
                1 => paid(id, &date, rupees, &format!("NEFT-HARBN00000000-{who}-x-0")),
                2 => got(
                    id,
                    &date,
                    rupees,
                    &format!(
                        "{who} UPI/{cut}/u{}@okx/UPI/Cedar/000000000000/AXL0000",
                        n % 40
                    ),
                ),
                3 => on(
                    CARD,
                    paid(id, &date, rupees, &format!("{who} STORE SPRINGFIELD IN")),
                ),
                4 => on(SECOND, got(id, &date, rupees, "NEFT UTR 00")),
                5 => paid(
                    id,
                    &date,
                    rupees,
                    "WDL TFR ATM WDL ATM CASH 0042 MARKET ROAD",
                ),
                6 => paid(id, &date, 500, &upi("CRED CLU", "cred.club@okx", "a")),
                7 => on(OTHER_CARD, got(id, &date, 250, "BBPS PAYMENT RECEIVED")),
                _ => paid(id, &date, rupees, &upi(&cut, "", &format!("note {n}"))),
            };
            if n % 27 == 0 {
                held.full_name = Some(who);
            }
            held
        })
        .collect()
}

#[test]
fn order_does_not_matter() {
    let held = many(600);
    let mut shuffled = held.clone();
    shuffled.sort_by_key(|h| (h.id * 7919) % 601);
    let (a, b) = (run(&held), run(&shuffled));
    assert_eq!(a.lines, b.lines);
    assert_eq!(a.payees, b.payees);
    assert_eq!(a.joined, b.joined);
}

#[test]
fn every_row_has_a_line_and_transfers_point_at_each_other() {
    let held = many(900);
    let derived = run(&held);
    assert_eq!(derived.lines.len(), held.len());
    for (id, line) in &derived.lines {
        match line.way {
            Way::Transfer => {
                let other = line.other.unwrap_or(0);
                let back = derived.lines[&other].other.unwrap_or(0);
                assert_eq!(derived.lines[&other].way, Way::Transfer);
                // A split bill points at its largest receipt only.
                assert!(back == *id || derived.lines[&back].other == Some(other));
            }
            Way::Out | Way::In | Way::Refund => {
                let key = line.payee.as_ref();
                assert!(key.is_some_and(|k| derived.payees.contains_key(k)));
            }
            Way::Loan | Way::Aside => assert_eq!(line.payee, None),
        }
    }
}

#[test]
fn a_key_never_goes_without_being_listed() {
    let held = many(700);
    let mut before = run(&held[..50]);
    for upto in [120, 300, 700] {
        let after = run(&held[..upto]);
        for key in before.payees.keys().chain(before.joined.keys()) {
            let kept = after.payees.contains_key(key)
                || after
                    .joined
                    .get(key)
                    .is_some_and(|to| after.payees.contains_key(to));
            // A payee whose every row turned out to be a transfer has nothing to keep.
            let used = before.lines.iter().any(|(id, line)| {
                line.payee.as_ref() == Some(key) && after.lines[id].payee.is_some()
            });
            assert!(kept || !used, "{key} at {upto}");
        }
        before = after;
    }
}

#[test]
fn five_thousand_rows_are_quick() {
    let held = many(5000);
    let started = Instant::now();
    let derived = run(&held);
    let took = started.elapsed();
    assert_eq!(derived.lines.len(), 5000);
    println!("derive of 5000 rows took {took:?}");
    // Debug is generous, so that a busy machine does not fail it.
    let limit = if cfg!(debug_assertions) { 3000 } else { 150 };
    assert!(took.as_millis() < limit, "{took:?}");
}
