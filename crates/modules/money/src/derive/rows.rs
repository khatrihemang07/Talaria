//! Each transaction with everything its printings say.

use super::brands::{self, Brand};
use super::printed::{Instalment, Parsed, Pass, What};
use crate::text::days;

use super::{Held, MoneyAccountKind, Own, text, transfers};

/// One name a transaction was printed with, cleaned.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // What is known of it.
pub(super) struct Name {
    pub shown: String,
    pub norm: String,
    /// As printed, masked, to tell a business from a person.
    pub raw: String,
    /// The bank may have cut it.
    pub cut: bool,
    /// `PhonePe`'s.
    pub full: bool,
    /// Read out of a UPI handle: it names the row, and joins nothing.
    pub guess: bool,
    /// Beyond doubt a shop's, and so one that may leave the Mac (ADR 0026): printed whole with
    /// a word only a business has, or by a card at a shop's counter.
    pub proven: bool,
}

impl Name {
    /// `PhonePe`'s beats any printed, then the longest, then the one with fewer stray spaces.
    pub(super) fn rank(&self) -> (bool, bool, usize, std::cmp::Reverse<usize>, &str) {
        let spaces = std::cmp::Reverse(self.shown.matches(' ').count());
        let length = self.norm.chars().count();
        (!self.guess, self.full, length, spaces, &self.shown)
    }
}

