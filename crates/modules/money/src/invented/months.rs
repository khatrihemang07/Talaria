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

/// Whether the line is the second card's of the bill: its tickets, books and receipts.
fn travel(line: &year::Line) -> bool {
    ["NORTHLINE", "PAPERTRAIL", "TRAVEL CARD"]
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

/// The last statements of the card no longer used: nothing on them, and a little left owing.
pub(super) fn old_card(month: u32, days: u32) -> Value {
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{days}");
    let mut section = section(Acct::Old, &from, &to, &[]);
    section["summary"] = json!({"opening_paise": 64_000, "closing_paise": 64_000});
    read_answer(vec![section])
}

/// The last statement so far of the card whose next one is still to come.
pub(super) fn late_card() -> Value {
    let bought = row(
        "2026-10-12",
        "POS 8841XXXXXX LOOMHOUSE BENGALURU IN",
        4000,
        true,
        "638800000001",
    );
    let mut section = section(Acct::Late, "2026-10-01", "2026-10-31", &[bought]);
    section["summary"] = json!({"opening_paise": 0, "closing_paise": 400_000});
    read_answer(vec![section])
}
