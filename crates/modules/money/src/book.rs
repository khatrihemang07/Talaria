//! What is worked out from what is held: payees and categories, months, coverage and what
//! repeats. Kept in memory only, and worked out again after any change.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sha2::{Digest, Sha256};

use crate::derive::{Choices, Held, Line, Own, Payee, Readings, Way};
use crate::ids::{Id, Key};
use crate::mask::mask;
use crate::model::{State, covered};
use crate::store::Data;
use crate::text::{date_of, day_of, days, hex, month_number, total};
use crate::types::{
    MoneyAccountKind, MoneyCategory, MoneyColour, MoneyDayBalance, MoneyFace, MoneyIcon,
    MoneyInstalment, MoneyKind, MoneyMonthState, MoneyRow, MoneyWay,
};
use crate::{derive, monthly};

pub(crate) mod balances;
mod bills;
pub(crate) mod groups;
mod months;
mod order;
mod payments;
mod running;
mod series;

use balances::Balances;
use groups::Group;

pub(crate) const UNSORTED: &str = "unsorted";
/// ₹200: at most this, out, to a payee nobody placed, is small.
const SMALL: i64 = 20_000;

pub(crate) struct Item {
    pub id: u64,
    pub account: u64,
    pub date: String,
    pub time: Option<String>,
    pub out: bool,
    pub amount: i64,
    pub reference: Option<String>,
    /// Each different text, fullest first, with the statement it is from.
    pub printed: Vec<(u64, String)>,
    pub month: i32,
    pub line: Line,
    /// What the account held or owed right after it.
    pub balance: Option<MoneyDayBalance>,
    /// Printed in the shape of a reversal, on a savings account.
    pub reversal: bool,
}

impl Item {
    /// The receiving side of a transfer whose paying side is shown.
    pub fn hidden(&self) -> bool {
        self.line.way == Way::Transfer && !self.out && self.line.other.is_some()
    }

    /// What it adds to what was paid to its payee or in its category.
    pub fn net(&self) -> i64 {
        match self.line.way {
            Way::Out => self.amount,
            Way::Refund => -self.amount,
            _ => 0,
        }
    }
}

pub(crate) struct Account {
    pub id: u64,
    pub name: String,
    pub kind: MoneyAccountKind,
    pub ending: Option<String>,
    /// Days covered, first and last, in order and apart.
    pub covered: Vec<(i64, i64)>,
}

#[derive(Default)]
pub(crate) struct Sums {
    /// Net amount and number of payments by category.
    pub categories: HashMap<String, (i64, u32)>,
    pub money_in: i64,
    pub transactions: u32,
}

pub(crate) struct Book {
    /// Newest first.
    pub items: Vec<Item>,
    at: HashMap<u64, usize>,
    /// The places of a transfer's receiving sides, by the side that paid. It may have several.
    receiving: HashMap<u64, Vec<usize>>,
    pub payees: HashMap<String, Payee>,
    /// What a payee is called outside: its key can hold account numbers.
    handles: HashMap<String, String>,
    /// Keys that now belong to another payee, to that payee's.
    pub joined: HashMap<String, String>,
    pub accounts: Vec<Account>,
    pub groups: Vec<Group>,
    pub categories: Vec<MoneyCategory>,
    pub months: BTreeMap<i32, Sums>,
    states: BTreeMap<i32, MoneyMonthState>,
    pub monthly: HashMap<String, monthly::Seen>,
    pub balances: Balances,
}

fn receiving(items: &[Item]) -> HashMap<u64, Vec<usize>> {
    let mut all: HashMap<u64, Vec<usize>> = HashMap::new();
    for (place, item) in items.iter().enumerate().filter(|(_, i)| i.hidden()) {
        if let Some(payer) = item.line.other.and_then(|o| u64::try_from(o).ok()) {
            all.entry(payer).or_default().push(place);
        }
    }
    all
}

pub(crate) fn handle(key: &str) -> String {
    let hash = Sha256::digest(key.as_bytes());
    format!("p{}", hex(&hash[..8]))
}

/// The name a payment app has for a payment: its text without "Paid to".
fn app_name(text: &str) -> String {
    [
        "Paid to ",
        "Received from ",
        "Payment to ",
        "Money sent to ",
    ]
    .iter()
    .find_map(|p| text.strip_prefix(p))
    .unwrap_or(text)
    .trim()
    .to_string()
}

