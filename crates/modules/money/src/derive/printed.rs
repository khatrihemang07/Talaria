//! Reading one printed row: what it is, and the name, UPI ID and words it carries. The shapes
//! banks print are data in `formats.toml`.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum What {
    #[default]
    Other,
    Upi,
    Card,
    Cash,
    CashDeposit,
    Charge,
    Interest,
    Cheque,
    Neft,
    Imps,
    Rtgs,
    Net,
    Bill,
    Auto,
    Standing,
    Yono,
    TaxRefund,
    Emi,
    /// A card purchase moved into instalments.
    EmiMoved,
    /// A move to or from a numbered account.
    Account,
    Reversal,
    /// A card statement receiving a bill payment.
    Receipt,
}

impl What {
    /// What a row with no name is called.
    pub(super) fn label(self, card: bool, out: bool) -> &'static str {
        match self {
            Self::Other if card => "Card payment",
            Self::Other => "Bank transfer",
            Self::Upi => "UPI payment",
            Self::Card => "Card payment",
            Self::Cash => "Cash withdrawal",
            Self::CashDeposit => "Cash deposit",
            Self::Charge => "Bank charge",
            Self::Interest => "Interest",
            Self::Cheque => "Cheque",
            Self::Neft => "NEFT transfer",
            Self::Imps => "IMPS transfer",
            Self::Rtgs => "RTGS transfer",
            Self::Net => "Net banking transfer",
            Self::Bill => "Bill payment",
            Self::Auto if out => "Auto debit",
            Self::Auto => "Auto credit",
            Self::Standing => "Standing instruction",
            Self::Yono => "YONO transfer",
            Self::TaxRefund => "Tax refund",
            Self::Emi | Self::EmiMoved => "Card EMI",
            Self::Receipt => "Card bill",
            Self::Account => "Account ending",
            Self::Reversal => "UPI reversal",
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // Flags of one line of data.
struct Shape {
    re: String,
    on: Option<String>,
    what: What,
    cut: bool,
    shop: bool,
    refund: bool,
    stray: bool,
    fixed: Option<String>,
    /// Came after 0.10.0.
    new: bool,
    /// A card bill, whatever its words.
    bill: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    strip: Vec<String>,
    account: String,
    holder: String,
    format: Vec<Shape>,
}

/// The shapes of one kind of statement, tried in one pass. A shape's own pattern is compiled
/// when the set first says it matches: most match no row, and together they take the most.
struct Shapes {
    set: RegexSet,
    each: Vec<(OnceCell<Option<Regex>>, &'static Shape)>,
}

struct Formats {
    strip: Vec<Regex>,
    account: Option<Regex>,
    holder: Option<Regex>,
    bank: OnceCell<Shapes>,
    card: OnceCell<Shapes>,
}

fn raw() -> &'static Raw {
    static RAW: OnceLock<Raw> = OnceLock::new();
    RAW.get_or_init(|| toml::from_str(include_str!("formats.toml")).unwrap_or_default())
}

fn one(pattern: &str) -> Option<Regex> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .ok()
}

/// Who a row says holds an account, such as after "of Mr".
pub(crate) fn holder_in(text: &str) -> Option<String> {
    static HOLDER: OnceLock<Option<Regex>> = OnceLock::new();
    let holder = HOLDER.get_or_init(|| one(&raw().holder)).as_ref()?;
    let found = holder.captures(text.trim())?;
    Some(found["name"].trim().to_owned())
}

fn shapes(on: &str) -> Shapes {
    let each: Vec<(OnceCell<Option<Regex>>, &Shape)> = raw()
        .format
        .iter()
        .filter(|shape| shape.on.as_deref().is_none_or(|only| only == on))
        .map(|shape| (OnceCell::new(), shape))
        .collect();
    let set = RegexSetBuilder::new(each.iter().map(|(_, shape)| shape.re.as_str()))
        .case_insensitive(true)
        .build()
        .unwrap_or_else(|_| RegexSet::empty());
    Shapes { set, each }
}

impl Formats {
    /// Compiled for one pass and let go. What they take for that moment mostly stays with the
    /// allocator, so a side's shapes wait until one of its rows is read.
    fn new() -> Self {
        Self {
            strip: raw().strip.iter().filter_map(|p| one(p)).collect(),
            account: one(&raw().account),
            holder: one(&raw().holder),
            bank: OnceCell::new(),
            card: OnceCell::new(),
        }
    }
}

/// What each printed row was read as, kept so that only a row never read before needs the
/// patterns again.
#[derive(Default)]
pub(crate) struct Readings {
    bank: HashMap<String, Parsed>,
    card: HashMap<String, Parsed>,
}

/// One pass over all the rows. What it does not ask for is forgotten, and the patterns go with
/// it at its end.
pub(super) struct Pass<'a> {
    before: Readings,
    now: &'a mut Readings,
    formats: Option<Formats>,
}

