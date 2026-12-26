//! Making in the mailbox what was already shown as done.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use talaria_core::AppError;

use crate::run::{Run, wall};
use crate::service::Fault;
use crate::store::{self, Entry};
use crate::types::MailPerson;
use crate::{compose, sync};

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
                match first.kind.as_str() {
                    "send" if first.state == "sent" => look(run, first),
                    "send" => send(run, first),
                    "drop_draft" => drop_draft(run, first),
                    "read" => read(run, &entries),
                    _ => label(run, first),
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
        let waiting = |e: &&Entry| e.state == "queued" || e.state == "sent";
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
        let mut picked = if found.kind == "read" {
            entries
                .into_iter()
                .filter(|e| e.kind == "read" && e.state == "queued")
                .take(1000)
                .collect()
        } else {
            vec![found]
        };
        for entry in &mut picked {
            let mut marked = entry.clone();
            if marked.state == "sent" {
                let pause = run
                    .setup
                    .pace
                    .retry
                    .saturating_mul(2_u32.saturating_pow(marked.tries.min(16)))
                    .min(LONGEST);
                marked.due = now + i64::try_from(pause.as_millis()).unwrap_or(0);
            } else {
                marked.state = "sending".into();
            }
            marked.tries += 1;
            store::update(db, &marked)?;
        }
        Ok(Due::Now(picked))
    })
}

/// The draft of a mail the user discarded.
fn drop_draft(run: &Run, entry: &Entry) {
    match run.service.draft_delete(&entry.target) {
        Err(fault) if put_off(run, entry, fault) => {}
        _ => {
            let _ = run.db(|db| store::remove(db, entry.id));
        }
    }
}

/// Puts an entry back, to be tried after a pause that grows.
fn later(run: &Run, entry: &Entry) {
    let pause = run
        .setup
        .pace
        .retry
        .saturating_mul(2_u32.saturating_pow(entry.tries.min(16)))
        .min(LONGEST);
    let mut entry = entry.clone();
    entry.state = "queued".into();
    entry.tries += 1;
    entry.due = wall() + i64::try_from(pause.as_millis()).unwrap_or(0);
    let _ = run.db(|db| store::update(db, &entry));
}

/// What to do when it did not work. `false` when it was refused for good.
fn put_off(run: &Run, entry: &Entry, fault: Fault) -> bool {
    if fault == Fault::SignedOut {
        later(run, entry);
        run.signed_out();
    } else if fault.passes() {
        later(run, entry);
    } else {
        return false;
    }
    true
}

/// A check under way may have read the mailbox before this change: look once more after it.
fn made(run: &Run) {
    let _ = run.memory(|m| m.check_now |= m.checking);
}

fn label(run: &Run, entry: &Entry) {
    let (add, remove): (&[&str], &[&str]) = if entry.kind == "to_inbox" {
        (&["INBOX"], &[])
    } else {
        (&[], &["INBOX"])
    };
    match run.service.label_thread(&entry.target, add, remove) {
        Ok(()) => {
            made(run);
            let _ = run.db(|db| store::remove(db, entry.id));
        }
        Err(fault) if put_off(run, entry, fault) => {}
        Err(fault) => {
            let _ = run.db(|db| store::remove(db, entry.id));
            run.note(
                "action",
                "Mail could not be changed",
                &entry.payload.about,
                Some(&entry.target),
                true,
            );
            // Shown as the mailbox has it again.
            if fault != Fault::Offline {
                let load = run.meta("load").ok().flatten();
                let load = load.and_then(|n| n.parse().ok()).unwrap_or(0);
                let _ = sync::refresh(run, &entry.target, load);
            }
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
        Err(fault) => {
            for entry in entries {
                if !put_off(run, entry, fault) {
                    let _ = run.db(|db| store::remove(db, entry.id));
                }
            }
        }
    }
}

fn keep(run: &Run, entry: &Entry) {
    let _ = run.db(|db| store::update(db, entry));
}

fn load_number(run: &Run) -> i64 {
    let load = run.meta("load").ok().flatten();
    load.and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The mail cannot be sent: it stays, with why, until it is sent again or discarded.
fn give_up(run: &Run, mut entry: Entry, thread: &str, reason: &str) {
    entry.state = "failed".into();
    entry.payload.reason = reason.into();
    keep(run, &entry);
    run.note("send", "Not sent", &entry.payload.about, Some(thread), true);
    run.changed();
}

/// A step towards sending did not work: tried again, or given up when refused.
fn stumbled(run: &Run, entry: Entry, thread: &str, fault: Fault) {
    if put_off(run, &entry, fault) {
        run.changed();
    } else {
        give_up(run, entry, thread, fault.reason());
    }
}

/// Gmail has it: the copy held until now takes its place, then makes way for Gmail's.
fn arrived(run: &Run, entry: &Entry, id: &str, thread: &str) {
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
        store::remove(&all, entry.id)?;
        all.commit()
    });
    // Without it the mail is shown as it was written until the next check.
    let _ = sync::refresh(run, thread, load_number(run));
    run.changed();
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
    let ours = letter.head.message_id.clone();
    let shown = letter.thread.clone();
    let thread = Some(entry.payload.thread.clone()).filter(|t| !t.is_empty());
    if entry.payload.draft.is_empty() && entry.payload.drafting {
        // The answer was lost: the draft may be there.
        match run.service.draft_find(&ours, thread.as_deref()) {
            Ok(Some((draft, gmail_thread))) => {
                entry.payload.draft = draft;
                entry.payload.gmail_thread = gmail_thread;
                keep(run, &entry);
            }
            Ok(None) => {}
            Err(fault) => return stumbled(run, entry, &shown, fault),
        }
    }
    if entry.payload.draft.is_empty() {
        entry.payload.drafting = true;
        keep(run, &entry);
        let from = MailPerson {
            name: run.service.name(),
            address,
        };
        let raw = compose::message(&from, &letter, &entry.payload);
        match run.service.draft_create(&raw, thread.as_deref()) {
            Ok((draft, gmail_thread)) => {
                entry.payload.draft = draft;
                entry.payload.gmail_thread = gmail_thread;
                keep(run, &entry);
            }
            Err(fault) => return stumbled(run, entry, &shown, fault),
        }
    }
    let lost = entry.payload.unknown;
    entry.payload.unknown = true;
    if entry.payload.since == 0 {
        entry.payload.since = run.now() * 1000;
    }
    // Kept before asking, so that a quit in between is taken as a lost answer.
    keep(run, &entry);
    match run.service.draft_send(&entry.payload.draft) {
        Ok(Some((id, thread))) => arrived(run, &entry, &id, &thread),
        Ok(None) if lost => {
            // Sent at the try whose answer was lost. It is looked for, never written again.
            let gmail_thread = entry.payload.gmail_thread.clone();
            entry.state = "sent".into();
            let _ = run.db(|db| {
                db.execute(
                    "UPDATE mail SET thread = ?2 WHERE id = ?1",
                    [&entry.target, &gmail_thread],
                )?;
                if entry.payload.thread.is_empty() {
                    store::alias(db, &entry.target, &gmail_thread)?;
                }
                store::update(db, &entry)
            });
            let _ = sync::refresh(run, &gmail_thread, load_number(run));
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
            }
            stumbled(run, entry, &shown, fault);
        }
    }
}

/// Looks again for a mail Gmail took without saying so.
fn look(run: &Run, entry: &Entry) {
    let thread = &entry.payload.gmail_thread;
    // Only a reading that worked says it is not there.
    let read = sync::refresh(run, thread, load_number(run)).is_ok();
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
