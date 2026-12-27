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
        number.starts_with(|c: char| c.is_ascii_digit()).then(|| {
            (
                at,
                format!("₹{}", number.strip_suffix(".00").unwrap_or(number)),
            )
        })
    })
}

/// The amount a bill asks, among what is said of it: never one called the minimum, the one
/// called total when one is, and none when it cannot be told.
pub(crate) fn owed(said: &[String]) -> Option<String> {
    let mut found: Vec<(bool, String)> = Vec::new();
    for text in said {
        let mut from = 0;
        while let Some((at, shown)) = amount(&text[from..]) {
            let at = from + at;
            let digits = &shown['₹'.len_utf8()..];
            let end = text[at..]
                .find(digits)
                .map_or(text.len(), |n| at + n + digits.len());
            // The words beside it, up to the next amount or the end of its clause.
            let lower = text.to_lowercase();
            let clause = |c: char| ".;,".contains(c);
            let before: Vec<&str> = lower
                .get(from..at)
                .unwrap_or_default()
                .rsplit(clause)
                .next()
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            let before = before
                .iter()
                .rev()
                .take(4)
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            let after = lower.get(end..).unwrap_or_default();
            let after = after.trim_start_matches(".00");
            let after = after.split(clause).next().unwrap_or_default();
            let after = after
                .split_whitespace()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ");
            let least = |s: &str| has(s, "minimum") || has(s, "min");
            if !least(&before) && !least(&after) {
                found.push((has(&before, "total") || has(&after, "total"), shown));
            }
            from = end.max(at + 1);
        }
    }
    let called: Vec<&String> = found.iter().filter(|f| f.0).map(|f| &f.1).collect();
    let any: Vec<&String> = found.iter().map(|f| &f.1).collect();
    let among = if called.is_empty() { any } else { called };
    let first = among.first()?;
    among.iter().all(|a| a == first).then(|| (*first).clone())
}

