//! Fixed formats, read on the Mac: charges and credits, bills due and paid, standing
//! instructions, orders and refunds. A rule speaks only where every mail that says this means the
//! same; anything it is not sure of goes to AI.

use crate::codes::{has, plain, sentences};
use crate::dates::{self, Date};
use crate::place::{Reading, Source, Step, ThingKey};
use crate::record::Need;

/// What the rules are given of a mail.
pub(crate) struct Mail<'a> {
    pub subject: &'a str,
    /// Those its reader sees, without what it quotes.
    pub words: &'a str,
    /// The sender's domain.
    pub domain: &'a str,
    /// The day it came.
    pub day: Date,
}

/// An amount in rupees as written, after `₹`, `Rs` or `INR`: where it starts and how it is shown.
pub(crate) fn amount(text: &str) -> Option<(usize, String)> {
    let lower = text.to_ascii_lowercase();
    let mut marks: Vec<(usize, usize)> = ["₹", "rs", "inr"]
        .iter()
        .flat_map(|mark| {
            lower
                .match_indices(mark)
                .map(move |(at, _)| (at, at + mark.len()))
        })
        .collect();
    marks.sort_unstable();
    marks.into_iter().find_map(|(at, after)| {
        if text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic)
        {
            return None;
        }
        let rest = text[after..].trim_start_matches(['.', ' ']);
        let number: String = rest
            .chars()
            .take_while(|&c| c.is_ascii_digit() || c == ',' || c == '.')
            .collect();
        let number = number.trim_end_matches(['.', ',']);
        number
            .starts_with(|c: char| c.is_ascii_digit())
            .then(|| (at, format!("₹{number}")))
    })
}

/// The last four digits of a masked account or card: `XX1234`, `**** 1234`, `ending 1234`.
pub(crate) fn last_four(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let after = ["ending in ", "ending with ", "ending ", "xx", "**", "••"];
    after.iter().find_map(|mark| {
        lower.match_indices(mark).find_map(|(at, _)| {
            let rest = lower[at + mark.len()..].trim_start_matches(|c: char| "x*•- ".contains(c));
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            (digits.len() >= 4).then(|| digits[digits.len() - 4..].to_string())
        })
    })
}

fn part(text: &str, pieces: &[&str]) -> bool {
    pieces.iter().any(|p| text.contains(p))
}

/// Words that make a sentence about money something that has not happened.
const NOT_YET: [&str; 20] = [
    "will ",
    "would ",
    "can ",
    "up to",
    "upto",
    "when you",
    "if you",
    "to be ",
    "avail",
    "win ",
    "get ",
    "may ",
    "offer",
    "not ",
    "n't ",
    "yet to",
    "pre-approved",
    "preapproved",
    "eligible",
    "apply now",
];

