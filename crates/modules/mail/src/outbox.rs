//! Making in the mailbox what was already shown as done.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use talaria_core::AppError;

use crate::run::{Run, backoff, wall};
use crate::service::{Fault, Letter};
use crate::store::{self, Entry, Kind, Payload, Phase};
use crate::types::MailPerson;
use crate::{ai, compose, sync};

const LONGEST: Duration = Duration::from_mins(10);
const IDLE: Duration = Duration::from_secs(1);

/// Should a step panic, what it had marked as being done waits its turn again.
struct Unstick<'a>(&'a Run);

impl Drop for Unstick<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let pause = i64::try_from(self.0.setup.pace.retry.as_millis()).unwrap_or(0);
        let _ = self.0.db(|db| {
            db.execute(
                "UPDATE outbox SET state = 'queued', due = ?1 WHERE state = 'sending'",
                [wall() + pause],
            )
        });
    }
}

/// Does the next thing that is due, and says how long to wait for the one after.
pub(crate) fn step(run: &Arc<Run>) -> Duration {
    let _unstick = Unstick(run);
    if !run.connected() {
        return IDLE;
    }
    match next(run) {
        Ok(Due::Now(entries)) => {
            if let Some(first) = entries.first() {
                match first.kind {
                    Kind::Send if first.state == Phase::Sent => look(run, first),
                    Kind::Send => send(run, first),
                    Kind::DropDraft => drop_draft(run, first),
                    Kind::Read => read(run, &entries),
                    Kind::Archive | Kind::ToInbox => label(run, first),
                }
                return Duration::ZERO;
            }
            IDLE
        }
        Ok(Due::In(wait)) => wait,
        Err(_) => IDLE,
    }
}

enum Due {
    /// Marked as being done; read marks come together.
    Now(Vec<Entry>),
    In(Duration),
}

/// Picks what is due. An earlier entry that has to wait holds back later ones of its target.
fn next(run: &Run) -> Result<Due, AppError> {
    let now = wall();
    run.db(|db| {
        let entries = store::outbox(db)?;
        let mut held = HashSet::new();
        let mut wait = IDLE;
        let mut found = None;
        let waiting = |e: &&Entry| matches!(e.state, Phase::Queued | Phase::Sent);
        for entry in entries.iter().filter(waiting) {
            if entry.due > now {
                let left = Duration::from_millis(u64::try_from(entry.due - now).unwrap_or(0));
                wait = wait.min(left);
                held.insert(entry.target.clone());
            } else if !held.contains(&entry.target) {
                found = Some(entry.clone());
                break;
            }
        }
        let Some(found) = found else {
            return Ok(Due::In(wait));
        };
        let mut picked = if found.kind == Kind::Read {
            entries
                .into_iter()
                .filter(|e| e.kind == Kind::Read && e.state == Phase::Queued)
                .take(1000)
                .collect()
        } else {
            vec![found]
        };
        for entry in &mut picked {
            let mut marked = entry.clone();
            if marked.state == Phase::Sent {
                marked.due = after(run, marked.tries, now);
            } else {
                marked.state = Phase::Sending;
            }
            marked.tries += 1;
            store::update(db, &marked)?;
            *entry = marked;
        }
        Ok(Due::Now(picked))
    })
}

/// The draft of a mail the user discarded.
fn drop_draft(run: &Run, entry: &Entry) {
    match run.service.draft_delete(&entry.target) {
        Err(fault) if put_off(run, entry, fault).is_some() => {}
        _ => {
            let _ = run.db(|db| store::remove(db, entry.id));
        }
    }
}

/// When to try again, counted from `now`.
fn after(run: &Run, tries: u32, now: i64) -> i64 {
    let pause = backoff(run.setup.pace.retry, tries, LONGEST);
    now + i64::try_from(pause.as_millis()).unwrap_or(0)
}

/// Puts an entry back, to be tried after a pause that grows. `false` when it is no longer this
/// try's to put back.
fn later(run: &Run, entry: &Entry, fault: Fault) -> bool {
    let this_try = entry.tries;
    let mut entry = entry.clone();
    entry.payload.reason = match fault {
        Fault::Offline => "Waiting for the internet",
        Fault::ApiOff => "Waiting until the Gmail API is on in your Google project",
        _ => "Waiting for Google",
    }
    .into();
    entry.state = Phase::Queued;
    entry.due = after(run, entry.tries, wall());
    entry.tries += 1;
    run.db(|db| store::advance(db, &entry, this_try))
        .unwrap_or_default()
}

/// What to do when it did not work. `None` when it was refused for good; otherwise whether it is
/// still this try's and now waits for another.
fn put_off(run: &Run, entry: &Entry, fault: Fault) -> Option<bool> {
    if fault != Fault::SignedOut && !fault.passes() {
        return None;
    }
    let kept = later(run, entry, fault);
    if fault == Fault::SignedOut {
        run.signed_out();
    }
    Some(kept)
}

