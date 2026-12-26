//! Making in the mailbox what was already shown as done.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use talaria_core::AppError;

use crate::run::{Run, wall};
use crate::service::Fault;
use crate::store::{self, Entry};
use crate::{compose, sync};

const LONGEST: Duration = Duration::from_mins(10);
const IDLE: Duration = Duration::from_secs(1);

/// Does the next thing that is due, and says how long to wait for the one after.
pub(crate) fn step(run: &Arc<Run>) -> Duration {
    if !run.connected() {
        return IDLE;
    }
    match next(run) {
        Ok(Due::Now(entries)) => {
            if let Some(first) = entries.first() {
                match first.kind.as_str() {
                    "send" => send(run, first),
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
        for entry in entries.iter().filter(|e| e.state == "queued") {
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
            marked.state = "sending".into();
            marked.tries += 1;
            store::update(db, &marked)?;
        }
        Ok(Due::Now(picked))
    })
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

fn label(run: &Run, entry: &Entry) {
    let (add, remove): (&[&str], &[&str]) = if entry.kind == "to_inbox" {
        (&["INBOX"], &[])
    } else {
        (&[], &["INBOX"])
    };
    match run.service.label_thread(&entry.target, add, remove) {
        Ok(()) => {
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

/// Sends a mail once: after any try whose answer is not known, it is looked for first.
fn send(run: &Run, entry: &Entry) {
    let (Some(address), Ok(Some(letter))) = (
        run.service.address(),
        run.db(|db| store::one(db, &entry.target)),
    ) else {
        let _ = run.db(|db| store::remove(db, entry.id));
        return;
    };
    run.changed();
    let sent = if entry.tries > 0 {
        run.service.find_sent(&letter.head.message_id)
    } else {
        Ok(None)
    };
    let sent = sent.and_then(|found| match found {
        Some(found) => Ok(found),
        None => {
            let thread = Some(entry.payload.thread.as_str()).filter(|t| !t.is_empty());
            let raw = compose::message(&address, &letter, &entry.payload);
            run.service.send(&raw, thread)
        }
    });
    match sent {
        Ok((id, thread)) => {
            let _ = run.db(|db| {
                let all = db.unchecked_transaction()?;
                if store::one(&all, &id)?.is_some() {
                    all.execute("DELETE FROM mail WHERE id = ?1", [&entry.target])?;
                } else {
                    all.execute(
                        "UPDATE mail SET id = ?2, thread = ?3 WHERE id = ?1",
                        [&entry.target, &id, &thread],
                    )?;
                }
                store::remove(&all, entry.id)?;
                all.commit()
            });
            let load = run.meta("load").ok().flatten();
            let load = load.and_then(|n| n.parse().ok()).unwrap_or(0);
            // Without it the mail is shown as it was written until the next check.
            let _ = sync::refresh(run, &thread, load);
            run.changed();
        }
        Err(fault) if put_off(run, entry, fault) => run.changed(),
        Err(fault) => {
            let mut failed = entry.clone();
            failed.state = "failed".into();
            failed.tries += 1;
            failed.payload.reason = fault.reason().into();
            let _ = run.db(|db| store::update(db, &failed));
            let thread = letter.thread.as_str();
            run.note("send", "Not sent", &entry.payload.about, Some(thread), true);
            run.changed();
        }
    }
}