/// The amount that moved in a sentence: not a limit, a balance or a least sum beside it.
fn moved(sentence: &str) -> Option<String> {
    let mut from = 0;
    loop {
        let (at, shown) = amount(&sentence[from..])?;
        let before = sentence[..from + at].to_lowercase();
        let beside = before.split_whitespace().rev().take(3).any(|w| {
            ["limit", "balance", "bal", "avl", "available", "minimum"]
                .contains(&w.trim_matches(|c: char| !c.is_alphanumeric()))
        });
        if !beside {
            return Some(shown);
        }
        from += at
            + sentence[from + at..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
    }
}

fn rule(section: &str, headline: String, facts: Vec<(&str, String)>) -> Reading {
    Reading {
        section: Some(section.into()),
        headline,
        facts: facts.into_iter().map(|(l, v)| (l.into(), v)).collect(),
        source: Source::Rule,
        ..Reading::default()
    }
}

fn account(line: &str, mail: &Mail) -> Option<(&'static str, String)> {
    let four = last_four(line)?;
    let card = part(&mail.words.to_lowercase(), &["card"]);
    Some((
        if card { "Card" } else { "Account" },
        format!("ending {four}"),
    ))
}

/// The first date after any of these words.
fn date_after(text: &str, labels: &[&str], day: Date) -> Option<(Date, String)> {
    let lower = text.to_ascii_lowercase();
    labels.iter().find_map(|label| {
        lower.match_indices(label).find_map(|(at, _)| {
            let rest = &text[at + label.len()..];
            let found = dates::found(rest, day).into_iter().next()?;
            (found.at.start <= 16).then(|| (found.date, rest[found.at].to_string()))
        })
    })
}

fn bill_thing(mail: &Mail, four: &str, due: Option<Date>, state: &str) -> ThingKey {
    let month = due.map_or_else(String::new, |d| format!(":{}", &d.iso()[..7]));
    ThingKey {
        kind: "bill".into(),
        key: format!("{}:{four}{month}", mail.domain),
        title: format!("Bill ending {four}"),
        steps: ["Due", "Paid"]
            .iter()
            .map(|name| Step {
                name: (*name).into(),
                at: String::new(),
                done: *name == "Due" || state == "paid",
            })
            .collect(),
    }
}

/// Money, `text` being subject and words with `Rs.` written as `Rs`.
#[allow(clippy::too_many_lines)] // One format after another.
fn money(mail: &Mail, text: &str) -> Option<Reading> {
    let lower = text.to_lowercase();
    if part(
        &lower,
        &[
            "declined",
            "failed",
            "unsuccessful",
            "could not",
            "bounced",
            "overdue",
        ],
    ) {
        return None;
    }
    let lines = || text.lines().flat_map(sentences).filter(|s| !s.is_empty());
    let happened = |s: &str| !part(&s.to_ascii_lowercase(), &NOT_YET);
    // A bill that was paid.
    let paid = lines().find_map(|s| {
        let l = s.to_lowercase();
        let paid = (l.contains("received") && l.contains("payment"))
            || (l.contains("bill payment") && l.contains("successful"));
        let bill = part(&l, &["credit card", "card ending", "bill"]);
        (paid && bill && happened(s)).then(|| moved(s).map(|a| (a, last_four(s))))?
    });
    if let Some((amount, four)) = paid {
        let mut facts = vec![("Amount", amount.clone())];
        if let Some(four) = &four {
            facts.push(("Card", format!("ending {four}")));
        }
        let mut reading = rule("banking/statements", format!("{amount} bill paid"), facts);
        reading.state = "paid".into();
        reading.direction = "out".into();
        reading.thing = four.map(|four| bill_thing(mail, &four, None, "paid"));
        return Some(reading);
    }
    // A bill that is due: the whole of it, and its day.
    let total = [
        "total amount due",
        "total due",
        "amount payable",
        "amount due",
    ]
    .iter()
    .find_map(|label| {
        lower.match_indices(label).find_map(|(at, _)| {
            let before = lower[..at].trim_end();
            if before.ends_with("minimum") || before.ends_with("min") || before.ends_with("min.") {
                return None;
            }
            let rest = text.get(at + label.len()..)?;
            let (from, amount) = amount(rest)?;
            (from <= 24).then_some(amount)
        })
    });
    let due = date_after(
        text,
        &[
            "payment due date",
            "due date",
            "pay by",
            "due by",
            "due on",
            "payment due",
        ],
        mail.day,
    );
    if let (Some(total), Some((day, written))) = (total, due)
        && part(&lower, &["card", "bill", "statement", "emi", "loan"])
        && total.chars().any(|c| ('1'..='9').contains(&c))
    {
        let four = last_four(text);
        let mut facts = vec![("Amount", total.clone()), ("Due date", written)];
        if let Some(four) = &four {
            facts.push(("Card", format!("ending {four}")));
        }
        let headline = format!("Pay {total} by {}", day.short());
        let mut reading = rule("banking/to-pay", headline, facts);
        reading.state = "due".into();
        reading.need = Some(Need {
            why: "money".into(),
            say: format!("Due {}", day.short()),
            by: Some(day.iso()),
        });
        reading.thing = four.map(|four| bill_thing(mail, &four, Some(day), "due"));
        return Some(reading);
    }
    // A standing instruction that is to run.
    let standing = [
        "standing instruction",
        "e-mandate",
        "emandate",
        "autopay",
        "auto pay",
        "auto-debit",
        "auto debit",
    ];
    if part(&lower, &standing)
        && part(
            &lower,
            &[
                "will be debited",
                "will be charged",
                "is scheduled",
                "will be processed",
            ],
        )
    {
        let (_, amount) = amount(text)?;
        let labels = [
            "debited on",
            "charged on",
            "scheduled for",
            "scheduled on",
            "due date",
            "on ",
        ];
        let (day, written) = date_after(text, &labels, mail.day)?;
        let headline = format!("Auto pay {amount} on {}", day.short());
        let facts = vec![("Amount", amount), ("Date", written)];
        return Some(rule("banking/payments", headline, facts));
    }
    // A charge or a credit of an account or card that is named.
    lines().find_map(|s| {
        let l = s.to_lowercase();
        if !happened(s) {
            return None;
        }
        let debit = [
            "debited",
            "spent",
            "withdrawn",
            "charged",
            "was used",
            "has been used",
        ];
        let went = if part(&l, &debit) {
            "debited"
        } else if has(&l, "credited") {
            "credited"
        } else {
            return None;
        };
        let amount = moved(s)?;
        let account = account(s, mail)?;
        let mut facts = vec![("Amount", amount.clone()), account];
        if let Some(found) = dates::found(s, mail.day).into_iter().next() {
            facts.push(("Date", s[found.at].to_string()));
        }
        let mut reading = rule("banking/payments", format!("{amount} {went}"), facts);
        reading.direction = if went == "credited" { "in" } else { "out" }.into();
        Some(reading)
    })
}

/// The one order a mail is about: a number after `order`.
fn order_number(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<String> = Vec::new();
    for (at, _) in lower.match_indices("order") {
        let after = &text[at + 5..];
        let mut rest = after.strip_prefix('s').unwrap_or(after).trim_start();
        for word in ["id", "number", "no.", "no", "#", ":"] {
            let starts = rest
                .get(..word.len())
                .is_some_and(|r| r.eq_ignore_ascii_case(word));
            if starts {
                rest = rest[word.len()..].trim_start_matches([' ', ':', '#', '.']);
            }
        }
        let number: String = rest
            .chars()
            .take_while(|&c| c.is_ascii_alphanumeric() || c == '-')
            .collect();
        let number = number.trim_end_matches('-');
        let digits = number.chars().filter(char::is_ascii_digit).count();
        if number.len() >= 5 && digits >= 4 && !found.iter().any(|f| f == number) {
            found.push(number.into());
        }
    }
    match found.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Event {
    Refunded,
    Delivered,
    Out,
    Shipped,
    Placed,
}

/// What a sentence or subject says happened to an order; None where it says it did not.
fn event(text: &str) -> Option<Event> {
    let l = text.to_lowercase();
    let not = [
        "not ",
        "n't ",
        "unable",
        "failed",
        "delay",
        "cancel",
        "will be",
        "yet to",
        "once ",
        "when ",
        "attempt",
        "to be ",
        "expected",
        "estimated",
        "soon",
    ];
    if part(&l, &not) {
        return None;
    }
    if l.contains("refund") && part(&l, &["processed", "initiated", "issued", "credited"]) {
        Some(Event::Refunded)
    } else if part(&l, &["out for delivery", "arriving today"]) {
        Some(Event::Out)
    } else if has(&l, "delivered") {
        Some(Event::Delivered)
    } else if has(&l, "shipped") || has(&l, "dispatched") {
        Some(Event::Shipped)
    } else if part(
        &l,
        &[
            "has been placed",
            "order placed",
            "order confirmed",
            "order is confirmed",
            "has been confirmed",
            "thank you for your order",
        ],
    ) {
        Some(Event::Placed)
    } else {
        None
    }
}

fn order(mail: &Mail, text: &str) -> Option<Reading> {
    let number = order_number(text)?;
    let what = event(mail.subject).or_else(|| {
        text.lines()
            .skip(1)
            .flat_map(sentences)
            .filter(|s| s.to_lowercase().contains("order"))
            .find_map(event)
    })?;
    let (section, state, headline, reached) = match what {
        Event::Placed => ("shopping/arriving", "ordered", "Order placed", 1),
        Event::Shipped => ("shopping/arriving", "shipped", "Order shipped", 2),
        Event::Out => ("shopping/arriving", "out for delivery", "Arrives today", 2),
        Event::Delivered => ("shopping/delivered", "delivered", "Order delivered", 3),
        Event::Refunded => ("shopping/returns", "refunded", "Refund on its way", 3),
    };
    let mut facts = vec![("Order", number.clone())];
    if let Some((_, amount)) = amount(text) {
        facts.push(("Amount", amount));
    }
    let mut reading = rule(section, headline.into(), facts);
    reading.state = state.into();
    reading.thing = Some(ThingKey {
        kind: "order".into(),
        key: format!("{}:{}", mail.domain, number.to_lowercase()),
        title: format!("Order {number}"),
        steps: ["Ordered", "Shipped", "Delivered"]
            .iter()
            .enumerate()
            .map(|(n, name)| Step {
                name: (*name).into(),
                at: String::new(),
                done: n < reached,
            })
            .collect(),
    });
    if what == Event::Out {
        reading.need = Some(Need {
            why: "news".into(),
            say: "Arrives today".into(),
            by: Some(mail.day.iso()),
        });
    }
    Some(reading)
}

/// What a fixed format says of a mail, if it is one.
pub(crate) fn read(mail: &Mail) -> Option<Reading> {
    let mut text = plain(&format!("{}\n{}", mail.subject, mail.words));
    for (short, long) in [
        ("Rs.", "Rs "),
        ("rs.", "rs "),
        ("RS.", "RS "),
        ("No.", "No "),
        ("no.", "no "),
        ("a/c.", "a/c "),
    ] {
        text = text.replace(short, long);
    }
    if let Some(reading) = order(mail, &text) {
        return Some(reading);
    }
    if let Some(reading) = money(mail, &text) {
        return Some(reading);
    }
    // A refund with no order.
    let refund = text.lines().flat_map(sentences).find(|s| {
        let l = s.to_lowercase();
        l.contains("refund of") && !l.contains("tax") && event(s) == Some(Event::Refunded)
    })?;
    let (_, amount) = amount(refund)?;
    let mut reading = rule(
        "shopping/returns",
        format!("{amount} refund on its way"),
        vec![("Amount", amount)],
    );
    reading.state = "refunded".into();
    Some(reading)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(subject: &str, words: &str) -> Option<String> {
        let day = Date::parse("2026-12-26")?;
        read(&Mail {
            subject,
            words,
            domain: "bank.example",
            day,
        })?
        .section
    }

    #[test]
    fn only_what_is_certain_is_a_rule() {
        let is = |words: &str| section("Alert", words);
        assert_eq!(
            is("INR 2,340 spent on your card XX9012 at Riverside.").as_deref(),
            Some("banking/payments")
        );
        assert_eq!(
            is("A standing instruction: ₹499 will be debited on 05-01-2027.").as_deref(),
            Some("banking/payments")
        );
        assert_eq!(
            is("A refund of Rs 320 has been initiated.").as_deref(),
            Some("shopping/returns")
        );
        for unsure in [
            "Your payment of Rs 500 on card XX9012 was declined.",
            "Get Rs 500 credited to your account XX9012 when you spend.",
            "Rs 500 was spent.",
            "Your order 884213 could not be delivered.",
            "Orders 884213 and order 884999 were delivered.",
            "Your order 884213 is to be delivered by Monday.",
            "Your order 884213: estimated, delivered soon.",
            "Card statement. Total amount due: Rs 0.00. Due date: 05/01/2027.",
        ] {
            assert_eq!(is(unsure), None, "{unsure}");
        }
    }
}
