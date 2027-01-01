//! Accounts of one bank and kind, which are looked at together. They make themselves: nothing
//! about a group is held but the name the user gave it.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::ids::Key;
use crate::store::Data;
use crate::text::hex;
use crate::types::MoneyAccountKind;

pub(crate) struct Group {
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
    /// By their names.
    pub accounts: Vec<u64>,
}

/// Words a bank's name ends with that say nothing beside "Accounts" or "Credit Cards".
const ENDINGS: &[&str] = &["bank", "limited", "ltd", "ltd.", "card", "cards"];

/// Made from what the group is of, so that it stays over restarts and renames. No account's id
/// begins with its letter.
fn id_of(issuer: &str, kind: MoneyAccountKind) -> String {
    let hash = Sha256::digest(format!("{}\n{issuer}", kind as u8).as_bytes());
    format!("g{}", hex(&hash[..8]))
}

/// Such as "Harbour Credit Cards" for "Harbour Bank (India) Ltd".
fn default_name(issuer: &str, kind: MoneyAccountKind) -> String {
    let outside = match (issuer.find('('), issuer.rfind(')')) {
        (Some(open), Some(close)) if open < close => {
            format!("{} {}", &issuer[..open], &issuer[close + 1..])
        }
        _ => issuer.to_string(),
    };
    let mut words: Vec<&str> = outside.split_whitespace().collect();
    while words.len() > 1
        && words
            .last()
            .is_some_and(|w| ENDINGS.contains(&w.to_lowercase().as_str()))
    {
        words.pop();
    }
    let what = match kind {
        MoneyAccountKind::Bank => "Accounts",
        MoneyAccountKind::Card => "Credit Cards",
        MoneyAccountKind::Loan => "Loans",
    };
    format!("{} {what}", words.join(" "))
}

/// The groups among `accounts`: two or more that are live, of one issuer and kind. Banks come
/// first, then cards, then loans, each by name.
pub(crate) fn find(data: &Data, accounts: impl Iterator<Item = u64>) -> Vec<Group> {
    let mut alike: BTreeMap<(u8, String), Vec<u64>> = BTreeMap::new();
    for account in accounts.filter_map(|id| data.accounts.get(&id)) {
        let issuer = account.issuer.trim().to_lowercase();
        if account.live && !issuer.is_empty() {
            let of = (account.kind as u8, issuer);
            alike.entry(of).or_default().push(account.id);
        }
    }
    let mut all: Vec<Group> = alike
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .filter_map(|((_, issuer), mut ids)| {
            ids.sort_by_key(|id| {
                let account = data.accounts.get(id);
                (account.map(|a| data.account_name(a).to_string()), *id)
            });
            let first = data.accounts.get(ids.iter().min()?)?;
            let id = id_of(&issuer, first.kind);
            let name = data.choice(Key::Group(&id)).map_or_else(
                || default_name(first.issuer.trim(), first.kind),
                str::to_string,
            );
            Some(Group {
                id,
                name,
                kind: first.kind,
                accounts: ids,
            })
        })
        .collect();
    all.sort_by(|a, b| (a.kind as u8, &a.name).cmp(&(b.kind as u8, &b.name)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_name_drops_what_says_nothing() {
        let card = MoneyAccountKind::Card;
        let bank = MoneyAccountKind::Bank;
        assert_eq!(default_name("Harbour", card), "Harbour Credit Cards");
        assert_eq!(
            default_name("Harbour Bank Ltd", card),
            "Harbour Credit Cards"
        );
        assert_eq!(default_name("Cedar (North) Bank", bank), "Cedar Accounts");
        assert_eq!(
            default_name("Bank of India", bank),
            "Bank of India Accounts"
        );
        assert_eq!(
            default_name("Harbour", MoneyAccountKind::Loan),
            "Harbour Loans"
        );
    }
}