fn held(data: &Data) -> (Vec<Held>, Vec<Item>) {
    let mut all = Vec::new();
    let mut items = Vec::new();
    for t in data.transactions.values() {
        let mut live: Vec<_> = t.printings.iter().filter(|p| p.live).collect();
        // What statements printed comes first, whichever file came first.
        live.sort_by_key(|p| p.app);
        let Some(first) = live.first() else {
            continue;
        };
        let mut printed: Vec<(u64, String)> = Vec::new();
        // A payment app's text names who was paid, and is read for nothing else.
        let mut read: Vec<&str> = Vec::new();
        for p in &live {
            if !printed.iter().any(|seen| seen.1 == p.text) {
                printed.push((p.statement, p.text.clone()));
                if !p.app {
                    read.push(&p.text);
                }
            }
        }
        printed.sort_by_key(|p| std::cmp::Reverse(p.1.chars().count()));
        read.sort_by_key(|text| std::cmp::Reverse(text.chars().count()));
        let reference = live.iter().find_map(|p| p.reference.clone());
        let full_name = live.iter().find(|p| p.app).map(|p| app_name(&p.text));
        all.push(Held {
            id: i64::try_from(t.id).unwrap_or_default(),
            account: i64::try_from(t.account).unwrap_or_default(),
            date: first.date.clone(),
            out: t.out,
            amount: t.amount,
            reference: reference.clone(),
            printed: read.into_iter().map(str::to_owned).collect(),
            full_name,
        });
        items.push(Item {
            id: t.id,
            account: t.account,
            month: month_number(&first.date).unwrap_or_default(),
            date: first.date.clone(),
            time: live.iter().find_map(|p| p.time.clone()),
            out: t.out,
            amount: t.amount,
            reference,
            printed,
            line: Line {
                payee: None,
                way: Way::Aside,
                other: None,
                category: None,
                only_this: false,
                guessed: false,
                message: None,
                part: None,
                moved: None,
                waiting: None,
            },
            balance: None,
            reversal: false,
        });
    }
    (all, items)
}

/// The balance printed right after a transaction. Card bills print none for each payment, so
/// theirs is worked out with the rest.
fn after(data: &Data, id: u64, kind: MoneyAccountKind) -> Option<MoneyDayBalance> {
    if kind == MoneyAccountKind::Card {
        return None;
    }
    let printings = &data.transactions.get(&id)?.printings;
    let balance = printings
        .iter()
        .filter(|p| p.live)
        .find_map(|p| p.balance)?;
    // A loan's is what is owed, printed with either sign.
    let owed = kind == MoneyAccountKind::Loan;
    Some(MoneyDayBalance {
        amount: if owed {
            balance.saturating_abs()
        } else {
            balance
        },
        owed,
        worked_out: false,
    })
}

fn choices(data: &Data) -> Choices {
    let mut choices = Choices {
        categories: data.categories.keys().cloned().collect(),
        ..Choices::default()
    };
    choices.categories.insert(UNSORTED.into());
    for category in data.categories.values() {
        if let Some(parent) = data.parent_of(category) {
            choices
                .parents
                .insert(category.id.clone(), parent.id.clone());
        }
    }
    let uncounted = data.categories.values().filter(|c| !c.counts);
    choices.uncounted = uncounted.map(|c| c.id.clone()).collect();
    for guess in data.guesses.values() {
        if let Some(category) = &guess.category {
            choices
                .guesses
                .insert(guess.payee.clone(), category.clone());
        }
        if let Some(category) = &guess.suggested {
            choices
                .suggestions
                .insert(guess.payee.clone(), category.clone());
        }
    }
    for (key, value) in &data.choices {
        let number = |n: u64| i64::try_from(n).ok();
        match Key::read(key) {
            Some(Key::Transaction(n)) => {
                if let Some(n) = number(n) {
                    choices.transactions.insert(n, value.clone());
                }
            }
            Some(Key::Payee(id)) => drop(choices.payees.insert(id.into(), value.clone())),
            Some(Key::Name(id)) => drop(choices.names.insert(id.into(), value.clone())),
            Some(Key::Apart(n)) => choices.not_transfers.extend(number(n)),
            Some(Key::Moved(id)) => drop(choices.moved.insert(id.into(), value.clone())),
            Some(Key::Note(_) | Key::Account(_) | Key::Group(_)) | None => {}
        }
    }
    choices
}

