//! Making printed text fit to show and to compare: numbers masked, names cleaned.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::{Regex, RegexSet};
use serde::Deserialize;

use crate::mask::{Rule, numbers, pans};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    honorifics: Vec<String>,
    legal_suffixes: Vec<String>,
    aggregators: Vec<String>,
    noise_notes: Vec<String>,
    noise_names: Vec<String>,
    qr_ids: Vec<String>,
    qr_names: Vec<String>,
    gateways: Vec<String>,
    handles: Vec<String>,
    shared_ids: Vec<String>,
    business_ids: Vec<String>,
    business_words: Vec<String>,
    bill_payee: Vec<String>,
    category_words: BTreeMap<String, Vec<String>>,
    note_words: BTreeMap<String, Vec<String>>,
    tax_marks: Vec<String>,
}

struct Words {
    raw: Raw,
    noise_notes: RegexSet,
    /// Each card bill marker as whole words.
    bills: RegexSet,
    noise_names: RegexSet,
    qr_ids: RegexSet,
    qr_names: RegexSet,
    gateways: RegexSet,
    handles: RegexSet,
    shared_ids: RegexSet,
    business_ids: RegexSet,
    taxes: RegexSet,
    id: Option<Regex>,
}

fn words() -> &'static Words {
    static WORDS: OnceLock<Words> = OnceLock::new();
    WORDS.get_or_init(|| {
        let raw: Raw = toml::from_str(include_str!("words.toml")).unwrap_or_default();
        let set = |patterns: &[String]| {
            RegexSet::new(patterns.iter().map(|p| format!("(?i){p}")))
                .unwrap_or_else(|_| RegexSet::empty())
        };
        Words {
            noise_notes: set(&raw.noise_notes),
            noise_names: set(&raw.noise_names),
            qr_ids: set(&raw.qr_ids),
            qr_names: set(&raw.qr_names),
            gateways: set(&raw.gateways),
            handles: set(&raw.handles),
            bills: set(&raw
                .bill_payee
                .iter()
                .map(|m| format!(" {m}"))
                .collect::<Vec<_>>()),
            shared_ids: set(&raw.shared_ids),
            business_ids: set(&raw.business_ids),
            taxes: set(&raw.tax_marks),
            id: Regex::new(r"\S*@\S*").ok(),
            raw,
        }
    })
}

/// Longer names and notes than this are cut: nothing real is.
const LONGEST: usize = 80;

/// A name holds no long number: banks print their own among them.
const IN_NAMES: Rule = Rule {
    alone: 6,
    split: 8,
    stub: "XX",
};

/// `text` with no PAN, no UPI ID and no long number, of which the last four digits stay.
pub(super) fn mask(text: &str) -> String {
    let mut text = pans(&text.replace('\u{fffd}', ""), "");
    if let Some(id) = &words().id {
        text = id.replace_all(&text, "").into_owned();
    }
    numbers(&text, None, &IN_NAMES)
}

/// What two spellings of one name share: no spaces, case or punctuation.
pub(super) fn norm(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && !c.is_ascii_punctuation())
        .flat_map(char::to_lowercase)
        .collect()
}

/// What a name that is really a UPI ID, or its parts, turns out to be.
pub(super) enum Id<'a> {
    /// A QR code's: a shop, unnamed.
    Qr(&'a str),
    /// Someone's own: the part before the "@" may spell their name.
    Own(&'a str),
}

/// A QR company's name, which is not the shop's.
pub(super) fn is_qr_name(name: &str) -> bool {
    words().qr_names.is_match(name)
}

/// The parts of a UPI handle, when a gateway leads it: the others may say who was paid.
pub(super) fn behind_gateway(id: &str) -> Option<impl Iterator<Item = &str>> {
    let handle = id.split('@').next().unwrap_or_default();
    let mut parts = handle.split(['.', '-', '_']);
    words().gateways.is_match(parts.next()?).then_some(parts)
}

pub(super) fn is_qr(id: &str) -> bool {
    words().qr_ids.is_match(id)
}

/// Whether a printed name is a UPI ID: with its "@", with a space in its place, or the part
/// before it alone, which has digits and no capitals.
pub(super) fn as_id(name: &str) -> Option<Id<'_>> {
    let mut parts = name.split_whitespace();
    let (first, second, more) = (parts.next()?, parts.next(), parts.next());
    let at = first.split_once('@');
    let local = at.map_or(first, |(local, _)| local);
    if second.is_none() && is_qr(local) {
        return Some(Id::Qr(local));
    }
    let small = !name.chars().any(char::is_uppercase);
    let digits = local.chars().filter(char::is_ascii_digit).count();
    let is = match (second, more) {
        (None, _) => at.is_some() || (small && digits >= 3),
        (Some(handle), None) => {
            let marked = local.contains(['.', '_']) || digits > 0;
            small && marked && words().handles.is_match(handle)
        }
        _ => false,
    };
    is.then_some(Id::Own(local))
}