/// A check under way may have read the mailbox before this change: look once more after it.
fn made(run: &Run) {
    let _ = run.memory(|m| m.check_now |= m.checking);
}

fn label(run: &Run, entry: &Entry) {
    let (add, remove): (&[&str], &[&str]) = if entry.kind == Kind::ToInbox {
        (&["INBOX"], &[])
    } else {
        (&[], &["INBOX"])
    };
    match run.service.label_thread(&entry.target, add, remove) {
        Ok(()) => {
            made(run);
            let _ = run.db(|db| store::remove(db, entry.id));
        }
        Err(fault) if put_off(run, entry, fault).is_some() => {}
        Err(_) => {
            let _ = run.db(|db| store::remove(db, entry.id));
            run.note(
                "action",
                "Mail could not be changed",
                &entry.payload.about,
                Some(&entry.target),
                true,
            );
            // Shown as the mailbox has it again.
            let _ = sync::refresh(run, &entry.target, run.load_number());
            run.changed();
        }
    }
}

fn read(run: &Run, entries: &[Entry]) {
    let ids: Vec<String> = entries.iter().map(|e| e.target.clone()).collect();
    match run.service.mark_read(&ids) {
        Ok(()) => {
            made(run);
            let _ = run.db(|db| entries.iter().try_for_each(|e| store::remove(db, e.id)));
            let threads: BTreeSet<&str> =
                entries.iter().map(|e| e.payload.thread.as_str()).collect();
            if let (1, Some(first)) = (threads.len(), entries.first()) {
                run.note(
                    "read",
                    "Marked read",
                    &first.payload.about,
                    Some(&first.payload.thread),
                    false,
                );
            } else {
                let title = format!("Marked {} conversations read", threads.len());
                run.note("read", &title, "", None, false);
            }
            run.changed();
        }
        Err(fault) if fault.passes() || fault == Fault::SignedOut => {
            for entry in entries {
                put_off(run, entry, fault);
            }
        }
        Err(_) => refused(run, entries),
    }
}

/// Gmail would not mark them read: said once, and shown as Gmail has them again.
fn refused(run: &Run, entries: &[Entry]) {
    let _ = run.db(|db| entries.iter().try_for_each(|e| store::remove(db, e.id)));
    let threads: BTreeSet<&str> = entries.iter().map(|e| e.payload.thread.as_str()).collect();
    for thread in &threads {
        let _ = sync::refresh(run, thread, run.load_number());
    }
    let (detail, item) = match (threads.len(), entries.first()) {
        (1, Some(first)) => (
            first.payload.about.clone(),
            Some(first.payload.thread.as_str()),
        ),
        (many, _) => (format!("{many} conversations were not marked read"), None),
    };
    run.note("read", "Mail could not be changed", &detail, item, true);
    run.changed();
}

/// Keeps how far a send has come, if it is still this try's. `false` when the mail was taken back
/// or Mail has stopped: nothing may then be asked of Gmail.
fn keep(run: &Run, entry: &Entry) -> bool {
    run.db(|db| store::advance(db, entry, entry.tries))
        .unwrap_or_default()
}

/// Lines up the removal of a draft that will not be sent.
fn leftover(run: &Run, draft: &str) {
    if !draft.is_empty() {
        let _ = run.db(|db| store::queue(db, Kind::DropDraft, draft, &Payload::default(), wall()));
    }
}