/// Accounts with a counted file, and the days their statements cover: a payment app's export
/// covers none, as it may not have every payment.
fn accounts(data: &Data) -> Vec<Account> {
    let mut covered_days: BTreeMap<u64, Vec<(i64, i64)>> = BTreeMap::new();
    for s in data
        .statements
        .values()
        .filter(|s| s.state == State::Counted)
    {
        let sections = s.answer.iter().flat_map(|a| &a.statements);
        for (section, account) in sections.zip(&s.accounts) {
            let Some(account) = account else { continue };
            let spans = covered_days.entry(*account).or_default();
            let (from, to) = covered(section);
            if !s.payments()
                && let (Some(from), Some(to)) = (from.and_then(days), to.and_then(days))
            {
                spans.push((from, to));
            }
        }
    }
    covered_days
        .into_iter()
        .filter_map(|(id, mut spans)| {
            let account = data.accounts.get(&id)?;
            spans.sort_unstable();
            let mut merged: Vec<(i64, i64)> = Vec::new();
            for (from, to) in spans {
                match merged.last_mut() {
                    Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                    _ => merged.push((from, to)),
                }
            }
            let digits = account.digits.first().map(|d| {
                let start = d.len().saturating_sub(4);
                d[start..].to_string()
            });
            Some(Account {
                id,
                name: mask(data.account_name(account), None),
                kind: account.kind,
                ending: digits,
                covered: merged,
            })
        })
        .collect()
}

fn categories(data: &Data) -> Vec<MoneyCategory> {
    let mut all: Vec<MoneyCategory> = data
        .ordered_categories()
        .into_iter()
        .map(|c| {
            let parent = data.parent_of(c);
            MoneyCategory {
                id: c.id.clone(),
                name: c.name.clone(),
                colour: c.colour,
                icon: c.icon,
                counts: parent.map_or(c.counts, |p| p.counts),
                parent: parent.map(|p| p.id.clone()),
            }
        })
        .collect();
    all.push(MoneyCategory {
        id: UNSORTED.into(),
        name: "Not sorted".into(),
        colour: MoneyColour::Grey,
        icon: MoneyIcon::Question,
        counts: true,
        parent: None,
    });
    all
}

impl Book {
    pub fn new(data: &Data, readings: &mut Readings) -> Self {
        let (held, mut items) = held(data);
        let accounts = accounts(data);
        let own: Vec<Own> = data
            .accounts
            .values()
            .filter(|a| a.live)
            .map(|a| Own {
                id: i64::try_from(a.id).unwrap_or_default(),
                issuer: a.issuer.clone(),
                kind: a.kind,
                digits: a.digits.clone(),
                covered: accounts
                    .iter()
                    .find(|held| held.id == a.id)
                    .map(|held| held.covered.clone())
                    .unwrap_or_default(),
            })
            .collect();
        // The one call to working out payees.
        let derived = derive::derive_keeping(&held, &own, &choices(data), readings);
        for item in &mut items {
            let id = i64::try_from(item.id).unwrap_or_default();
            if let Some(line) = derived.lines.get(&id) {
                item.line = line.clone();
            }
            item.reversal = derived.reversals.contains(&id);
            item.balance = data
                .accounts
                .get(&item.account)
                .and_then(|a| after(data, item.id, a.kind));
        }
        order::newest_first(data, &mut items);
        let at = items.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        let receiving = receiving(&items);
        let mut handles: HashMap<String, String> = derived
            .payees
            .keys()
            .map(|k| (handle(k), k.clone()))
            .collect();
        for (old, new) in &derived.joined {
            handles.insert(handle(old), new.clone());
        }
        let mut months: BTreeMap<i32, Sums> = BTreeMap::new();
        for item in items.iter().filter(|i| !i.hidden()) {
            let sums = months.entry(item.month).or_default();
            sums.transactions += 1;
            if item.line.way == Way::In {
                sums.money_in = sums.money_in.saturating_add(item.amount);
            }
            if let Some(category) = &item.line.category {
                let entry = sums.categories.entry(category.clone()).or_default();
                entry.0 = entry.0.saturating_add(item.net());
                entry.1 += u32::from(item.line.way == Way::Out);
            }
        }
        let mut book = Self {
            at,
            receiving,
            payees: derived.payees,
            handles,
            joined: derived.joined,
            groups: groups::find(data, accounts.iter().map(|a| a.id)),
            accounts,
            categories: categories(data),
            months,
            states: BTreeMap::new(),
            monthly: HashMap::new(),
            balances: Balances::default(),
            items,
        };
        book.work_out_balances(data);
        book.states = book.month_states();
        book.monthly = monthly::find(&book);
        book
    }