/// Words run together, as in `AsmitaRaoKulkarni`, taken apart. One capital inside a word is
/// a way of writing, as in `PhonePe`; two or more are joins.
fn split_words(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let joins = |i: usize| i > 0 && chars[i].is_uppercase() && chars[i - 1].is_lowercase();
    if (0..chars.len()).filter(|&i| joins(i)).count() < 2 {
        return word.to_owned();
    }
    let mut split = String::new();
    for (i, c) in chars.iter().enumerate() {
        if joins(i) {
            split.push(' ');
        }
        split.push(*c);
    }
    split
}

/// A printed name as it should be read, or nothing when it is no name. `stray` marks the card
/// rows that carry a needless space after the eighth character.
pub(super) fn clean_name(raw: &str, stray: bool) -> Option<String> {
    let words = words();
    let mut text: String = mask(raw.trim()).chars().take(LONGEST).collect();
    let chars: Vec<char> = text.chars().collect();
    if stray && chars.get(8) == Some(&' ') && chars.get(7) != Some(&' ') {
        text = chars[..8].iter().chain(&chars[9..]).collect();
    }
    if let Some((prefix, rest)) = text.split_once('*')
        && words
            .raw
            .aggregators
            .contains(&prefix.trim().to_lowercase())
    {
        text = rest.to_owned();
    }
    let listed =
        |list: &[String], word: &str| list.contains(&word.trim_end_matches('.').to_lowercase());
    let mut parts: Vec<&str> = text
        .split_whitespace()
        .filter(|part| !part.starts_with("XX") || !part.ends_with(|c: char| c.is_numeric()))
        .collect();
    while parts.len() > 1 && listed(&words.raw.honorifics, parts[0]) {
        parts.remove(0);
    }
    while parts.len() > 1 && listed(&words.raw.legal_suffixes, parts[parts.len() - 1]) {
        parts.pop();
    }
    let name = parts.join(" ");
    let name = name.trim_matches(|c: char| c.is_ascii_punctuation() || c == ' ');
    let real = name.chars().any(char::is_alphabetic) && !words.noise_names.is_match(name);
    real.then(|| {
        if name.chars().any(char::is_lowercase) {
            name.split(' ')
                .map(split_words)
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            title_case(name)
        }
    })
}

