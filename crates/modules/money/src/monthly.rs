//! What repeats: a payee paid in at least three months running, about once a month, on a
//! similar day. Missed once it still shows; missed two open months running it has stopped.

use std::collections::{BTreeMap, HashMap};

use crate::book::{Book, Item};
use crate::derive::Way;

/// How far a day may stray from the usual one.
const DAYS_APART: i32 = 5;
const RUNNING: usize = 3;

pub(crate) struct Seen {
    /// The usual day of the month.
    pub day: u32,
    /// Each month's main payment, by month, from the first of the run.
    pub amounts: BTreeMap<i32, i64>,
}

impl Seen {
    pub fn latest(&self) -> i64 {
        self.amounts
            .values()
            .next_back()
            .copied()
            .unwrap_or_default()
    }
}

/// Days between two days of a month, counting round its end.
fn apart(a: u32, b: u32) -> i32 {
    let d = (i32::try_from(a).unwrap_or(1) - i32::try_from(b).unwrap_or(1)).abs();
    d.min(30 - d).abs()
}

/// Such as `3rd`.
pub(crate) fn ordinal(day: u32) -> String {
    let end = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{end}")
}

/// Open months a payment may be missing from before it is taken to have stopped.
const STOPPED: usize = 2;

fn of(payments: &[&Item], open: &[i32], latest: i32) -> Option<Seen> {
    let mut months: BTreeMap<i32, Vec<&Item>> = BTreeMap::new();
    for item in payments {
        months.entry(item.month).or_default().push(item);
    }
    let mut month = *months.keys().next_back()?;
    let missed = open.iter().filter(|m| **m > month).count();
    if missed >= STOPPED || (open.is_empty() && month < latest) {
        return None;
    }
    let mut run = Vec::new();
    while let Some(paid) = months.get(&month).filter(|p| p.len() <= 2) {
        let main = paid.iter().max_by_key(|i| i.amount)?;
        run.push((month, main.amount, Book::day(main)));
        month -= 1;
    }
    if run.len() < RUNNING {
        return None;
    }
    let mut days: Vec<u32> = run.iter().map(|r| r.2).collect();
    days.sort_unstable();
    let day = days[days.len() / 2];
    days.iter()
        .all(|d| apart(*d, day) <= DAYS_APART)
        .then(|| Seen {
            day,
            amounts: run.into_iter().map(|r| (r.0, r.1)).collect(),
        })
}

/// What repeats among `items`, going `way`, by payee.
pub(crate) fn among<'a>(
    book: &Book,
    items: impl IntoIterator<Item = &'a Item>,
    way: Way,
) -> HashMap<&'a str, Seen> {
    let open = book.open_months();
    let latest = book.months.keys().next_back().copied().unwrap_or_default();
    let mut by_payee: HashMap<&str, Vec<&Item>> = HashMap::new();
    for item in items {
        // Instalments end, so they make no shop one paid every month.
        if let (Some(payee), None) = (&item.line.payee, item.line.part)
            && item.line.way == way
        {
            by_payee.entry(payee).or_default().push(item);
        }
    }
    by_payee
        .into_iter()
        .filter_map(|(payee, items)| Some((payee, of(&items, &open, latest)?)))
        .collect()
}

/// What is paid every month.
pub(crate) fn find(book: &Book) -> HashMap<String, Seen> {
    among(book, &book.items, Way::Out)
        .into_iter()
        .map(|(payee, seen)| (payee.to_string(), seen))
        .collect()
}
