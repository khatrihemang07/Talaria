//! Behaviour through `derive` alone. Every name, id, number and bank here is invented.

mod categories;
mod payees;
mod properties;
mod shapes;
mod transfers;

use super::*;

pub(super) const SAVINGS: i64 = 1;
pub(super) const SECOND: i64 = 2;
pub(super) const CARD: i64 = 3;
pub(super) const OTHER_CARD: i64 = 4;
pub(super) const LOAN: i64 = 5;

pub(super) fn own() -> Vec<Own> {
    let account = |id, issuer: &str, kind, digits: &str| Own {
        id,
        issuer: issuer.into(),
        kind,
        digits: vec![digits.into()],
        covered: Vec::new(),
    };
    vec![
        account(SAVINGS, "Harbour Bank", MoneyAccountKind::Bank, "4821"),
        account(SECOND, "Cedar Bank", MoneyAccountKind::Bank, "7305"),
        account(CARD, "Harbour Bank", MoneyAccountKind::Card, "9012"),
        account(OTHER_CARD, "Cedar Bank", MoneyAccountKind::Card, "3344"),
        account(LOAN, "Lantern Finance", MoneyAccountKind::Loan, "6677"),
    ]
}

fn row(id: i64, account: i64, date: &str, out: bool, rupees: i64, text: &str) -> Held {
    Held {
        id,
        account,
        date: date.into(),
        out,
        amount: rupees * 100,
        reference: None,
        printed: vec![text.into()],
        full_name: None,
    }
}

pub(super) fn paid(id: i64, date: &str, rupees: i64, text: &str) -> Held {
    row(id, SAVINGS, date, true, rupees, text)
}

pub(super) fn got(id: i64, date: &str, rupees: i64, text: &str) -> Held {
    row(id, SAVINGS, date, false, rupees, text)
}

pub(super) fn on(account: i64, mut held: Held) -> Held {
    held.account = account;
    held
}

pub(super) fn upi(name: &str, id: &str, note: &str) -> String {
    format!("UPI/DR/000000000000/{name}/HARB/{id}/{note}")
}

/// The categories there are at first.
const CATEGORIES: &str = "
    food food.groceries food.eating_out food.delivery
    home home.rent home.domestic_help home.electricity home.gas home.water
    bills bills.mobile bills.internet bills.subscriptions
    transport transport.fuel transport.cabs transport.tolls
    trips trips.trains trips.bus trips.flights trips.hotels
    shopping health health.pharmacy health.doctor
    leisure leisure.sports leisure.gym leisure.movies leisure.events
    insurance loans investments investments.mutual_funds investments.stocks
    family people people.friends other other.cash other.charges other.taxes";

pub(super) fn choices() -> Choices {
    Choices {
        categories: CATEGORIES.split_whitespace().map(String::from).collect(),
        ..Choices::default()
    }
}

pub(super) fn run(held: &[Held]) -> Derived {
    derive(held, &own(), &choices())
}

pub(super) fn key(derived: &Derived, id: i64) -> &str {
    derived.lines[&id].payee.as_deref().unwrap_or("-")
}

pub(super) fn name(derived: &Derived, id: i64) -> &str {
    derived
        .payees
        .get(key(derived, id))
        .map_or("-", |p| &p.name)
}

pub(super) fn category(derived: &Derived, id: i64) -> &str {
    derived.lines[&id].category.as_deref().unwrap_or("-")
}

pub(super) fn way(derived: &Derived, id: i64) -> Way {
    derived.lines[&id].way
}
