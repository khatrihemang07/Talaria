//! The order of the transactions, one for each account and the same everywhere. Within a day,
//! what statements printed keeps their order, whichever file came first, and what only a
//! payment app tells of goes in by its time, else last. Accounts are woven together by time
//! where it is known, never out of their own order.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, VecDeque};

use super::Item;
use crate::reader::Row;
use crate::store::Data;

/// Sorts newest first.
pub(super) fn newest_first(data: &Data, items: &mut [Item]) {
    let mut days: BTreeMap<&str, BTreeMap<u64, Vec<&Item>>> = BTreeMap::new();
    for item in items.iter() {
        let day = days.entry(&item.date).or_default();
        day.entry(item.account).or_default().push(item);
    }
    let mut reversed = HashMap::new();
    let mut at: HashMap<u64, usize> = HashMap::new();
    for accounts in days.into_values() {
        let mut queues: Vec<VecDeque<&Item>> = accounts
            .into_values()
            .map(|of| of_account(data, of, &mut reversed))
            .collect();
        // The latest time met so far in each, so that an untimed row stays where it is.
        let mut times: Vec<Option<&str>> = vec![None; queues.len()];
        loop {
            let next = queues
                .iter()
                .enumerate()
                .filter_map(|(i, q)| {
                    let head = q.front()?;
                    Some(((times[i].max(head.time.as_deref()), head.id), i))
                })
                .min();
            let Some(((time, id), from)) = next else {
                break;
            };
            times[from] = time;
            queues[from].pop_front();
            at.insert(id, at.len());
        }
    }
    items.sort_by_cached_key(|i| Reverse(at.get(&i.id).copied()));
}

/// One account's transactions of one day, oldest first.
fn of_account<'a>(
    data: &Data,
    of: Vec<&'a Item>,
    reversed: &mut HashMap<(u64, usize), bool>,
) -> VecDeque<&'a Item> {
    // The rows of each statement section, each with its place in the order of time.
    let mut sections: BTreeMap<(u64, usize), Vec<(i64, &Item)>> = BTreeMap::new();
    let mut apps = Vec::new();
    for item in of {
        let printings = data.transactions.get(&item.id).map(|t| &t.printings);
        let mut stated = printings
            .into_iter()
            .flatten()
            .filter(|p| p.live && !p.app)
            .peekable();
        if stated.peek().is_none() {
            apps.push(item);
            continue;
        }
        for p in stated {
            let section = (p.statement, p.place.0);
            let back = *reversed
                .entry(section)
                .or_insert_with(|| newest_printed_first(data, section));
            let place = i64::try_from(p.place.1).unwrap_or_default();
            let place = if back { -place } else { place };
            sections.entry(section).or_default().push((place, item));
        }
    }
    let mut merged = merge(sections);
    apps.sort_by(|a, b| {
        let key = |i: &'a Item| (i.time.is_none(), &i.time, &i.reference, i.id);
        key(a).cmp(&key(b))
    });
    for app in apps {
        let later = |i: &&Item| app.time.is_some() && i.time > app.time;
        let place = merged.iter().position(later).unwrap_or(merged.len());
        merged.insert(place, app);
    }
    merged.into()
}

/// The sections' rows as one: that with the most, and the others' further rows each after the
/// one it follows there.
fn merge(sections: BTreeMap<(u64, usize), Vec<(i64, &Item)>>) -> Vec<&Item> {
    let mut sections: Vec<_> = sections.into_values().collect();
    for section in &mut sections {
        section.sort_by_key(|row| row.0);
    }
    sections.sort_by_key(|s| Reverse(s.len()));
    let mut merged: Vec<&Item> = Vec::new();
    for section in sections {
        let mut after = 0;
        for (_, item) in section {
            if let Some(at) = merged.iter().position(|i| i.id == item.id) {
                after = at + 1;
            } else {
                merged.insert(after.min(merged.len()), item);
                after += 1;
            }
        }
    }
    merged
}

/// Whether a section prints its newest row first: by its dates, else by which way its balances
/// follow each other.
fn newest_printed_first(data: &Data, (statement, section): (u64, usize)) -> bool {
    let rows: &[Row] = data
        .statements
        .get(&statement)
        .and_then(|s| s.answer.as_ref())
        .and_then(|a| a.statements.get(section))
        .map_or(&[], |s| &s.transactions);
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return false;
    };
    if first.date != last.date {
        return first.date > last.date;
    }
    let follows = |before: &Row, after: &Row| {
        let both = before.balance_paise.zip(after.balance_paise);
        both.is_some_and(|(b, a)| a.abs_diff(b) == after.amount_paise.unsigned_abs())
    };
    rows.get(1)
        .is_some_and(|second| !follows(first, second) && follows(second, first))
}
