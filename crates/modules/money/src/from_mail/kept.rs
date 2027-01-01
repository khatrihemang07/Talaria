//! What is kept of Mail's answers.

use talaria_core::AppError;

use super::answers;
use crate::model::{Looked, Sender, Wanted};
use crate::store::Store;
use crate::types::{MoneyBack, MoneySenderState};

/// The moment, in seconds, from which a sender's mails are wanted.
pub(super) fn since(sender: &Sender, now: i64) -> i64 {
    let months = |n: i64| now - n * 2_630_016;
    match sender.back {
        MoneyBack::New => sender.on_at,
        MoneyBack::Three => months(3),
        MoneyBack::Six => months(6),
        MoneyBack::Twelve => months(12),
        MoneyBack::All => 0,
    }
}

/// One file of a mail has been kept, or is of no use. With its last, the mail is looked at.
/// `day` is the mail's, where the file was fetched.
pub(super) fn had(
    store: &mut Store,
    address: &str,
    id: &str,
    new: bool,
    day: Option<String>,
) -> Result<(), AppError> {
    let Some(mut mail) = store.data.wanted.get(id).cloned() else {
        return Ok(());
    };
    if !mail.files.is_empty() {
        mail.files.remove(0);
    }
    if mail.files.is_empty() {
        store.remove_wanted(id)?;
        store.put_looked(Looked {
            id: id.into(),
            sender: address.into(),
        })?;
    } else {
        store.put_wanted(mail)?;
    }
    if (new || day.is_some())
        && let Some(mut sender) = store.data.senders.get(address).cloned()
    {
        if new {
            sender.fetched = sender.fetched.saturating_add(1);
            sender.brought = sender.brought.saturating_add(1);
        }
        sender.latest = sender.latest.max(day);
        store.put_sender(sender)?;
    }
    Ok(())
}

/// Keeps what Mail listed; how many of them were not known before. A shorter time chosen
/// while they were listed leaves the older ones out.
pub(super) fn keep_mails(
    store: &mut Store,
    address: &str,
    mails: Vec<answers::Mail>,
    passed: Vec<String>,
    now: i64,
) -> Result<usize, AppError> {
    let sender = store.data.senders.get(address);
    let Some(from) = sender.map(|s| since(s, now)) else {
        return Ok(0);
    };
    let known = |store: &Store, id: &str| {
        store.data.looked.contains_key(id) || store.data.wanted.contains_key(id)
    };
    let mut new = 0;
    for mail in mails {
        if known(store, &mail.id) || mail.at < from {
            continue;
        }
        new += 1;
        if mail.files.is_empty() {
            store.put_looked(Looked {
                id: mail.id,
                sender: address.into(),
            })?;
        } else {
            store.put_wanted(Wanted {
                id: mail.id,
                sender: address.into(),
                at: mail.at,
                files: mail.files,
            })?;
        }
    }
    // Those that can never be offered are not read again.
    for id in passed {
        if !known(store, &id) {
            new += 1;
            store.put_looked(Looked {
                id,
                sender: address.into(),
            })?;
        }
    }
    Ok(new)
}

/// What a search found, beside what was decided before. One that ran out of time did not see
/// all the mail, so a sender it did not find is not removed.
pub(super) fn keep_senders(
    store: &mut Store,
    found: Vec<answers::Sender>,
    late: bool,
) -> Result<(), AppError> {
    let undecided: Vec<String> = store
        .data
        .senders
        .values()
        .filter(|s| !late && s.state == MoneySenderState::New)
        .filter(|s| !found.iter().any(|f| f.address == s.address))
        .map(|s| s.address.clone())
        .collect();
    for address in undecided {
        store.remove_sender(&address)?;
    }
    for f in found {
        let before = store.data.senders.get(&f.address).cloned();
        store.put_sender(as_found(before, f))?;
    }
    Ok(())
}

/// What a look at the latest mails found: only addresses not known are added, and nothing known
/// is changed or removed. One that has sent no file is left until it does, or until all senders
/// are searched for.
pub(super) fn keep_newcomers(
    store: &mut Store,
    found: Vec<answers::Sender>,
) -> Result<(), AppError> {
    for f in found {
        if store.data.senders.contains_key(&f.address) || f.without_file >= f.mails {
            continue;
        }
        let mut sender = as_found(None, f);
        sender.arrived = true;
        store.put_sender(sender)?;
    }
    Ok(())
}

/// A sender as a search found it, with what was decided before.
fn as_found(before: Option<Sender>, f: answers::Sender) -> Sender {
    let mut sender = before.unwrap_or_else(|| Sender {
        address: f.address,
        name: String::new(),
        mails: 0,
        without_file: 0,
        from: None,
        to: None,
        subject: String::new(),
        state: MoneySenderState::New,
        back: MoneyBack::Twelve,
        on_at: 0,
        fetched: 0,
        brought: 0,
        arrived: false,
        latest: None,
    });
    sender.name = f.name;
    sender.mails = f.mails;
    sender.without_file = f.without_file;
    sender.from = f.from;
    sender.to = f.to;
    sender.subject = f.subject;
    sender
}