/// Keeps the Activity entry of a send true: its title, and whether it still offers Undo.
fn entry_says(run: &Run, entry: &Entry, title: Option<&str>, undoable: bool) {
    let token = format!("send:{}", entry.target);
    // The engine may not have finished recording the action that asked for it.
    for _ in 0..20 {
        if run.stopped() || !matches!(run.ctx.amend(&token, title, undoable), Ok(false)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What the entry of a mail Gmail has says.
fn gone(entry: &Entry) -> &'static str {
    if entry.payload.thread.is_empty() {
        "Sent"
    } else {
        "Replied"
    }
}

/// Says what became of the AI reply a mail began as, now that Gmail has the mail.
fn said(run: &Run, entry: &Entry) {
    if let Some(record) = entry.payload.record {
        ai::say_fate(run, record, entry.payload.changed);
    }
}

/// The mail cannot be sent: it stays, with why, until it is sent again or discarded.
fn give_up(run: &Run, mut entry: Entry, thread: &str, reason: &str) {
    entry.state = Phase::Failed;
    entry.payload.reason = reason.into();
    if !keep(run, &entry) {
        return;
    }
    entry_says(run, &entry, Some("Tried to send"), false);
    run.note("send", "Not sent", &entry.payload.about, Some(thread), true);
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
fn arrived(run: &Run, entry: &Entry, id: &str, thread: &str) {
    said(run, entry);
    entry_says(run, entry, Some(gone(entry)), false);
    let _ = run.db(|db| {
        let all = db.unchecked_transaction()?;
        if store::one(&all, id)?.is_some() {
            all.execute("DELETE FROM mail WHERE id = ?1", [&entry.target])?;
        } else {
            all.execute(
                "UPDATE mail SET id = ?2, thread = ?3 WHERE id = ?1",
                [&entry.target, id, thread],
            )?;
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

/// Makes sure the mail has a draft at Gmail. `false` when the try is over.
fn drafted(run: &Run, entry: &mut Entry, letter: &Letter, address: String) -> bool {
    let ours = letter.head.message_id.clone();
    let shown = letter.thread.clone();
    let thread = Some(entry.payload.thread.clone()).filter(|t| !t.is_empty());
    if entry.payload.draft.is_empty() && entry.payload.drafting {
        // The answer was lost: the draft may be there.
        match run.service.draft_find(&ours, thread.as_deref()) {
            Ok(Some((draft, gmail_thread))) => {
                entry.payload.draft = draft;
                entry.payload.gmail_thread = gmail_thread;
                if !keep(run, entry) {
                    leftover(run, &entry.payload.draft);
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
    if entry.payload.draft.is_empty() {
        entry.payload.drafting = true;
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
        match run.service.draft_create(&raw, thread.as_deref()) {
            Ok((draft, gmail_thread)) => {
                entry.payload.draft = draft;
                entry.payload.gmail_thread = gmail_thread;
                if !keep(run, entry) {
                    leftover(run, &entry.payload.draft);
                    return false;
                }
            }
            Err(fault) => {
                // Taken back while a draft may have been made: it is looked for and removed.
                if !stumbled(run, entry.clone(), &shown, fault)
                    && let Ok(Some((draft, _))) = run.service.draft_find(&ours, thread.as_deref())
                {
                    leftover(run, &draft);
                }
                return false;
            }
        }
    }
    true
}

/// Sends a mail from a draft, which Gmail deletes as it sends it. So a draft that is still there
/// has not been sent, and one that is gone after a lost answer has: nobody gets a mail twice.
fn send(run: &Run, entry: &Entry) {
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
    if !drafted(run, &mut entry, &letter, address) {
        return;
    }
    let lost = entry.payload.unknown;
    entry.payload.unknown = true;
    if entry.payload.since == 0 {
        entry.payload.since = run.now() * 1000;
    }
    // The point of no return, in one write: from here it cannot be taken back, and a quit is
    // taken as a lost answer. If it was taken back before this, nothing is sent.
    if !keep(run, &entry) {
        return leftover(run, &entry.payload.draft);
    }
    entry_says(run, &entry, None, false);
    match run.service.draft_send(&entry.payload.draft) {
        Ok(Some((id, thread))) => arrived(run, &entry, &id, &thread),
        Ok(None) if lost => {
            // Sent at the try whose answer was lost. It is looked for, never written again.
            let gmail_thread = entry.payload.gmail_thread.clone();
            entry.state = Phase::Sent;
            said(run, &entry);
            entry_says(run, &entry, Some(gone(&entry)), false);
            entry.payload.record = None;
            let _ = run.db(|db| {
                let all = db.unchecked_transaction()?;
                if store::advance(&all, &entry, entry.tries)? {
                    store::set_gone(&all, &entry.target, "sent")?;
                    all.execute(
                        "UPDATE mail SET thread = ?2 WHERE id = ?1",
                        [&entry.target, &gmail_thread],
                    )?;
                    if entry.payload.thread.is_empty() {
                        store::alias(&all, &entry.target, &gmail_thread)?;
                    }
                }
                all.commit()
            });
            let _ = sync::refresh(run, &gmail_thread, run.load_number());
            run.changed();
        }
        Ok(None) => {
            // Never asked for before, so it was not sent: somebody removed the draft.
            entry.payload.draft = String::new();
            entry.payload.drafting = false;
            entry.payload.unknown = false;
            give_up(run, entry, &shown, "Gmail no longer had the draft.");
        }
        Err(fault) => {
            // A clear answer says this try sent nothing.
            if matches!(fault, Fault::Refused(_) | Fault::SignedOut | Fault::ApiOff) {
                entry.payload.unknown = lost;
                // Nothing left, and it waits: it can be taken back again.
                if !lost && !matches!(fault, Fault::Refused(_)) {
                    entry_says(run, &entry, None, true);
                }
            }
            stumbled(run, entry, &shown, fault);
        }
    }
}

/// Looks again for a mail Gmail took without saying so.
fn look(run: &Run, entry: &Entry) {
    let thread = &entry.payload.gmail_thread;
    // Only a reading that worked says it is not there.
    let read = sync::refresh(run, thread, run.load_number()).is_ok();
    let still = read
        && run
            .db(store::outbox)
            .is_ok_and(|all| all.iter().any(|e| e.id == entry.id));
    // After so long, what Gmail holds is the truth.
    if still && entry.tries > 8 {
        let _ = run.db(|db| {
            db.execute("DELETE FROM mail WHERE id = ?1", [&entry.target])?;
            store::remove(db, entry.id)
        });
    }
    run.changed();
}
