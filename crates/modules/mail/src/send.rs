//! Sending, so that a mail leaves once or not at all, and nothing is said of it that is not known.
//!
//! A mail is kept as a Gmail draft and the draft is sent. Every write of a try goes only to an entry
//! still marked as that try's, so that taking the mail back stops it where it stands. Only finding
//! our own mail with Gmail's `SENT` mark says that it was sent.

use crate::outbox::put_off;
use crate::run::{Run, wall};
use crate::service::{Fault, Letter};
use crate::store::{self, Entry, Kind, Payload, Phase};
use crate::types::MailPerson;
use crate::{ai, compose, sync};

/// What a mail says of itself when nobody can tell whether it left.
pub(crate) const UNSURE: &str = "This may not have been sent. Check Sent in Gmail.";
/// How often a mail is looked for before that is said.
const LOOKS: u32 = 8;
/// How often Gmail's drafts are gone through for one that may still be on its way there: with
/// growing pauses, longer in all than any request can take.
const PASSES: u32 = 8;

/// Lines up the removal of every draft of a mail that will not be sent from one.
pub(crate) fn queue_cleanup(
    db: &rusqlite::Connection,
    ours: &str,
    draft: &str,
    thread: &str,
    stray: bool,
) -> rusqlite::Result<()> {
    if draft.is_empty() && !stray {
        return Ok(());
    }
    let payload = Payload {
        draft: draft.into(),
        gmail_thread: thread.into(),
        stray,
        ..Payload::default()
    };
    store::queue(db, Kind::DropDraft, ours, &payload, wall())
}

/// Removes the drafts of a mail: the one known, and any made while an answer was lost.
pub(crate) fn clean(run: &Run, entry: &Entry) {
    let this_try = entry.tries;
    let mut entry = entry.clone();
    let failed = |run: &Run, entry: &Entry, fault: Fault| {
        if put_off(run, entry, fault).is_none() {
            let _ = run.db(|db| store::remove(db, entry.id));
        }
    };
    if !entry.payload.draft.is_empty() {
        if let Err(fault) = run.service.draft_delete(&entry.payload.draft) {
            return failed(run, &entry, fault);
        }
        entry.payload.draft = String::new();
    }
    if entry.payload.stray {
        let thread = Some(entry.payload.gmail_thread.as_str()).filter(|t| !t.is_empty());
        match run.service.draft_find(&entry.target, thread) {
            Ok(Some((draft, _))) => {
                if let Err(fault) = run.service.draft_delete(&draft) {
                    entry.payload.draft = draft;
                    return failed(run, &entry, fault);
                }
            }
            Ok(None) => entry.payload.looks += 1,
            Err(fault) => return failed(run, &entry, fault),
        }
    }
    let done =
        entry.payload.draft.is_empty() && (!entry.payload.stray || entry.payload.looks >= PASSES);
    entry.state = Phase::Queued;
    entry.due = crate::outbox::after(run, entry.payload.looks, wall());
    let _ = run.db(|db| {
        if done {
            store::remove(db, entry.id)
        } else {
            store::advance(db, &entry, this_try).map(drop)
        }
    });
}

/// Keeps how far a send has come, if it is still this try's. `false` when the mail was taken back
/// or Mail has stopped: nothing may then be asked of Gmail.
fn keep(run: &Run, entry: &Entry) -> bool {
    run.db(|db| store::advance(db, entry, entry.tries))
        .unwrap_or_default()
}

/// The draft of a try that lost the mail meanwhile.
fn leftover(run: &Run, ours: &str, entry: &Entry) {
    let mut payload = entry.payload.clone();
    // At once when it can be; a stopped Mail asks nothing more and finds it at the next start.
    if !run.stopped()
        && !payload.draft.is_empty()
        && run.service.draft_delete(&payload.draft).is_ok()
    {
        payload.draft = String::new();
    }
    let _ = run.db(|db| {
        queue_cleanup(
            db,
            ours,
            &payload.draft,
            &payload.gmail_thread,
            payload.stray,
        )
    });
}

