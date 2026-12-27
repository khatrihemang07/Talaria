//! A folder's one line: every number and amount counted from what is in it.

use super::{Shelf, Unit, WEEK, fact};

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Rupees with the commas as they are written here: `₹1,86,300`, paise only where there are any.
fn rupees(paise: u64) -> String {
    let (whole, part) = (paise / 100, paise % 100);
    let mut digits = whole.to_string();
    let mut at = digits.len().saturating_sub(3);
    while at > 0 {
        digits.insert(at, ',');
        at = at.saturating_sub(2);
    }
    if part == 0 {
        format!("₹{digits}")
    } else {
        format!("₹{digits}.{part:02}")
    }
}

/// The paise of an amount as it is shown.
fn paise(amount: &str) -> u64 {
    let plain: String = amount
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let (whole, part) = plain.split_once('.').unwrap_or((&plain, ""));
    let part: String = part.chars().chain("00".chars()).take(2).collect();
    whole.parse::<u64>().unwrap_or(0).saturating_mul(100) + part.parse::<u64>().unwrap_or(0)
}

/// `all` is every row of the folder, newest first.
pub(super) fn line(shelf: &Shelf, folder: &str, all: &[&Unit]) -> String {
    let week = shelf.run.now() - WEEK;
    let within = |section: &str| {
        let id = format!("{folder}/{section}");
        let found = all
            .iter()
            .filter(move |u| u.section.as_deref() == Some(&*id));
        found.copied().collect::<Vec<&Unit>>()
    };
    let recent = |units: Vec<&Unit>| units.iter().filter(|u| u.at > week).count();
    let asking = |units: &[&Unit]| units.iter().filter(|u| shelf.need(u).is_some()).count();
    let sum = |units: &[&Unit]| -> u64 {
        let amounts = units.iter().filter_map(|u| shelf.record(shelf.lead(u)));
        amounts.filter_map(|r| fact(r, "amount")).map(paise).sum()
    };
    let mut parts = Vec::new();
    let counted = |n: usize, one: &str, many: &str| (n > 0).then(|| plural(n, one, many));
    match folder {
        "jobs" => {
            parts.extend(counted(asking(all), "thing to do", "things to do"));
            let rejected = within("applications");
            let rejected = rejected.iter().filter(|u| {
                u.at > week
                    && shelf
                        .record(shelf.lead(u))
                        .is_some_and(|r| r.state == "rejected")
            });
            parts.extend(counted(rejected.count(), "rejection", "rejections"));
            let alerts = within("alerts");
            let new = alerts.iter().filter(|u| shelf.any(u, "UNREAD")).count();
            parts.extend(counted(new, "new alert", "new alerts"));
        }
        "banking" => {
            let mut payments = within("payments");
            payments.retain(|u| {
                u.at > week
                    && shelf
                        .record(shelf.lead(u))
                        .is_some_and(|r| fact(r, "amount").is_some())
            });
            if let Some(n) = counted(payments.len(), "payment", "payments") {
                parts.push(format!("{n}, {}", rupees(sum(&payments))));
            }
            let mut owed = within("to-pay");
            owed.retain(|u| shelf.need(u).is_some());
            if sum(&owed) > 0 {
                parts.push(format!("{} to pay", rupees(sum(&owed))));
            }
            if recent(within("statements")) > 0 {
                parts.push("Statement ready".into());
            }
        }
        "shopping" => {
            parts.extend(counted(within("arriving").len(), "arriving", "arriving"));
            parts.extend(counted(
                recent(within("delivered")),
                "delivered",
                "delivered",
            ));
            parts.extend(counted(recent(within("returns")), "return", "returns"));
        }
        "travel" => {
            parts.extend(counted(within("coming").len(), "booking", "bookings"));
        }
        "accounts" => {
            parts.extend(counted(recent(within("codes")), "code", "codes"));
            let signins = asking(&within("signins"));
            parts.extend(counted(signins, "sign-in to check", "sign-ins to check"));
            parts.extend(counted(recent(within("notices")), "notice", "notices"));
        }
        "people" => {
            let mut names: Vec<String> = Vec::new();
            for unit in all.iter().filter(|u| u.at > week) {
                let who = shelf.item(unit).who;
                let first = who
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_string();
                if !first.is_empty() && !names.contains(&first) && names.len() < 4 {
                    names.push(first);
                }
            }
            if let Some(last) = names.pop() {
                parts.push(if names.is_empty() {
                    format!("From {last}")
                } else {
                    format!("From {} and {last}", names.join(", "))
                });
            }
        }
        _ => {}
    }
    if parts.is_empty() {
        return match all.len() {
            0 => "Nothing new".into(),
            n => plural(n, "mail", "mails"),
        };
    }
    parts.join(". ")
}
