//! A stand-in for working out payees, until `derive` does it: the payee is the printed text,
//! trimmed, nothing is a transfer and everything is unsorted, except what the user said.

use std::collections::HashMap;

use crate::derive::{Choices, Derived, Held, Line, Own, Payee, Way};
use crate::types::{MoneyAccountKind, MoneyKind};

pub(crate) fn derive(held: &[Held], own: &[Own], choices: &Choices) -> Derived {
    let mut derived = Derived::default();
    let chosen = |id: &String| {
        let mut id = id;
        for _ in 0..choices.moved.len() {
            match choices.moved.get(id) {
                Some(next) if !choices.categories.contains(id) => id = next,
                _ => break,
            }
        }
        if choices.categories.contains(id) {
            id.clone()
        } else {
            "unsorted".into()
        }
    };
    let loans: HashMap<i64, bool> = own
        .iter()
        .map(|a| (a.id, a.kind == MoneyAccountKind::Loan))
        .collect();
    for h in held {
        let loan = loans.get(&h.account).copied().unwrap_or_default();
        let way = match (loan, h.out) {
            (true, _) => Way::Loan,
            (false, true) => Way::Out,
            (false, false) => Way::In,
        };
        let read = h
            .full_name
            .clone()
            .unwrap_or_else(|| h.printed.first().cloned().unwrap_or_default())
            .trim()
            .to_string();
        let key = (!loan).then(|| read.to_lowercase());
        let mut category = None;
        let mut only_this = false;
        if let Some(key) = &key {
            let payee = derived.payees.entry(key.clone()).or_insert_with(|| {
                let placed = choices.payees.get(key);
                Payee {
                    name: choices.names.get(key).unwrap_or(&read).clone(),
                    read: read.clone(),
                    kind: MoneyKind::Shop,
                    category: placed.map_or_else(|| "unsorted".into(), &chosen),
                    placed: placed.is_some(),
                }
            });
            if way == Way::Out {
                let own = choices.transactions.get(&h.id);
                only_this = own.is_some();
                category = Some(own.map_or_else(|| payee.category.clone(), &chosen));
            }
        }
        derived.lines.insert(
            h.id,
            Line {
                payee: key,
                way,
                other: None,
                category,
                only_this,
                message: None,
            },
        );
    }
    derived
}
