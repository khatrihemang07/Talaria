//! Each transaction with everything its printings say.

use super::brands::{self, Brand};
use super::printed::{What, parse};
use super::{Held, MoneyAccountKind, Own, text};

/// One name a transaction was printed with, cleaned.
#[derive(Debug, Clone)]
pub(super) struct Name {
    pub shown: String,
    pub norm: String,
    /// As printed, masked, to tell a business from a person.
    pub raw: String,
    /// The bank may have cut it.
    pub cut: bool,
    /// `PhonePe`'s.
    pub full: bool,
}

impl Name {
    /// `PhonePe`'s beats any printed, then the longest, then the one with fewer stray spaces.
    pub(super) fn rank(&self) -> (bool, usize, std::cmp::Reverse<usize>, &str) {
        let spaces = self.shown.matches(' ').count();
        (
            self.full,
            self.norm.chars().count(),
            std::cmp::Reverse(spaces),
            &self.shown,
        )
    }
}

pub(super) struct Row<'a> {
    pub held: &'a Held,
    pub kind: MoneyAccountKind,
    /// Days since a fixed day, to tell how far apart two are.
    pub day: Option<i64>,
    pub what: What,
    pub names: Vec<Name>,
    /// UPI IDs that belong to one party.
    pub ids: Vec<String>,
    pub message: Option<String>,
    pub number: Option<String>,
    pub shop: bool,
    pub refund: bool,
    pub brand: Option<&'static Brand>,
}

impl Row<'_> {
    pub(super) fn card(&self) -> bool {
        self.kind == MoneyAccountKind::Card
    }

    /// A card receiving a bill payment.
    pub(super) fn receipt(&self) -> bool {
        self.card() && !self.held.out && self.what == What::Receipt
    }

    /// The name this one row goes by: a whole one before a cut one.
    pub(super) fn best(&self) -> Option<&Name> {
        self.names
            .iter()
            .max_by_key(|name| (!name.cut, name.rank()))
    }

    pub(super) fn label(&self) -> String {
        let label = self.what.label(self.card(), self.held.out);
        match &self.number {
            Some(number) if self.what == What::Cheque => {
                let digits: Vec<char> = number.chars().collect();
                let last: String = digits[digits.len().saturating_sub(4)..].iter().collect();
                format!("{label} {last}")
            }
            _ => label.to_owned(),
        }
    }

    pub(super) fn texts(&self) -> impl Iterator<Item = &str> {
        self.held.printed.iter().map(String::as_str)
    }
}

/// Days from a fixed day to `2026-11-29`.
fn day(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let sane = (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
    let year = if month <= 2 { year - 1 } else { year };
    let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    sane.then(|| year * 365 + year / 4 - year / 100 + year / 400 + in_year)
}

pub(super) fn read<'a>(held: &'a Held, own: &[Own]) -> Row<'a> {
    let kind = own
        .iter()
        .find(|account| account.id == held.account)
        .map_or(MoneyAccountKind::Bank, |account| account.kind);
    let mut row = Row {
        held,
        kind,
        day: day(&held.date),
        what: What::Other,
        names: Vec::new(),
        ids: Vec::new(),
        message: None,
        number: None,
        shop: false,
        refund: false,
        brand: None,
    };
    // A shared handle joins nothing, but may still say which brand was paid.
    let mut handle = None;
    if let Some(full) = &held.full_name {
        row.add(full, false, true, false);
    }
    for printed in &held.printed {
        let parsed = parse(printed, kind == MoneyAccountKind::Card);
        if row.what == What::Other {
            row.what = parsed.what;
        }
        for (name, cut) in &parsed.names {
            row.add(name, *cut, false, parsed.stray);
        }
        match parsed.upi {
            Some(id) if text::shared_id(&id) => handle = handle.or_else(|| brands::find(&id, true)),
            Some(id) if !row.ids.contains(&id) => row.ids.push(id),
            _ => {}
        }
        row.message = row
            .message
            .or_else(|| parsed.note.as_deref().and_then(text::message));
        row.number = row.number.or(parsed.number);
        row.shop |= parsed.shop;
        row.refund |= parsed.refund;
    }
    row.brand = brand_of(&row).or(handle);
    row
}

fn brand_of(row: &Row<'_>) -> Option<&'static Brand> {
    let named = row.names.iter().find_map(|name| {
        brands::find(&name.raw.to_lowercase(), false)
            .or_else(|| brands::find(&name.shown.to_lowercase(), false))
    });
    let by_id = || row.ids.iter().find_map(|id| brands::find(id, true));
    let lender = || {
        let charged = matches!(row.what, What::Charge | What::Interest) && row.names.is_empty();
        charged
            .then(|| row.texts().find_map(brands::lender_in))
            .flatten()
    };
    named.or_else(by_id).or_else(lender)
}

impl Row<'_> {
    fn add(&mut self, raw: &str, cut: bool, full: bool, stray: bool) {
        let Some(shown) = text::clean_name(raw, stray) else {
            return;
        };
        let norm = text::norm(&shown);
        if !norm.is_empty() {
            let raw = text::mask(raw);
            self.names.push(Name {
                shown,
                norm,
                raw,
                cut,
                full,
            });
        }
    }
}
