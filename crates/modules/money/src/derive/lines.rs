//! Turns payees and pairs into each transaction's line and each payee's entry.

use std::collections::{HashMap, HashSet};

use super::payees::{Group, Grouped};
use super::plans;
use super::printed::What;
use super::rows::Row;
use super::text;
use super::transfers::{Found, mentions, references};
use super::{Choices, Derived, Line, MoneyAccountKind, MoneyKind, Payee, Way};

const UNSORTED: &str = "unsorted";
/// How long after a purchase it can be moved to instalments.
const MOVED_WITHIN: i64 = 90;
/// And to move only part of it.
const PART_WITHIN: i64 = 7;

/// The category, or where the payees of a removed one went. None when that leads nowhere.
fn follow<'a>(choices: &'a Choices, category: &'a str) -> Option<String> {
    let mut at = category;
    let mut seen = HashSet::new();
    while seen.insert(at) {
        if at == UNSORTED || choices.categories.contains(at) {
            return Some(at.to_owned());
        }
        at = choices.moved.get(at)?;
    }
    None
}

/// What the user said of a payee, under its key or any it took over.
struct Said<'a> {
    choices: &'a Choices,
    took: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Said<'a> {
    fn find<T>(&self, key: &str, under: impl Fn(&str) -> Option<T>) -> Option<T> {
        under(key).or_else(|| self.took.get(key)?.iter().find_map(|old| under(old)))
    }

    fn category(&self, key: &str) -> Option<String> {
        let choices = self.choices;
        self.find(key, |k| follow(choices, choices.payees.get(k)?))
    }

    fn name(&self, key: &str) -> Option<&'a String> {
        let choices = self.choices;
        self.find(key, |k| choices.names.get(k))
    }

    /// AI's guess, for a shop alone.
    fn guess(&self, key: &str, group: &Group) -> Option<String> {
        let choices = self.choices;
        let shop = group.kind == MoneyKind::Shop;
        shop.then(|| self.find(key, |k| follow(choices, choices.guesses.get(k)?)))
            .flatten()
            .filter(|category| category != UNSORTED)
            // A guess takes nothing out of what was spent.
            .filter(|category| !choices.uncounted.contains(top(choices, category)))
    }

    /// AI's suggestion, for a shop alone, while its very category is there and counts: unlike
    /// a guess it does not follow a removed one elsewhere.
    fn suggestion(&self, key: &str, group: &Group) -> Option<String> {
        let choices = self.choices;
        let shop = group.kind == MoneyKind::Shop;
        shop.then(|| self.find(key, |k| choices.suggestions.get(k)))
            .flatten()
            .filter(|category| choices.categories.contains(*category))
            .filter(|category| !choices.uncounted.contains(top(choices, category)))
            .cloned()
    }
}

/// What is known of a payee without the user: how it was paid, a brand or a shop's name, else
/// who it is.
fn shipped(choices: &Choices, special: Option<&str>, group: &Group) -> (String, bool) {
    let known = special.or(group.known).and_then(|c| follow(choices, c));
    if let Some(known) = known {
        return (known, true);
    }
    let person = group.kind == MoneyKind::Person;
    let guess = person.then(|| follow(choices, "people")).flatten();
    (guess.unwrap_or_else(|| UNSORTED.to_owned()), false)
}

/// What one payment was for, where the user said nothing: as its payee, where that tells
/// nothing as the payer's note does, and else as AI guessed. `true` where it is the guess.
fn unasked(
    said: &Said<'_>,
    (key, group): (&str, &Group),
    row: &Row<'_>,
    special: Option<&str>,
) -> (String, bool) {
    let choices = said.choices;
    let (category, known) = shipped(choices, special, group);
    if known {
        return (category, false);
    }
    let noted = || {
        let note = row.message.as_deref().filter(|_| row.held.out)?;
        follow(choices, text::noted(note)?)
    };
    if let Some(noted) = noted() {
        return (noted, false);
    }
    match said.guess(key, group) {
        Some(guess) => (guess, true),
        None => (category, false),
    }
}