#[allow(clippy::struct_excessive_bools)] // What its printings say.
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
    /// Which instalment of a card purchase, and of how many.
    pub instalment: Option<Instalment>,
    pub shop: bool,
    pub refund: bool,
    pub brand: Option<&'static Brand>,
    /// The issuer of the own loan whose number the row prints.
    pub loan: Option<String>,
    /// Printed as a card bill.
    billed: bool,
    /// What the row went by before newer shapes read it.
    pub former: Vec<String>,
    /// A printing has the shape of a reversal.
    pub reversal: bool,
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
            .max_by_key(|name| (!name.guess, !name.cut, name.rank()))
    }

    /// Money paid by card or UPI, whose words speak of nothing else. A UPI row's note and
    /// bank are not asked, only its names.
    fn purchase(&self) -> bool {
        if !self.held.out || self.instalment.is_some() {
            return false;
        }
        match self.what {
            What::Card => !self.texts().any(text::no_purchase),
            What::Upi => !self.names.iter().any(|name| text::no_purchase(&name.raw)),
            _ => false,
        }
    }

    pub(super) fn label(&self) -> String {
        if let Some(issuer) = &self.loan {
            return issuer.clone();
        }
        let label = self.what.label(self.card(), self.held.out);
        match &self.number {
            Some(number) if matches!(self.what, What::Cheque | What::Account) => {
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

/// The atom of rows that are nothing but what `label` says.
pub(super) fn row_atom(label: &str) -> String {
    format!("row:{}", label.to_lowercase().replace(' ', ":"))
}

pub(super) fn read<'a>(held: &'a Held, own: &[Own], pass: &mut Pass<'_>) -> Row<'a> {
    let kind = own
        .iter()
        .find(|account| account.id == held.account)
        .map_or(MoneyAccountKind::Bank, |account| account.kind);
    let mut row = Row {
        held,
        kind,
        day: days(&held.date),
        what: What::Other,
        names: Vec::new(),
        ids: Vec::new(),
        message: None,
        number: None,
        instalment: None,
        shop: false,
        refund: false,
        brand: None,
        loan: None,
        billed: false,
        former: Vec::new(),
        reversal: false,
    };
    // A shared handle joins nothing, but may still say which brand was paid.
    let mut handle = None;
    // PhonePe's "Requested by" names the account's owner, not who was paid.
    let asked = |name: &&String| !name.to_lowercase().starts_with("requested by");
    if let Some(full) = held.full_name.as_ref().filter(asked) {
        row.add(full, false, true, false);
    }
    // A card can pay a person by UPI.
    let by_upi = held.full_name.is_some()
        || held
            .printed
            .iter()
            .any(|text| text.to_ascii_lowercase().contains("upi"));
    for printed in &held.printed {
        let parsed = pass.parse(printed, kind == MoneyAccountKind::Card);
        let counter = parsed.what == What::Card && parsed.shop && !by_upi;
        let before = row.names.len();
        row.reversal |= parsed.what == What::Reversal;
        // A printing with stray words in front reads as a purchase; any other may say what
        // the money in is.
        if row.what == What::Other || parsed.what == What::Receipt && !held.out {
            row.what = parsed.what;
        }
        for (name, cut) in &parsed.names {
            row.add(name, *cut, false, parsed.stray);
        }
        if counter {
            for name in &mut row.names[before..] {
                name.proven |= !name.cut && !name.guess;
            }
        }
        if let Some(id) = parsed.upi.as_deref().filter(|_| parsed.handle) {
            if text::is_qr_name(id) {
                row.shop = true;
            } else if !text::shared_id(id) && text::behind_gateway(id).is_none() {
                row.guess(id, NAMING);
            }
        }
        if let Some(before) = &parsed.before {
            row.remember(before);
        }
        row.billed |= parsed.bill;
        match &parsed.upi {
            Some(id) if text::shared_id(id) => handle = handle.or_else(|| brands::in_id(id)),
            Some(id) if !row.ids.contains(id) => row.ids.push(id.clone()),
            _ => {}
        }
        row.message = row
            .message
            .or_else(|| parsed.note.as_deref().and_then(text::message));
        row.number = row.number.or_else(|| parsed.number.clone());
        row.instalment = row.instalment.or(parsed.instalment);
        row.shop |= parsed.shop;
        row.refund |= parsed.refund;
    }
    // Only a payment app tells of it.
    if held.printed.is_empty() {
        row.what = What::Upi;
    }
    if row.shop && row.what == What::Other && row.names.is_empty() {
        row.what = What::Upi;
    }
    row.brand = brand_of(&row).or(handle);
    row.settle(own);
    if !row.purchase() {
        for name in &mut row.names {
            name.proven = false;
        }
    }
    row
}

fn brand_of(row: &Row<'_>) -> Option<&'static Brand> {
    let named = row.names.iter().find_map(|name| {
        brands::find(&name.raw.to_lowercase(), false)
            .or_else(|| brands::find(&name.shown.to_lowercase(), false))
    });
    let by_id = || row.ids.iter().find_map(|id| brands::in_id(id));
    let lender = || {
        let charged = matches!(row.what, What::Charge | What::Interest) && row.names.is_empty();
        charged
            .then(|| row.texts().find_map(brands::lender_in))
            .flatten()
    };
    named.or_else(by_id).or_else(lender)
}

/// Fewest letters of a UPI handle that can name someone, and of a name printed as an ID.
const NAMING: usize = 4;
const FEWEST: usize = 3;

impl Row<'_> {
    /// A name out of a handle's letters.
    fn guess(&mut self, id: &str, fewest: usize) {
        let handle = id.split('@').next().unwrap_or_default();
        if text::is_qr(handle) {
            self.shop = true;
            return;
        }
        let letters: String = handle.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.chars().count() >= fewest {
            let before = self.names.len();
            self.add(&letters.to_uppercase(), false, false, false);
            for name in &mut self.names[before..] {
                name.guess = true;
                name.proven = false;
            }
        }
    }

    /// What the row went by when it read as `before`: its names, its ID, else what it was.
    fn remember(&mut self, before: &Parsed) {
        let names = before.names.iter();
        let mut atoms: Vec<String> = names
            .filter_map(|(name, _)| text::clean_name(name, before.stray))
            .map(|name| format!("name:{}", text::norm(&name)))
            .collect();
        let id = before.upi.as_deref().filter(|id| !text::shared_id(id));
        atoms.extend(id.map(|id| format!("upi:{id}")));
        if atoms.is_empty() {
            let label = before.what.label(self.card(), self.held.out);
            atoms.push(row_atom(label));
        }
        self.former.extend(atoms);
    }

    /// What the row is, when that says more than any name on it.
    fn settle(&mut self, own: &[Own]) {
        if self.what == What::Account {
            // Only an own account's digits make it the user's: then the holder printed
            // beside it says nothing.
            let mine: Vec<&Own> = own.iter().filter(|a| transfers::names(self, a)).collect();
            if !mine.is_empty() {
                self.names.clear();
                self.brand = None;
            }
            let loan = mine.iter().find(|a| a.kind == MoneyAccountKind::Loan);
            self.loan = loan.map(|account| account.issuer.clone());
        }
        let lite = |text: &str| {
            let text = text.to_lowercase();
            text.contains("upilite")
                || text.contains("upi lite")
                || text.starts_with("upl/")
                || text.contains(" upl/")
        };
        let month = self.what == What::Emi || (self.what == What::EmiMoved && self.held.out);
        let special = if month {
            Some(brands::CARD_EMI)
        } else if self.texts().any(lite) {
            Some(brands::UPI_LITE)
        } else {
            self.pays_bill(own).then_some(brands::CARD_BILL)
        };
        if let Some(brand) = special.and_then(brands::named) {
            self.brand = Some(brand);
        }
    }

    /// A savings payment towards a card. A UPI note may speak of a card while paying a person,
    /// so there only the payee's own name or ID counts, or the bill app's words.
    fn pays_bill(&self, own: &[Own]) -> bool {
        if self.kind != MoneyAccountKind::Bank || !self.held.out {
            return false;
        }
        let worded = if self.what == What::Upi {
            self.names
                .iter()
                .any(|name| text::pays_card_bill(&name.raw))
                || self.ids.iter().any(|id| text::pays_card_bill(id))
                || self
                    .texts()
                    .any(|t| text::spaced(t).contains(" payment on cred"))
        } else {
            self.texts().any(text::pays_card_bill)
        };
        worded
            || self.billed
            || own
                .iter()
                .filter(|account| account.kind == MoneyAccountKind::Card)
                .any(|account| transfers::names(self, account))
    }

    /// Whether this is a payment towards a card's bill.
    pub(super) fn bill(&self) -> bool {
        self.held.out
            && self
                .brand
                .is_some_and(|brand| brand.name == brands::CARD_BILL)
    }

    fn add(&mut self, raw: &str, cut: bool, full: bool, stray: bool) {
        if text::is_qr_name(raw.trim()) {
            self.shop = true;
            return;
        }
        match text::as_id(raw.trim()) {
            _ if text::shared_id(raw) => return,
            Some(text::Id::Qr(id)) => {
                self.shop = true;
                let id = id.to_lowercase();
                if !self.ids.contains(&id) {
                    self.ids.push(id);
                }
                return;
            }
            Some(text::Id::Own(local)) => return self.guess(local, FEWEST),
            None => {}
        }
        let Some(shown) = text::clean_name(raw, stray) else {
            return;
        };
        let norm = text::norm(&shown);
        if !norm.is_empty() {
            let proven = !cut && text::surely_business(raw);
            let raw = text::mask(raw);
            self.names.push(Name {
                proven,
                shown,
                norm,
                raw,
                cut,
                full,
                guess: false,
            });
        }
    }
}