    /// What was held and owed, and on each transaction the balance after it.
    fn work_out_balances(&mut self, data: &Data) {
        let (balances, after) = Balances::new(data, self);
        self.balances = balances;
        for item in &mut self.items {
            item.balance = after.get(&item.id).cloned();
        }
    }

    pub fn item(&self, id: u64) -> Option<&Item> {
        self.at.get(&id).map(|i| &self.items[*i])
    }

    /// The key of a payee named from outside.
    pub fn key_of(&self, handle: &str) -> Option<&str> {
        self.handles
            .get(handle)
            .map(String::as_str)
            .filter(|k| self.payees.contains_key(*k))
    }

    /// The receiving sides of a transfer's paying side.
    pub fn received(&self, id: u64) -> impl Iterator<Item = &Item> {
        let places = self.receiving.get(&id).into_iter().flatten();
        places.map(|&at| &self.items[at])
    }

    /// The receiving sides of a payment that are on cards.
    pub fn cards_paid(&self, item: &Item) -> Vec<&Item> {
        let card = |id| {
            self.account(id)
                .is_some_and(|a| a.kind == MoneyAccountKind::Card)
        };
        self.received(item.id)
            .filter(|side| card(side.account))
            .collect()
    }

    /// What a payment towards cards is called; None where it is no such thing.
    fn card_bill(&self, item: &Item) -> Option<String> {
        if !item.out || item.line.way != Way::Transfer {
            return None;
        }
        let cards: BTreeSet<u64> = self.cards_paid(item).iter().map(|c| c.account).collect();
        match cards.first() {
            Some(&only) if cards.len() == 1 => Some(format!("{} bill", self.account_name(only))),
            Some(_) => Some(format!("Card bills, {} cards", cards.len())),
            None => item.line.waiting.map(|_| "Card bills".into()),
        }
    }