/// What the way a payment was made says of it, whoever was paid.
fn paid_how(row: &Row<'_>, group: &Group) -> Option<&'static str> {
    // A lender's charges and interest are of the loan.
    if !row.held.out || group.known == Some("loans") {
        return None;
    }
    let by_name = matches!(row.what, What::Upi | What::Card | What::Account);
    if !by_name && row.texts().any(text::is_tax) {
        return Some("other.taxes");
    }
    match row.what {
        What::Cash => Some("other.cash"),
        What::Charge | What::Interest => Some("other.charges"),
        _ => None,
    }
}

/// What sets the row at `i` apart, whoever was paid: a lender or a bill it pays, or how it was
/// paid.
fn set_apart(found: &Found, i: usize, at: &Row<'_>, group: &Group) -> Option<&'static str> {
    if found.loans.contains(&i) {
        Some("loans")
    } else if found.bills.contains(&i) {
        Some("other")
    } else {
        paid_how(at, group)
    }
}

/// The top category of a category.
fn top<'a>(choices: &'a Choices, category: &'a str) -> &'a str {
    choices
        .parents
        .get(category)
        .map_or(category, String::as_str)
}

fn way(row: &Row<'_>, i: usize, found: &Found) -> Way {
    if row.kind == MoneyAccountKind::Loan {
        Way::Loan
    } else if found.other.contains_key(&i) || found.waiting.contains_key(&i) {
        Way::Transfer
    } else if row.receipt() || (row.what == What::EmiMoved && row.card() && !row.held.out) {
        Way::Aside
    } else if row.held.out {
        Way::Out
    } else {
        Way::In
    }
}

/// Money in that undoes spending: printed as a refund, a shop's on a card, or from a shop paid
/// before. A shop never paid that sends money by UPI sends money in. Never from a person.
fn is_refund(row: &Row<'_>, group: &Group, paid_before: bool) -> bool {
    let shop = group.kind == MoneyKind::Shop;
    let on_card = row.card() && matches!(row.what, What::Upi | What::Card);
    group.kind != MoneyKind::Person && (row.refund || shop && (on_card || paid_before))
}

/// Words no person is called by, in what lends money or keeps it.
fn names_a_holder(name: &str) -> bool {
    name.split(|c: char| !c.is_alphanumeric()).any(|word| {
        ["loan", "loans", "lending", "fund", "funds", "deposit"]
            .iter()
            .any(|holder| word.eq_ignore_ascii_case(holder))
    })
}

/// The entry of every payee that some line names.
fn payees(
    lines: &HashMap<i64, Line>,
    grouped: &Grouped,
    said: &Said<'_>,
    apart: &HashMap<&str, Option<&str>>,
) -> HashMap<String, Payee> {
    let used: HashSet<&String> = lines.values().filter_map(|l| l.payee.as_ref()).collect();
    let entry = |(key, group): (&String, &Group)| {
        let chosen = said.category(key);
        let special = apart.get(key.as_str()).copied().flatten();
        let (category, known) = shipped(said.choices, special, group);
        let given = said.name(key);
        let named = group.named || given.is_some();
        let name = given.unwrap_or(&group.read).clone();
        let by_user = chosen.is_some();
        let guess = (!by_user && !known)
            .then(|| said.guess(key, group))
            .flatten();
        let guessed = guess.is_some();
        let category = chosen.or(guess).unwrap_or(category);
        // A lender or a fund has no initials. Someone named as a person, whom the user put
        // there, stays one.
        let held = ["loans", "investments"].contains(&top(said.choices, &category));
        let person = group.kind == MoneyKind::Person
            && by_user
            && !names_a_holder(&name)
            && !names_a_holder(&group.read);
        // A guess changes no face.
        let kind = if held && !person && !guessed {
            MoneyKind::Bank
        } else {
            group.kind
        };
        let payee = Payee {
            name,
            read: group.read.clone(),
            kind,
            placed: by_user || known || guessed,
            guessed,
            suggested: (!by_user && !known && !guessed)
                .then(|| said.suggestion(key, group))
                .flatten(),
            named,
            proven: group.proven.clone(),
            category,
        };
        (key.clone(), payee)
    };
    grouped
        .groups
        .iter()
        .filter(|(key, _)| used.contains(key))
        .map(entry)
        .collect()
}

/// The earlier payment a reversal undoes, found by the reference both carry.
fn undone(rows: &[Row<'_>], ways: &[Way], back: usize) -> Option<usize> {
    let row = &rows[back];
    let printed = row.texts().flat_map(|text| {
        let words = text.split(|c: char| !c.is_ascii_digit());
        words.filter(|word| word.len() >= 12).map(str::to_owned)
    });
    let ours: Vec<String> = references(row).into_iter().chain(printed).collect();
    (0..rows.len()).find(|&i| {
        ways[i] == Way::Out
            && rows[i].held.date <= row.held.date
            && ours.iter().any(|reference| mentions(&rows[i], reference))
    })
}

/// A purchase moved to instalments is paid by the month, so the credit that moves it cancels
/// it: the nearest purchase of that amount on that card in the days before, each used once.
/// A credit no amount fits moved part of the only larger one just before it.
fn moved(rows: &[Row<'_>], ways: &[Way]) -> HashMap<usize, usize> {
    let mut cancelled = HashMap::new();
    let mut used = HashSet::new();
    let credit = |i: &usize| rows[*i].what == What::EmiMoved && ways[*i] == Way::Aside;
    let credits: Vec<usize> = (0..rows.len()).filter(credit).collect();
    let before = |back: usize, within: i64, used: &HashSet<usize>| -> Vec<usize> {
        let row = &rows[back];
        (0..rows.len())
            .filter(|&i| {
                ways[i] == Way::Out
                    && !matches!(rows[i].what, What::Emi | What::Charge | What::Interest)
                    && rows[i].held.account == row.held.account
                    && !used.contains(&i)
                    && row
                        .day
                        .zip(rows[i].day)
                        .is_some_and(|(to, from)| (0..=within).contains(&(to - from)))
            })
            .collect()
    };
    // Every whole purchase first, so that no part of one takes it.
    for &back in &credits {
        let purchase = before(back, MOVED_WITHIN, &used)
            .into_iter()
            .filter(|&i| rows[i].held.amount == rows[back].held.amount)
            .max_by_key(|&i| (rows[i].day, i));
        if let Some(purchase) = purchase {
            used.insert(purchase);
            cancelled.insert(back, purchase);
        }
    }
    for &back in &credits {
        if cancelled.contains_key(&back) {
            continue;
        }
        let mut larger = before(back, PART_WITHIN, &used);
        larger.retain(|&i| rows[i].held.amount > rows[back].held.amount);
        if let [only] = larger.as_slice() {
            used.insert(*only);
            cancelled.insert(back, *only);
        }
    }
    cancelled
}

pub(super) fn lines(
    rows: &[Row<'_>],
    grouped: &Grouped,
    found: &Found,
    choices: &Choices,
) -> Derived {
    let mut said = Said {
        choices,
        took: HashMap::new(),
    };
    for (old, key) in &grouped.joined {
        said.took.entry(key).or_default().push(old);
    }
    let ways: Vec<Way> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| way(r, i, found))
        .collect();
    let mut first_paid: HashMap<&str, &str> = HashMap::new();
    for ((row, key), way) in rows.iter().zip(&grouped.keys).zip(&ways) {
        if *way == Way::Out {
            let first = first_paid.entry(key).or_insert(&row.held.date);
            *first = (*first).min(row.held.date.as_str());
        }
    }

    let mut derived = Derived {
        partly: found.partly,
        ..Derived::default()
    };
    let cancelled = moved(rows, &ways);
    let parts = plans::find(rows, &cancelled);
    let by_id: HashMap<i64, usize> = (0..rows.len()).map(|i| (rows[i].held.id, i)).collect();
    // For each payee, what its payments so far were set apart as; none once they differ.
    let mut apart: HashMap<&str, Option<&str>> = HashMap::new();
    for (i, (row, own_key)) in rows.iter().zip(&grouped.keys).enumerate() {
        let reversal = ways[i] == Way::In && row.what == What::Reversal;
        let undone = reversal.then(|| undone(rows, &ways, i)).flatten();
        let paid = cancelled.get(&i).copied().or(undone);
        let part = parts.get(&i).copied();
        // An instalment is spent as the purchase it pays for.
        let bought = part.and_then(|p| by_id.get(&p.purchase?).copied());
        let key = paid.or(bought).map_or(own_key, |at| &grouped.keys[at]);
        let id = row.held.id;
        let Some(group) = grouped.groups.get(key) else {
            continue;
        };
        let mut way = if paid.is_some() { Way::Refund } else { ways[i] };
        // What the user said is no transfer comes in to savings as it is.
        let kept = !choices.not_transfers.contains(&id) || row.card();
        let before = first_paid
            .get(key.as_str())
            .is_some_and(|d| *d <= row.held.date.as_str());
        if way == Way::In && kept && is_refund(row, group, before) {
            way = Way::Refund;
        }
        // Money back that undoes one payment, and an instalment, go where that one went: by
        // how it was paid, and by its note.
        let at = paid.or(bought).unwrap_or(i);
        let special = set_apart(found, i, &rows[at], group);
        let has_payee = matches!(way, Way::Out | Way::In | Way::Refund);
        if way == Way::Out {
            let one = apart.entry(key).or_insert(special);
            *one = one.filter(|c| Some(*c) == special);
        }
        let spent = matches!(way, Way::Out | Way::Refund);
        let only = spent
            .then(|| follow(choices, choices.transactions.get(&id)?))
            .flatten();
        let only_this = only.is_some();
        let category = spent.then(|| {
            only.or_else(|| {
                let id = paid.or(bought).map(|at| rows[at].held.id)?;
                follow(choices, choices.transactions.get(&id)?)
            })
            .or_else(|| said.category(key))
            .map_or_else(
                || unasked(&said, (key, group), &rows[at], special),
                |chosen| (chosen, false),
            )
        });
        let (category, guessed) = category.map_or((None, false), |c| (Some(c.0), c.1));
        let other = found.other.get(&i).map(|&at| rows[at].held.id);
        derived.lines.insert(
            id,
            Line {
                payee: has_payee.then(|| key.clone()),
                way,
                other: other.filter(|_| way == Way::Transfer),
                category,
                only_this,
                guessed,
                message: row.message.clone(),
                part,
                moved: cancelled.get(&i).map(|&at| rows[at].held.id),
                waiting: found.waiting.get(&i).copied(),
            },
        );
    }

    derived.payees = payees(&derived.lines, grouped, &said, &apart);
    derived.joined = grouped
        .joined
        .iter()
        .filter(|(_, key)| derived.payees.contains_key(key))
        .cloned()
        .collect();
    derived
}
