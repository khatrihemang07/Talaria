//! The year's statements as the banks and cards print them: one account and month each, with
//! their balances.

use serde_json::{Value, json};

use super::year::{self, Acct};
use super::{read_answer, row, section};

/// What a savings account held, and what the loan owed, before January. Rupees.
fn opened(account: Acct) -> i64 {
    match account {
        Acct::Northway => 240_000,
        Acct::Harbour => 60_000,
        Acct::Loan => 1_800_000,
        // What the card's bill of the December before came to.
        _ => 41_200,
    }
}

/// What a line adds to what its account holds, or on a card or loan to what is owed.
fn moved(line: &year::Line) -> i64 {
    let owed = matches!(line.account, Acct::Card | Acct::Loan);
    if line.out == owed {
        line.amount
    } else {
        -line.amount
    }
}

/// Whether the second card of the bill paid it: its tickets and its books.
fn travel(line: &year::Line) -> bool {
    ["NORTHLINE", "PAPERTRAIL"]
        .iter()
        .any(|shop| line.text.contains(shop))
}

/// One account's statement of one month, where it has anything in it, with the balances it
/// prints. The Harbour Card's is one bill of two cards.
pub(super) fn month_of(
    account: Acct,
    month: u32,
    year: &[(u32, i64, Vec<year::Line>)],
) -> Vec<Value> {
    let Some((_, days, lines)) = year.iter().find(|m| m.0 == month) else {
        return Vec::new();
    };
    let mut lines: Vec<&year::Line> = lines.iter().filter(|l| l.account == account).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let before = year
        .iter()
        .filter(|m| m.0 < month)
        .flat_map(|m| &m.2)
        .filter(|l| l.account == account);
    let opening = opened(account) + before.map(moved).sum::<i64>();
    let closing = opening + lines.iter().map(|l| moved(l)).sum::<i64>();
    // December is in only up to the 18th.
    let to = if month == 12 { 18 } else { *days };
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{to:02}");
    let summary = json!({"opening_paise": opening * 100, "closing_paise": closing * 100});
    let printed = |account: Acct, lines: &[&year::Line]| {
        let rows: Vec<Value> = lines
            .iter()
            .map(|l| {
                let text = l
                    .text
                    .replace("POS 5310", &format!("POS {}", account.last()));
                row(&l.date, &text, l.amount, l.out, &l.reference)
            })
            .collect();
        let mut section = section(account, &from, &to, &rows);
        section["summary"] = summary.clone();
        section
    };
    if account == Acct::Card {
        let (second, first): (Vec<&year::Line>, Vec<_>) = lines.iter().partition(|l| travel(l));
        return vec![printed(Acct::Card, &first), printed(Acct::Travel, &second)];
    }
    // A savings or loan statement prints the balance after each row, day by day.
    lines.sort_by(|a, b| a.date.cmp(&b.date));
    let mut section = printed(account, &lines);
    let mut balance = opening;
    for (n, line) in lines.iter().enumerate() {
        balance += moved(line);
        section["transactions"][n]["balance_paise"] = json!(balance * 100);
    }
    vec![section]
}

/// The last statements of a card no longer used: nothing on them, and what is left owing.
pub(super) fn quiet_card(card: Acct, owing: i64, month: u32, days: u32) -> Value {
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{days}");
    let mut section = section(card, &from, &to, &[]);
    section["summary"] = json!({"opening_paise": owing * 100, "closing_paise": owing * 100});
    read_answer(vec![section])
}

/// One month of the third Harbour card, from October: a bill of its own, and the one before it
/// paid on the 12th. Rupees.
pub(super) fn rewards(month: u32) -> Value {
    let (opening, lines): (i64, &[(u32, &str, i64)]) = match month {
        10 => (
            0,
            &[(3, "EMBER AND OAT CAFE", 1200), (21, "LOOMHOUSE", 2400)],
        ),
        11 => (
            3600,
            &[(5, "CARTWHEEL ONLINE", 1800), (20, "DOSA POINT", 450)],
        ),
        _ => (2250, &[(6, "WELLSPRING PHARMACY", 900)]),
    };
    let to = match month {
        10 => 31,
        11 => 30,
        _ => 18,
    };
    let reference = |day: u32| format!("62{month:02}{day:02}001177");
    let mut rows: Vec<Value> = lines
        .iter()
        .map(|&(day, shop, rupees)| {
            let text = format!("POS 1177XXXXXX {shop} BENGALURU IN");
            let date = format!("2026-{month:02}-{day:02}");
            row(&date, &text, rupees, true, &reference(day))
        })
        .collect();
    if opening > 0 {
        let date = format!("2026-{month:02}-12");
        let text = "PAYMENT RECEIVED - THANK YOU";
        rows.push(row(&date, text, opening, false, &reference(12)));
    }
    let closing: i64 = lines.iter().map(|l| l.2).sum();
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{to:02}");
    let mut section = section(Acct::Rewards, &from, &to, &rows);
    section["summary"] = json!({"opening_paise": opening * 100, "closing_paise": closing * 100});
    read_answer(vec![section])
}

/// A payment on 19 December over the two Harbour cards, of which each shows its part on the
/// 18th, the last day their statements cover: the rest waits. The sections print what the
/// balances come to with them.
pub(super) fn card_bills(year: &[(u32, i64, Vec<year::Line>)]) -> Vec<Value> {
    const PAID: i64 = 900_000;
    /// What the statement behind the password takes from the bank account before this one.
    const LOCKED: i64 = 716_400;
    let figure = |account, month, of: &str| {
        let sections = month_of(account, month, year);
        let summary = sections.first().map(|s| &s["summary"][of]);
        summary.and_then(Value::as_i64).unwrap_or_default()
    };
    let owed = figure(Acct::Card, 12, "closing_paise");
    let cards = [(Acct::Card, 3000), (Acct::Travel, 2000)];
    let received: i64 = cards.iter().map(|c| c.1 * 100).sum();
    let mut sections: Vec<Value> = cards
        .into_iter()
        .map(|(card, rupees)| {
            let reference = format!("63970000{}", card.last());
            let receipt = row(
                "2026-12-18",
                "BBPS PAYMENT RECEIVED",
                rupees,
                false,
                &reference,
            );
            let mut section = section(card, "2026-12-18", "2026-12-18", &[receipt]);
            section["summary"] = json!({"opening_paise": owed, "closing_paise": owed - received});
            section
        })
        .collect();
    let held = figure(Acct::Harbour, 11, "closing_paise") - LOCKED;
    let payment = row(
        "2026-12-19",
        "UPI/DR/639700001219/CRED CLU/NWBK/cred.club@nw/upi",
        PAID / 100,
        true,
        "639700001219",
    );
    let mut bank = section(Acct::Harbour, "2026-12-16", "2026-12-19", &[payment]);
    bank["summary"] = json!({"opening_paise": held, "closing_paise": held - PAID});
    bank["transactions"][0]["balance_paise"] = json!(held - PAID);
    sections.push(bank);
    sections
}