impl<'a> Pass<'a> {
    pub(super) fn new(readings: &'a mut Readings) -> Self {
        Self {
            before: std::mem::take(readings),
            now: readings,
            formats: None,
        }
    }

    pub(super) fn parse(&mut self, text: &str, card: bool) -> &Parsed {
        let (before, now) = if card {
            (&mut self.before.card, &mut self.now.card)
        } else {
            (&mut self.before.bank, &mut self.now.bank)
        };
        let formats = &mut self.formats;
        now.entry(text.to_owned()).or_insert_with(|| {
            before
                .remove(text)
                .unwrap_or_else(|| formats.get_or_insert_with(Formats::new).parse(text, card))
        })
    }
}

/// Which instalment a row is, and of how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Instalment {
    pub number: u32,
    pub of: u32,
}

/// What one printed row says. Names and notes are as printed.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // What a shape flags.
pub(super) struct Parsed {
    pub what: What,
    /// The names it gives, each with whether the bank may have cut it.
    pub names: Vec<(String, bool)>,
    pub upi: Option<String>,
    /// The UPI handle is all that names the other side.
    pub handle: bool,
    pub note: Option<String>,
    /// A cheque's number.
    pub number: Option<String>,
    /// Which instalment it is, and of how many.
    pub instalment: Option<Instalment>,
    pub shop: bool,
    pub refund: bool,
    pub stray: bool,
    pub bill: bool,
    /// What the shapes of 0.10.0 made of the row, when a newer one reads it.
    pub before: Option<Box<Parsed>>,
}

/// A bank's cut leaves at least this many characters.
const CUT_AT: usize = 7;
/// State Bank cuts an account holder's name at about twenty letters.
const HOLDER_CUT_AT: usize = 18;
/// No real row is longer; more is not read.
const LONGEST: usize = 400;

impl Formats {
    fn parse(&self, text: &str, card: bool) -> Parsed {
        let mut parsed = self.shaped(text, card);
        let nameless = parsed.names.is_empty()
            && matches!(parsed.what, What::Account | What::Other | What::Net);
        let holder = self.holder.as_ref().filter(|_| nameless && !card);
        if let Some(found) = holder.and_then(|re| re.captures(text.trim())) {
            let name = found["name"].trim().to_owned();
            let cut = name.chars().count() >= HOLDER_CUT_AT;
            parsed.names.push((name, cut));
        }
        if !card
            && parsed.what == What::Upi
            && parsed.names.is_empty()
            && let Some(name) = after_remark(text)
        {
            if parsed.before.is_none() {
                parsed.before = Some(Box::new(parsed.clone()));
            }
            parsed.names.push((name, false));
        }
        // "ZORBA REFUND" is Zorba's money back, not another payee.
        let mut back = false;
        for (name, _) in &mut parsed.names {
            if let Some(shop) = without_refund(name) {
                *name = shop;
                back = true;
            }
        }
        parsed.refund |= back;
        parsed
    }

    fn shaped(&self, text: &str, card: bool) -> Parsed {
        let mut text: String = text.trim().chars().take(LONGEST).collect();
        let account = self.account.as_ref().filter(|_| !card);
        if let Some(found) = account.and_then(|re| re.captures(&text)) {
            return Parsed {
                what: What::Account,
                number: Some(found["number"].to_owned()),
                ..Parsed::default()
            };
        }
        for strip in &self.strip {
            if let Some(range) = strip.find(&text).map(|found| found.range()) {
                text.replace_range(range, "");
            }
        }
        let shapes = if card {
            self.card.get_or_init(|| shapes("card"))
        } else {
            self.bank.get_or_init(|| shapes("bank"))
        };
        let matched = shapes.set.matches(&text);
        let mut matched = matched.iter().filter_map(|i| shapes.each.get(i));
        let Some(first) = matched.next() else {
            return Parsed::default();
        };
        let mut parsed = read(first, &text);
        if first.1.new {
            let older = matched.find(|(_, shape)| !shape.new);
            parsed.before = Some(Box::new(
                older.map_or_else(Parsed::default, |o| read(o, &text)),
            ));
        }
        parsed
    }
}

