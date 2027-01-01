//! Accounts of one bank and kind, which are looked at together. They make themselves: nothing
//! about a group is held but the name the user gave it.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::ids::{Id, Key};
use crate::store::Data;
use crate::text::hex;
use crate::types::{MoneyAccountKind, MoneyGroupName};

pub(crate) struct Group {
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
    /// By their names.
    pub accounts: Vec<u64>,
}

impl Group {
    /// As it crosses the API.
    pub fn said(&self) -> MoneyGroupName {
        MoneyGroupName {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            accounts: self
                .accounts
                .iter()
                .map(|&id| Id::Account(id).to_string())
                .collect(),
        }
    }
}

/// Words a bank's name ends with that say nothing beside "Accounts" or "Credit Cards".
const ENDINGS: &[&str] = &["bank", "limited", "ltd", "ltd.", "card", "cards"];

/// Made from what the group is of, so that it stays over restarts and renames. No account's id
/// begins with its letter.
fn id_of(issuer: &str, kind: MoneyAccountKind) -> String {
    let hash = Sha256::digest(format!("{}\n{issuer}", kind as u8).as_bytes());
    format!("g{}", hex(&hash[..8]))
}

/// The issuer without what says nothing of which bank it is: "Harbour" for
/// "Harbour Bank (India) Ltd". Spellings that come to the same are one bank.
fn plain(issuer: &str) -> String {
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
    words.join(" ")
}

/// Such as "Harbour Credit Cards".
fn default_name(issuer: &str, kind: MoneyAccountKind) -> String {
    let what = match kind {
        MoneyAccountKind::Bank => "Accounts",
        MoneyAccountKind::Card => "Credit Cards",
        MoneyAccountKind::Loan => "Loans",
    };
    format!("{} {what}", plain(issuer))
}

/// No two groups have one name. The user can name one before another forms that would call
/// itself the same: that one is numbered.
fn tell_apart(data: &Data, all: &mut [Group]) {
    let named = |g: &Group| data.choice(Key::Group(&g.id)).is_some();
    let mut taken: Vec<String> = all
        .iter()
        .filter(|g| named(g))
        .map(|g| g.name.to_lowercase())
        .collect();
    for group in all.iter_mut().filter(|g| !named(g)) {
        let name = group.name.clone();
        let mut nth = 1;
        while taken.contains(&group.name.to_lowercase()) {
            nth += 1;
            group.name = format!("{name} {nth}");
        }
        taken.push(group.name.to_lowercase());
    }
}

/// The groups among `accounts`: two or more that are live, of one issuer and kind. Banks come
/// first, then cards, then loans, each by name.
pub(crate) fn find(data: &Data, accounts: impl Iterator<Item = u64>) -> Vec<Group> {
    let mut alike: BTreeMap<(u8, String), Vec<u64>> = BTreeMap::new();
    for account in accounts.filter_map(|id| data.accounts.get(&id)) {
        let issuer = plain(&account.issuer).to_lowercase();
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
            let name = data
                .choice(Key::Group(&id))
                .map_or_else(|| default_name(&first.issuer, first.kind), str::to_string);
            Some(Group {
                id,
                name,
                kind: first.kind,
                accounts: ids,
            })
        })
        .collect();
    tell_apart(data, &mut all);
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
