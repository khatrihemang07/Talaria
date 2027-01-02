//! Works out, from what the statements printed and what the user chose, who each payment was
//! with, what it was for and what is only a move between the user's own accounts. Pure: the same
//! input gives the same answer, nothing here is stored, and calling it again is always safe.

mod brands;
mod lines;
mod payees;
mod plans;
mod printed;
mod rows;
#[cfg(test)]
mod tests;
mod text;
mod transfers;

use std::collections::{HashMap, HashSet};

pub(crate) use plans::Part;
pub(crate) use printed::{Readings, holder_in};
pub(crate) use text::is_business_word;
pub(crate) use transfers::prints_number;

/// Whether a savings row's words say it is money that came back: a reversal, or a payment
/// returned or bounced. The shape of a reversal says so too: [`Derived::reversals`].
pub(crate) fn says_returned(text: &str) -> bool {
    let words = [
        "reversal", "reversed", "rev", "rvsl", "return", "returned", "bounce", "bounced",
    ];
    text.split(|c: char| !c.is_ascii_alphabetic())
        .any(|w| words.iter().any(|back| w.eq_ignore_ascii_case(back)))
}

use crate::types::{MoneyAccountKind, MoneyKind};

/// An account whose statements ended this long before the newest is long silent: it holds no
/// month up, is left out of Net balance, and no card statement is awaited from it.
pub(crate) const STALE_DAYS: i64 = 60;

/// A counted transaction, however many statements printed it.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    pub id: i64,
    pub account: i64,
    /// `2026-11-29`.
    pub date: String,
    pub out: bool,
    /// Paise, above zero.
    pub amount: i64,
    /// The bank's own reference, such as a UPI one.
    pub reference: Option<String>,
    /// Every different way it was printed, fullest first. Never empty.
    pub printed: Vec<String>,
    /// The full name `PhonePe` has for it.
    pub full_name: Option<String>,
}

/// One of the user's bank accounts.
#[derive(Debug, Clone)]
pub(crate) struct Own {
    pub id: i64,
    /// Such as "Harbour Bank".
    pub issuer: String,
    pub kind: MoneyAccountKind,
    /// The digits it is known by, at least the last four where a statement printed them.
    pub digits: Vec<String>,
    /// The days its statements cover, first and last, in order and apart.
    pub covered: Vec<(i64, i64)>,
}

/// What the user said. Keys of payees are those [`Derived`] gave at the time.
#[derive(Debug, Clone, Default)]
pub(crate) struct Choices {
    /// A category for one transaction alone.
    pub transactions: HashMap<i64, String>,
    /// A payee's category.
    pub payees: HashMap<String, String>,
    /// A payee's name.
    pub names: HashMap<String, String>,
    /// Transactions the user said are no transfer: no pair has them.
    pub not_transfers: HashSet<i64>,
    /// The categories there are.
    pub categories: HashSet<String>,
    /// For each subcategory, its category.
    pub parents: HashMap<String, String>,
    /// Where the payees of a removed category went. Followed until one that exists.
    pub moved: HashMap<String, String>,
    /// What AI guessed of a shop, by its key. Only where nothing else says.
    pub guesses: HashMap<String, String>,
    /// What AI was less sure of, by the shop's key. It places nothing.
    pub suggestions: HashMap<String, String>,
    /// Top categories that do not count as spent.
    pub uncounted: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Out,
    In,
    Refund,
    Transfer,
    /// Inside a loan account.
    Loan,
    /// A card receiving a bill payment that nothing here is paired with: none was found, not
    /// all of it, or the user said it is no transfer. Also a purchase moved to instalments
    /// that is not here. Counted nowhere.
    Aside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    /// The payee's key. None for `Transfer`, `Loan` and `Aside`.
    pub payee: Option<String>,
    pub way: Way,
    /// The other side of a transfer.
    pub other: Option<i64>,
    /// For `Out` and `Refund` only. `unsorted` for Not sorted.
    pub category: Option<String>,
    /// The category was chosen for this one alone.
    pub only_this: bool,
    /// The category is AI's guess.
    pub guessed: bool,
    /// The words sent with a payment, when they say something.
    pub message: Option<String>,
    /// On a card instalment.
    pub part: Option<Part>,
    /// On the credit that moves a purchase to instalments, that purchase.
    pub moved: Option<i64>,
    /// On a card payment while a card's statement is awaited: what no receipt covers.
    pub waiting: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Payee {
    /// The name to show: the user's, else the fullest read.
    pub name: String,
    /// The name read from statements.
    pub read: String,
    pub kind: MoneyKind,
    /// What its payments are for, `unsorted` when nobody knows.
    pub category: String,
    /// The user, a known shop, bank or lender, or AI's guess decided the category.
    pub placed: bool,
    /// The category is AI's guess.
    pub guessed: bool,
    /// What AI suggests for a shop nobody placed, not applied.
    pub suggested: Option<String>,
    /// It has a name, its own or the user's, and not only what kind of row it was.
    pub named: bool,
    /// The name that may leave the Mac (ADR 0026), where one is beyond doubt a shop's.
    pub proven: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Derived {
    pub lines: HashMap<i64, Line>,
    /// By key. A key is opaque: it tells nothing of the name or UPI ID it stands for. It stays
    /// the same when more statements arrive; where two turn out to be one
    /// payee, choices made under either still hold, the newer key's first.
    pub payees: HashMap<String, Payee>,
    /// Keys that now belong to another payee, to that payee's key.
    pub joined: HashMap<String, String>,
    /// How many card bill payments the receipts here cover only in part.
    #[cfg_attr(not(test), allow(dead_code))] // For measuring on real statements.
    pub partly: usize,
    /// The savings transactions printed in the shape of a reversal.
    pub reversals: HashSet<i64>,
}

/// [`derive_keeping`] with nothing read before.
#[cfg(test)]
pub(crate) fn derive(held: &[Held], own: &[Own], choices: &Choices) -> Derived {
    derive_keeping(held, own, choices, &mut Readings::default())
}

/// Works out every transaction's line and every payee. `readings` is what the rows were read
/// as the last time, and is left holding what they were read as now.
pub(crate) fn derive_keeping(
    held: &[Held],
    own: &[Own],
    choices: &Choices,
    readings: &mut Readings,
) -> Derived {
    // In one order, so the answer never depends on the order given.
    let mut held: Vec<&Held> = held.iter().collect();
    held.sort_by(|a, b| (&a.date, a.id).cmp(&(&b.date, b.id)));
    let mut pass = printed::Pass::new(readings);
    let rows: Vec<rows::Row<'_>> = held.iter().map(|h| rows::read(h, own, &mut pass)).collect();
    // The patterns are not needed past here.
    drop(pass);
    let found = transfers::find(&rows, own, &choices.not_transfers);
    let mut derived = lines::lines(&rows, &payees::group(&rows), &found, choices);
    let reversed = rows.iter().filter(|r| r.reversal && !r.card());
    derived.reversals = reversed.map(|r| r.held.id).collect();
    derived
}