/// The characters ICICI's date-range statement keeps of the payer's remark.
const REMARK: usize = 10;
/// It also stops the line at this many characters up to the end of the remark.
const REMARK_ENDS_BY: usize = 100;

/// That statement prints the payee straight after the remark, not before "UPI/". Read from the
/// untouched text: a closing "/", which says no payee follows, is stripped for the shapes.
fn after_remark(text: &str) -> Option<String> {
    let (head, tail) = text.trim().strip_prefix("UPI/")?.split_once("/DELE-")?;
    if tail.ends_with('/') {
        return None;
    }
    let used = "UPI//DELE-".len() + head.chars().count();
    let tail: Vec<char> = tail.chars().collect();
    let mut at = REMARK.min(REMARK_ENDS_BY.saturating_sub(used));
    // Then it sometimes cuts one shorter still, and the name's capital is left in the remark.
    let last = at.checked_sub(2).and_then(|from| tail.get(from..at));
    if at < REMARK
        && let Some(&[before, capital]) = last
        && before.is_lowercase()
        && capital.is_uppercase()
    {
        at -= 1;
    }
    let name: String = tail.get(at..)?.iter().collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The name before a last word saying the money came back.
fn without_refund(name: &str) -> Option<String> {
    let (shop, last) = name.trim_end().rsplit_once(' ')?;
    ["refund", "reversal"]
        .iter()
        .any(|word| last.eq_ignore_ascii_case(word))
        .then(|| shop.trim_end().to_owned())
}

fn instalment(number: Option<String>, of: Option<String>) -> Option<Instalment> {
    let (number, of) = (number?.parse().ok()?, of?.parse().ok()?);
    (1 <= number && number <= of && of > 1).then_some(Instalment { number, of })
}

/// What one shape that matches the text says of it.
fn read((re, shape): &(OnceCell<Option<Regex>>, &'static Shape), text: &str) -> Parsed {
    let re = re.get_or_init(|| one(&shape.re)).as_ref();
    let Some(found) = re.and_then(|re| re.captures(text)) else {
        return Parsed::default();
    };
    let group = |name: &str| {
        let value = found.name(name)?.as_str().trim();
        (!value.is_empty()).then(|| value.to_owned())
    };
    let cut = |name: &str| shape.cut && name.chars().count() >= CUT_AT;
    let mut names: Vec<(String, bool)> = Vec::new();
    if let Some(fixed) = &shape.fixed {
        names.push((fixed.clone(), false));
    } else {
        if let Some(name) = group("name") {
            let cut = cut(&name);
            names.push((name, cut));
        }
        if let Some(short) = group("short") {
            let cut = short.chars().count() >= CUT_AT;
            names.push((short, cut));
        }
    }
    Parsed {
        what: shape.what,
        names,
        handle: group("handle").is_some(),
        upi: group("upi")
            .or_else(|| group("handle"))
            .filter(|id| !id.to_lowercase().contains("xxx"))
            .map(|id| id.to_lowercase()),
        note: group("note"),
        number: group("number"),
        instalment: instalment(group("part"), group("parts")),
        shop: shape.shop,
        refund: shape.refund,
        stray: shape.stray,
        bill: shape.bill,
        before: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pattern that does not compile would only show as rows it never reads: each is compiled
    /// here, since a pass compiles those alone that a row asks for.
    #[test]
    fn every_shipped_shape_is_read() {
        for shape in &raw().format {
            assert!(one(&shape.re).is_some(), "{}", shape.re);
        }
        let read = shapes("bank").set.len() + shapes("card").set.len();
        let shared = raw().format.iter().filter(|s| s.on.is_none()).count();
        assert!(shared > 0);
        assert_eq!(read, raw().format.len() + shared);
        assert_eq!(Formats::new().strip.len(), raw().strip.len());
    }
}