/// A text with its amounts in rupees as they are shown: `₹2,480`, paise only where there are any.
pub(crate) fn rupees(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((at, shown)) = amount(rest) {
        // Where the number that was read ends.
        let digits = &shown['₹'.len_utf8()..];
        let Some(found) = rest[at..].find(digits) else {
            break;
        };
        let mut end = at + found + digits.len();
        if rest[end..].starts_with(".00") {
            end += 3;
        }
        out.push_str(&rest[..at]);
        out.push_str(&shown);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// A name written all in capitals, as a name is.
fn titled(name: &str) -> String {
    if name.chars().any(char::is_lowercase) {
        return name.into();
    }
    name.split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            let first: String = chars.next().into_iter().collect();
            format!("{first}{}", chars.as_str().to_lowercase())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Who was paid, or who paid: after `Info:`, or after `at`, `to` or `from` in the sentence.
fn merchant(text: &str, sentence: &str, went: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let info = lower.find("info:").and_then(|at| {
        let line = text[at + 5..].lines().next()?;
        let line = line.split(". ").next()?.trim_end_matches('.');
        line.split(['-', '/', '*'])
            .map(str::trim)
            .rfind(|p| {
                p.chars().filter(|c| c.is_alphabetic()).count() >= 3
                    && !["UPI", "IMPS", "NEFT", "POS"].contains(p)
            })
            .map(String::from)
    });
    let marks: &[&str] = match went {
        "credited" => &[" from "],
        _ => &[" at ", " to ", " towards "],
    };
    let after = || {
        let lower = sentence.to_ascii_lowercase();
        marks.iter().find_map(|mark| {
            lower.match_indices(mark).find_map(|(at, _)| {
                let rest = &sentence[at + mark.len()..];
                let words: Vec<&str> = rest
                    .split_whitespace()
                    .take_while(|w| {
                        !["on", "via", "using", "by", "is", "was", "from", "at"]
                            .contains(&w.to_ascii_lowercase().as_str())
                    })
                    .take(5)
                    .collect();
                let name = words.join(" ");
                let name = name.split([',', '.', ';', '(']).next()?.trim();
                let first = name.split_whitespace().next()?.to_ascii_lowercase();
                let other = [
                    "your", "a", "an", "the", "account", "card", "a/c", "you", "our",
                ];
                (name.starts_with(char::is_uppercase) && !other.contains(&first.as_str()))
                    .then(|| name.to_string())
            })
        })
    };
    info.or_else(after)
        .map(|name| titled(&name).chars().take(60).collect())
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

/// The four digits a `Card` fact names.
pub(crate) fn last_four_of(value: &str) -> Option<String> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    (digits.len() == 4).then_some(digits)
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

fn bill_thing(
    mail: &Mail,
    four: Option<&str>,
    amount: &str,
    due: Option<Date>,
    state: &str,
) -> ThingKey {
    let month = due.map_or_else(String::new, |d| format!(":{}", &d.iso()[..7]));
    let by = four.map_or_else(|| amount.replace(',', ""), String::from);
    ThingKey {
        kind: "bill".into(),
        key: format!("{}:{by}{month}", mail.domain),
        title: four.map_or_else(
            || format!("Bill of {amount}"),
            |f| format!("Bill ending {f}"),
        ),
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
        reading.thing = Some(bill_thing(mail, four.as_deref(), &amount, None, "paid"));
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
        reading.thing = Some(bill_thing(mail, four.as_deref(), &total, Some(day), "due"));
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
        let mut reading = rule("banking/payments", headline, facts);
        reading.partial = true;
        return Some(reading);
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
        // Who was paid makes the line whole.
        let who = merchant(text, s, went);
        let partial = who.is_none();
        let headline = who.unwrap_or_else(|| format!("{amount} {went}"));
        let mut reading = rule("banking/payments", headline, facts);
        reading.partial = partial;
        reading.direction = if went == "credited" { "in" } else { "out" }.into();
        Some(reading)
    })
}

/// A number without the words a layout ran into it: `…-1237141Track`.
fn whole_number(number: &str) -> &str {
    let joined = number.rsplit_once('-').and_then(|(before, last)| {
        let digits = last.chars().take_while(char::is_ascii_digit).count();
        (digits > 0 && digits < last.len()).then(|| &number[..before.len() + 1 + digits])
    });
    let number = joined.unwrap_or(number);
    let tracked = number.len() > 5 && number.to_ascii_lowercase().ends_with("track");
    if tracked {
        &number[..number.len() - 5]
    } else {
        number
    }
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
        let number = whole_number(number.trim_end_matches('-'));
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

/// What a shop's subject says happened, and to what: `Delivered: "Glass Jars..."`.
fn product(subject: &str) -> Option<(Event, String)> {
    let (first, rest) = subject.split_once(':')?;
    let what = match first.trim().to_lowercase().as_str() {
        "ordered" => Event::Placed,
        "shipped" | "dispatched" => Event::Shipped,
        "out for delivery" => Event::Out,
        "delivered" => Event::Delivered,
        _ => return None,
    };
    let rest = rest.trim().strip_prefix(['"', '“', '‘', '\''])?;
    let name = rest.split(['"', '”']).next()?;
    let name = name
        .trim_end_matches(['\'', '’'])
        .trim_end_matches("...")
        .trim_end_matches('…')
        .trim();
    (!name.is_empty()).then(|| (what, name.chars().take(60).collect()))
}

fn order(mail: &Mail, text: &str) -> Option<Reading> {
    let number = order_number(text)?;
    let named = product(mail.subject);
    let what = named
        .as_ref()
        .map(|n| n.0)
        .or_else(|| event(mail.subject))
        .or_else(|| {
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
    let line = named.as_ref().map(|(_, product)| {
        let happened = match what {
            Event::Placed => "ordered",
            Event::Shipped => "shipped",
            Event::Out => "arrives today",
            Event::Delivered => "delivered",
            Event::Refunded => "refunded",
        };
        format!("{product} {happened}")
    });
    let partial = line.is_none();
    let mut reading = rule(section, line.unwrap_or_else(|| headline.into()), facts);
    reading.partial = partial;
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
    reading.partial = true;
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