    pub fn account(&self, id: u64) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// The accounts that an account's or a group's id stands for.
    pub fn accounts_of(&self, id: &str) -> Option<Vec<u64>> {
        match Id::account(id) {
            Some(n) => self.account(n).map(|a| vec![a.id]),
            None => self
                .groups
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.accounts.clone()),
        }
    }

    pub fn group_of(&self, account: u64) -> Option<&Group> {
        self.groups.iter().find(|g| g.accounts.contains(&account))
    }

    pub fn account_name(&self, id: u64) -> String {
        self.account(id)
            .map_or_else(String::new, |a| a.name.clone())
    }

    pub fn category(&self, id: &str) -> Option<&MoneyCategory> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn counts(&self, category: &str) -> bool {
        self.category(category).is_none_or(|c| c.counts)
    }

    pub fn spent(&self, month: i32) -> i64 {
        self.months.get(&month).map_or(0, |s| {
            total(
                s.categories
                    .iter()
                    .filter(|(c, _)| self.counts(c))
                    .map(|(_, v)| v.0),
            )
        })
    }

    /// The top category of `id`: itself, unless it is a subcategory.
    pub fn top_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.category(id)
            .and_then(|c| c.parent.as_deref())
            .unwrap_or(id)
    }

    /// Whether what is placed on `id` is in `category`: its own, or a subcategory's.
    pub fn is_in(&self, id: &str, category: &str) -> bool {
        id == category || self.top_of(id) == category
    }

    /// Net amount and number of payments in `category` among `sums`, subcategories included.
    pub fn sum_of<'s>(
        &self,
        sums: impl IntoIterator<Item = (&'s str, (i64, u32))>,
        category: &str,
    ) -> (i64, u32) {
        sums.into_iter()
            .filter(|(id, _)| self.is_in(id, category))
            .fold((0, 0), |a, (_, s)| (a.0.saturating_add(s.0), a.1 + s.1))
    }

    pub fn of_category(&self, month: i32, category: &str) -> (i64, u32) {
        let sums = self.months.get(&month).into_iter();
        let all = sums.flat_map(|s| s.categories.iter().map(|(c, v)| (c.as_str(), *v)));
        self.sum_of(all, category)
    }

    /// The first and last month with anything in them, held or covered.
    pub fn range(&self) -> Option<(i32, i32)> {
        let spans = self.accounts.iter().flat_map(|a| &a.covered);
        let month = |day: i64| month_number(&date_of(day));
        let covered = spans.flat_map(|(a, b)| [month(*a), month(*b)]).flatten();
        let all: Vec<i32> = self.months.keys().copied().chain(covered).collect();
        Some((*all.iter().min()?, *all.iter().max()?))
    }

    // ---------- as rows ----------

    pub fn payee_face(&self, key: &str) -> MoneyFace {
        let payee = self.payees.get(key);
        MoneyFace {
            id: Some(handle(key)),
            name: payee.map_or_else(String::new, |p| mask(&p.name, None)),
            kind: payee.map_or(MoneyKind::Shop, |p| p.kind),
        }
    }

    pub fn face(&self, item: &Item) -> MoneyFace {
        if let Some(key) = &item.line.payee {
            return self.payee_face(key);
        }
        let own = self.account_name(item.account);
        let other = item
            .line
            .other
            .and_then(|id| self.item(u64::try_from(id).ok()?))
            .map(|o| o.account);
        let name = self.card_bill(item).unwrap_or_else(|| match other {
            _ if item.line.way == Way::Loan => own,
            Some(id) if item.out => format!("To {}", self.account_name(id)),
            Some(id) => format!("From {}", self.account_name(id)),
            None if item.out => "Transfer out".into(),
            None => "Transfer in".into(),
        });
        MoneyFace {
            id: None,
            name,
            kind: MoneyKind::Bank,
        }
    }

    pub fn way(item: &Item) -> MoneyWay {
        match item.line.way {
            Way::Out => MoneyWay::Out,
            Way::In => MoneyWay::In,
            Way::Refund => MoneyWay::Refund,
            Way::Transfer | Way::Aside => MoneyWay::Transfer,
            Way::Loan => MoneyWay::Loan,
        }
    }

    pub fn small(&self, item: &Item) -> bool {
        item.line.way == Way::Out
            && item.amount <= SMALL
            && item
                .line
                .payee
                .as_ref()
                .is_some_and(|k| self.payees.get(k).is_some_and(|p| !p.placed))
    }

    pub fn row(&self, item: &Item, noted: &HashSet<u64>) -> MoneyRow {
        let repeats = item.line.way == Way::Out && item.line.part.is_none();
        MoneyRow {
            id: Id::Transaction(item.id).to_string(),
            date: item.date.clone(),
            face: self.face(item),
            way: Self::way(item),
            amount: item.amount,
            category: item.line.category.clone(),
            guessed: item.line.guessed,
            account: self.account_name(item.account),
            account_id: Id::Account(item.account).to_string(),
            balance: item.balance.clone(),
            small: self.small(item),
            monthly: repeats
                && item
                    .line
                    .payee
                    .as_ref()
                    .is_some_and(|k| self.monthly.contains_key(k)),
            note: noted.contains(&item.id),
            instalment: item.line.part.map(|p| MoneyInstalment {
                number: p.number,
                of: p.of,
            }),
            waiting: item.line.waiting,
        }
    }

    /// The purchase and the instalments of the plan an item is in, in order.
    pub fn plan(&self, item: &Item) -> Option<(Option<&Item>, Vec<&Item>)> {
        let parts = || self.items.iter().filter_map(|i| Some((i, i.line.part?)));
        // The credit that moved a purchase is of its plan too.
        let id = item.line.moved.or_else(|| i64::try_from(item.id).ok())?;
        let part = item
            .line
            .part
            .or_else(|| parts().map(|p| p.1).find(|p| p.purchase == Some(id)))?;
        let mut all: Vec<_> = parts().filter(|p| p.1.plan == part.plan).collect();
        all.sort_by_key(|p| p.1.number);
        let purchase = part
            .purchase
            .and_then(|n| self.item(u64::try_from(n).ok()?));
        Some((purchase, all.into_iter().map(|p| p.0).collect()))
    }

    /// The day of the month of an item.
    pub fn day(item: &Item) -> u32 {
        day_of(&item.date)
    }
}

/// The transactions the user wrote a note on.
pub(crate) fn noted(data: &Data) -> HashSet<u64> {
    data.choices
        .keys()
        .filter_map(|k| match Key::read(k) {
            Some(Key::Note(n)) => Some(n),
            _ => None,
        })
        .collect()
}