/// Keeps the Activity entry of a send true: its title, and whether it still offers Undo.
fn entry_says(run: &Run, entry: &Entry, title: Option<&str>, undoable: bool) {
    let token = format!("send:{}", entry.target);
    // The engine may not have finished recording the action that asked for it.
    for _ in 0..20 {
        if run.stopped() || !matches!(run.ctx.amend(&token, title, undoable), Ok(false)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The mail cannot be sent, or cannot be told to have been: it stays with its text, and says why,
/// until it is sent again or discarded. Where an earlier try may have reached Gmail, nothing says
/// that it was not sent.
fn give_up(run: &Run, mut entry: Entry, thread: &str, reason: &str) {
    let unsure = entry.payload.unknown;
    let (title, reason) = if unsure {
        ("May not have been sent", UNSURE)
    } else {
        ("Tried to send", reason)
    };
    let was = entry.state;
    entry.state = Phase::Failed;
    entry.payload.reason = reason.into();
    if unsure {
        // The draft may still be there, or gone: it is looked for by the mail's own id, to be
        // used by another try or removed with the mail.
        entry.payload.draft = String::new();
        entry.payload.stray = true;
    }
    let kept = if was == Phase::Looking {
        run.db(|db| store::update(db, &entry)).is_ok()
    } else {
        keep(run, &entry)
    };
    if !kept {
        return;
    }
    entry_says(run, &entry, Some(title), false);
    let note = if unsure { title } else { "Not sent" };
    run.note("send", note, &entry.payload.about, Some(thread), true);
    run.changed();
}

/// A step towards sending did not work: tried again, or given up when refused. `false` when the
/// mail had been taken back meanwhile.
fn stumbled(run: &Run, entry: Entry, thread: &str, fault: Fault) -> bool {
    if let Some(kept) = put_off(run, &entry, fault) {
        run.changed();
        kept
    } else {
        give_up(run, entry, thread, fault.reason());
        true
    }
}

/// Gmail has it: the copy held until now takes its place, then makes way for Gmail's.
pub(crate) fn arrived(run: &Run, entry: &Entry, id: &str, thread: &str) {
    run.at("arrived");
    if let Some(record) = entry.payload.record {
        ai::say_fate(run, record, entry.payload.changed);
    }
    let title = if entry.payload.thread.is_empty() {
        "Sent"
    } else {
        "Replied"
    };
    entry_says(run, entry, Some(title), false);
    let _ = run.db(|db| {
        let all = db.unchecked_transaction()?;
        if let Some(letter) = store::one(&all, &entry.target)? {
            if entry.payload.stray {
                let ours = &letter.head.message_id;
                queue_cleanup(&all, ours, "", thread, true)?;
            }
            if store::one(&all, id)?.is_some() {
                all.execute("DELETE FROM mail WHERE id = ?1", [&entry.target])?;
            } else {
                all.execute(
                    "UPDATE mail SET id = ?2, thread = ?3 WHERE id = ?1",
                    [&entry.target, id, thread],
                )?;
            }
        }
        if entry.payload.thread.is_empty() {
            store::alias(&all, &entry.target, thread)?;
        }
        store::set_gone(&all, &entry.target, "sent")?;
        store::remove(&all, entry.id)?;
        all.commit()
    });
    // Without it the mail is shown as it was written until the next check.
    let _ = sync::refresh(run, thread, run.load_number());
    run.changed();
}

/// The conversation Gmail has the mail in, as far as is known.
fn gmail_thread(entry: &Entry) -> Option<&str> {
    Some(entry.payload.gmail_thread.as_str())
        .filter(|t| !t.is_empty())
        .or_else(|| Some(entry.payload.thread.as_str()).filter(|t| !t.is_empty()))
}

/// Looks among the sent mails for this one. `true` when the try is over: it was there, or Gmail
/// could not be asked.
fn already_sent(run: &Run, entry: &Entry, letter: &Letter) -> bool {
    let ours = &letter.head.message_id;
    match run.service.find_sent(ours, gmail_thread(entry)) {
        Ok(Some((id, thread))) => {
            arrived(run, entry, &id, &thread);
            true
        }
        Ok(None) => false,
        Err(fault) => {
            stumbled(run, entry.clone(), &letter.thread, fault);
            true
        }
    }
}

/// Makes sure the mail has a draft at Gmail. `false` when the try is over.
fn drafted(run: &Run, entry: &mut Entry, letter: &Letter, address: String) -> bool {
    let ours = letter.head.message_id.clone();
    let shown = letter.thread.clone();
    let thread = Some(entry.payload.thread.clone()).filter(|t| !t.is_empty());
    if entry.payload.draft.is_empty() && entry.payload.stray {
        // An answer was lost: the draft may be there.
        match run.service.draft_find(&ours, thread.as_deref()) {
            Ok(Some((draft, gmail_thread))) => {
                entry.payload.draft = draft;
                entry.payload.gmail_thread = gmail_thread;
                if !keep(run, entry) {
                    leftover(run, &ours, entry);
                    return false;
                }
            }
            Ok(None) => {}
            Err(fault) => {
                stumbled(run, entry.clone(), &shown, fault);
                return false;
            }
        }
    }
    if !entry.payload.draft.is_empty() {
        return true;
    }
    let before = entry.payload.stray;
    entry.payload.made = true;
    entry.payload.stray = true;
    if !keep(run, entry) {
        return false;
    }
    let from = MailPerson {
        name: run.service.name(),
        address,
    };
    let raw = match compose::message(&from, letter, &entry.payload) {
        Ok(raw) => raw,
        Err(refused) => {
            give_up(run, entry.clone(), &shown, &refused.message);
            return false;
        }
    };
    run.at("before_draft_create");
    match run.service.draft_create(&raw, thread.as_deref()) {
        Ok((draft, gmail_thread)) => {
            run.at("after_draft_create");
            entry.payload.draft = draft;
            entry.payload.gmail_thread = gmail_thread;
            entry.payload.stray = before;
            let kept = keep(run, entry);
            if !kept {
                leftover(run, &ours, entry);
            }
            kept
        }
        Err(fault) => {
            let lost = entry.clone();
            // Taken back while a draft may have been made: it is looked for and removed.
            if !stumbled(run, entry.clone(), &shown, fault) {
                leftover(run, &ours, &lost);
            }
            false
        }
    }
}

/// One try at sending a mail from its draft, which Gmail deletes as it sends it.
pub(crate) fn send(run: &Run, entry: &Entry) {
    let (Some(address), Ok(Some(letter))) = (
        run.service.address(),
        run.db(|db| store::one(db, &entry.target)),
    ) else {
        let _ = run.db(|db| store::remove(db, entry.id));
        return;
    };
    run.changed();
    let mut entry = entry.clone();
    let shown = letter.thread.clone();
    let ours = letter.head.message_id.clone();
    if !take_over(run, &mut entry, &ours) {
        return;
    }
    // Anything that ever had a draft may have left: by a lost answer, or by hand in Gmail.
    if entry.payload.made && already_sent(run, &entry, &letter) {
        return;
    }
    if !drafted(run, &mut entry, &letter, address) {
        return;
    }
    let lost = entry.payload.unknown;
    entry.payload.unknown = true;
    // The point of no return, in one write: from here it cannot be taken back, and a quit is
    // taken as a lost answer. If it was taken back before this, nothing is sent.
    if !keep(run, &entry) {
        return leftover(run, &ours, &entry);
    }
    entry_says(run, &entry, None, false);
    run.at("before_draft_send");
    let answer = run.service.draft_send(&entry.payload.draft);
    run.at("after_draft_send");
    match answer {
        Ok(Some((id, thread))) => arrived(run, &entry, &id, &thread),
        Ok(None) => missing(run, entry, &letter, lost),
        Err(fault) => {
            // A clear answer says this try sent nothing.
            if matches!(fault, Fault::Refused(_) | Fault::SignedOut | Fault::ApiOff) {
                entry.payload.unknown = lost;
                // An earlier one may have: looked for before anything is said.
                if lost && matches!(fault, Fault::Refused(_)) && already_sent(run, &entry, &letter)
                {
                    return;
                }
                // Nothing left, and it waits: it can be taken back again.
                if !lost && !matches!(fault, Fault::Refused(_)) {
                    entry_says(run, &entry, None, true);
                }
            }
            stumbled(run, entry, &shown, fault);
        }
    }
}

/// A try from this one on uses or finds its own draft, so what was waiting to remove this mail's
/// drafts is taken into it, with what it knew of them. `false` when the try is over.
fn take_over(run: &Run, entry: &mut Entry, ours: &str) -> bool {
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        for waiting in store::outbox(&all)? {
            if waiting.kind != Kind::DropDraft || waiting.target != ours {
                continue;
            }
            let known = waiting.payload.draft;
            if entry.payload.draft.is_empty() {
                entry.payload.draft = known;
                entry.payload.gmail_thread = waiting.payload.gmail_thread;
            } else if !known.is_empty() && known != entry.payload.draft {
                // A second draft: its removal goes on.
                continue;
            }
            entry.payload.stray |= waiting.payload.stray;
            store::remove(&all, waiting.id)?;
        }
        let kept = store::advance(&all, entry, entry.tries)?;
        all.commit()?;
        Ok(kept)
    })
    .unwrap_or_default()
}

/// The draft was not there to send. It may have been sent: at a try whose answer was lost, or by
/// the user in Gmail.
fn missing(run: &Run, mut entry: Entry, letter: &Letter, lost: bool) {
    // This try sent nothing, whatever becomes of the search.
    entry.payload.unknown = lost;
    if already_sent(run, &entry, letter) {
        return;
    }
    entry.payload.draft = String::new();
    if !lost {
        // Never asked to be sent by us, and not sent: somebody removed the draft.
        return give_up(run, entry, &letter.thread, "Gmail no longer had the draft.");
    }
    entry.state = Phase::Looking;
    entry.payload.looks = 0;
    entry.due = crate::outbox::after(run, 0, wall());
    let this_try = entry.tries;
    if run
        .db(|db| store::advance(db, &entry, this_try))
        .unwrap_or_default()
    {
        entry_says(run, &entry, Some("Checking whether it was sent"), false);
        run.changed();
    }
}

/// Looks again for a mail that may have left.
pub(crate) fn look(run: &Run, entry: &Entry) {
    let Ok(Some(letter)) = run.db(|db| store::one(db, &entry.target)) else {
        let _ = run.db(|db| store::remove(db, entry.id));
        return;
    };
    let mut entry = entry.clone();
    match run
        .service
        .find_sent(&letter.head.message_id, gmail_thread(&entry))
    {
        Ok(Some((id, thread))) => arrived(run, &entry, &id, &thread),
        Ok(None) => {
            entry.payload.looks += 1;
            if entry.payload.looks >= LOOKS {
                give_up(run, entry, &letter.thread, UNSURE);
            } else {
                let _ = run.db(|db| store::update(db, &entry));
            }
        }
        // Asked again after the pause `next` set.
        Err(Fault::SignedOut) => run.signed_out(),
        Err(_) => {}
    }
}