fn title_case(name: &str) -> String {
    let word = |word: &str| {
        if ["ICICI", "HDFC", "SBI", "UPI", "ATM", "LLP"].contains(&word) {
            return word.to_owned();
        }
        let mut chars = word.chars();
        let first = chars.next().map(|c| c.to_uppercase().to_string());
        first.unwrap_or_default() + &chars.as_str().to_lowercase()
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// The words sent with a payment, when they say something.
pub(super) fn message(note: &str) -> Option<String> {
    let note: String = mask(note.trim()).chars().take(LONGEST).collect();
    let note = note.trim();
    let says = note
        .chars()
        .filter(|c| c.is_alphabetic() && *c != 'X')
        .count()
        >= 2;
    (says && !words().noise_notes.is_match(note)).then(|| note.to_owned())
}

/// A handle many unrelated parties share.
pub(super) fn shared_id(upi: &str) -> bool {
    words().shared_ids.is_match(upi)
}

/// Whether a name, as printed, or a UPI ID is one only a business has.
pub(super) fn is_business(names: &[&str], ids: &[&str]) -> bool {
    let words = words();
    let business = |name: &&str| {
        name.split(|c: char| !c.is_alphanumeric()).any(|word| {
            words
                .raw
                .business_words
                .iter()
                .any(|w| word.eq_ignore_ascii_case(w))
        })
    };
    let company = |name: &&str| (spaced(&name.replace('&', " and ")) + " ").contains(" and co ");
    ids.iter().any(|id| words.business_ids.is_match(id))
        || names.iter().any(|name| business(name) || company(name))
}

/// Whether a word is one a business has in its name, whoever else may have it.
pub(crate) fn is_business_word(word: &str) -> bool {
    let listed = &words().raw.business_words;
    listed.iter().any(|w| word.eq_ignore_ascii_case(w))
}

/// Words of a row that is no purchase: a charge, fee, interest, markup, instalment, points,
/// receipt or transfer.
const NO_PURCHASE: [&str; 39] = [
    "atm",
    "autopay",
    "balance",
    "cash",
    "charge",
    "charges",
    "chg",
    "chgs",
    "currency",
    "emi",
    "fcy",
    "fee",
    "fees",
    "forex",
    "gst",
    "cgst",
    "igst",
    "sgst",
    "imps",
    "int",
    "loan",
    "mark",
    "neft",
    "outstanding",
    "paid",
    "payment",
    "point",
    "points",
    "principal",
    "receipt",
    "received",
    "refund",
    "reversal",
    "rtgs",
    "tax",
    "tfr",
    "transfer",
    "trf",
    "waiver",
];
/// The same where a bank glues them to other letters.
const NO_PURCHASE_WITHIN: [&str; 7] = [
    "amort",
    "cashback",
    "instal",
    "interest",
    "markup",
    "reward",
    "surcharge",
];

/// Whether the words of a row say it is no purchase.
pub(super) fn no_purchase(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphabetic()).any(|word| {
        let word = word.to_ascii_lowercase();
        NO_PURCHASE.contains(&word.as_str()) || NO_PURCHASE_WITHIN.iter().any(|w| word.contains(w))
    })
}

/// Business words that a person's name can hold: a driver's trade, a surname a bank cut, and
/// the cut forms of longer words.
const DOUBTFUL: [&str; 7] = ["auto", "pri", "priv", "limi", "limit", "limite", "cente"];

/// Whether a whole word of a name is one only a business has, by the strict test of what may
/// leave the Mac. No UPI ID or company shape counts.
pub(super) fn surely_business(name: &str) -> bool {
    let listed = &words().raw.business_words;
    name.split(|c: char| !c.is_alphanumeric()).any(|word| {
        listed.iter().any(|w| word.eq_ignore_ascii_case(w))
            && !DOUBTFUL.iter().any(|w| word.eq_ignore_ascii_case(w))
    })
}

/// What a shop sells, when a whole word of its name says so.
pub(super) fn category_of(name: &str) -> Option<&'static str> {
    let listed = &words().raw.category_words;
    let find = |word: &str| {
        listed
            .iter()
            .find(|(_, list)| list.iter().any(|w| word.eq_ignore_ascii_case(w)))
            .map(|(category, _)| category.as_str())
    };
    let parts: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    // Card rows can print a space inside a word, so two parts may be one.
    (0..parts.len()).rev().find_map(|i| {
        let joined = i
            .checked_sub(1)
            .map(|before| parts[before].to_owned() + parts[i]);
        joined
            .and_then(|word| find(&word))
            .or_else(|| find(parts[i]))
    })
}

/// What a payment was for, when a whole word of the payer's note says so: the first that does.
pub(super) fn noted(note: &str) -> Option<&'static str> {
    let listed = &words().raw.note_words;
    note.split(|c: char| !c.is_alphanumeric()).find_map(|word| {
        listed
            .iter()
            .find(|(_, list)| list.iter().any(|w| word.eq_ignore_ascii_case(w)))
            .map(|(category, _)| category.as_str())
    })
}

/// Whether a printed row is a tax.
pub(super) fn is_tax(text: &str) -> bool {
    words().taxes.is_match(text)
}

/// The words of a text, lower-cased, each after one space.
pub(super) fn spaced(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .fold(String::new(), |all, word| all + " " + &word.to_lowercase())
}

/// Whether the text speaks of paying a card's bill.
pub(super) fn pays_card_bill(text: &str) -> bool {
    words().bills.is_match(&spaced(text))
}
