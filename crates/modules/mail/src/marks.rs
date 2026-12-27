//! Changes of the mailbox made for many conversations at once: shown here now, and lined up for
//! Gmail. A change that was never sent is taken out again by its opposite.

use rusqlite::Connection;

use crate::run::wall;
use crate::store::{self, Entry, Kind, Payload, Phase};

pub(crate) const INBOX: &str = "INBOX";
pub(crate) const UNREAD: &str = "UNREAD";
pub(crate) const STARRED: &str = "STARRED";
pub(crate) const TRASH: &str = "TRASH";

/// The label an entry sets on one mail, or on a conversation for `archive` and `to_inbox`.
pub(crate) fn label_of(entry: &Entry) -> Option<(&'static str, bool)> {
    Some(match entry.kind {
        Kind::Star => (STARRED, entry.payload.on),
        Kind::Unread => (UNREAD, entry.payload.on),
        Kind::Read => (UNREAD, false),
        Kind::Inbox => (INBOX, entry.payload.on),
        Kind::Archive => (INBOX, false),
        Kind::ToInbox => (INBOX, true),
        _ => return None,
    })
}

fn kind_of(label: &str) -> Kind {
    match label {
        STARRED => Kind::Star,
        UNREAD => Kind::Unread,
        _ => Kind::Inbox,
    }
}

fn untried(entry: &Entry) -> bool {
    entry.tries == 0 && entry.state == Phase::Queued
}

/// Puts a label on a mail of a conversation, or takes it off. The mail need not be held: one just
/// restored is not yet.
pub(crate) fn set(
    db: &Connection,
    mail: &str,
    thread: &str,
    label: &str,
    on: bool,
    about: &str,
) -> rusqlite::Result<()> {
    // A mail of the user's that Gmail does not have yet.
    if mail.starts_with("local-") {
        return Ok(());
    }
    let letter = store::one(db, mail)?;
    let held = letter.as_ref().is_some_and(|l| l.has(label) == on);
    if let Some(mut letter) = letter {
        letter.labels.retain(|l| l != label);
        if on {
            letter.labels.push(label.into());
        }
        store::set_labels(db, &letter)?;
    }
    let opposite = store::outbox(db)?
        .into_iter()
        .find(|e| e.target == mail && label_of(e) == Some((label, !on)) && untried(e));
    if let Some(entry) = opposite {
        // Never made there, so there is nothing to take back.
        return store::remove(db, entry.id);
    }
    if held {
        return Ok(());
    }
    let payload = Payload {
        about: about.into(),
        thread: thread.into(),
        on,
        quiet: true,
        ..Payload::default()
    };
    store::queue(db, kind_of(label), mail, &payload, wall())
}

/// Moves a conversation to the trash. It is hidden at once and let go once Gmail has done it.
pub(crate) fn trash(db: &Connection, thread: &str, about: &str) -> rusqlite::Result<()> {
    if thread.starts_with("local-") {
        return Ok(());
    }
    for mut letter in store::thread(db, thread)? {
        // Gmail has nothing of a mail that was not sent: it stays to be seen.
        if !letter.id.starts_with("local-") && !letter.has(TRASH) {
            letter.labels.push(TRASH.into());
            store::set_labels(db, &letter)?;
        }
    }
    queue_whole(db, thread, about, Kind::Trash, Kind::Restore)
}

/// Takes a conversation out of the trash.
pub(crate) fn untrash(db: &Connection, thread: &str, about: &str) -> rusqlite::Result<()> {
    if thread.starts_with("local-") {
        return Ok(());
    }
    let letters = store::thread(db, thread)?;
    let hidden = letters.iter().any(|l| l.has(TRASH));
    for mut letter in letters.iter().cloned() {
        letter.labels.retain(|l| l != TRASH);
        store::set_labels(db, &letter)?;
    }
    let waits = store::outbox(db)?
        .iter()
        .any(|e| e.kind == Kind::Trash && e.target == thread);
    // Held as Gmail has it, with nothing on the way: Gmail never moved it.
    if !letters.is_empty() && !hidden && !waits {
        return Ok(());
    }
    queue_whole(db, thread, about, Kind::Restore, Kind::Trash)
}

fn queue_whole(
    db: &Connection,
    thread: &str,
    about: &str,
    kind: Kind,
    opposite: Kind,
) -> rusqlite::Result<()> {
    let entries = store::outbox(db)?;
    let pending = entries
        .iter()
        .find(|e| e.kind == opposite && e.target == thread && untried(e));
    if let Some(entry) = pending {
        return store::remove(db, entry.id);
    }
    let payload = Payload {
        about: about.into(),
        thread: thread.into(),
        ..Payload::default()
    };
    store::queue(db, kind, thread, &payload, wall())
}
