//! Making in the mailbox what was already shown as done.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use talaria_core::AppError;

use crate::run::{Run, backoff, wall};
use crate::service::Fault;
use crate::store::{self, Entry, Kind, Phase};
use crate::{marks, send, sync};

pub(crate) const LONGEST: Duration = Duration::from_mins(10);
const IDLE: Duration = Duration::from_secs(1);
/// The most mails Gmail changes in one call.
const MOST: usize = 1000;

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
        Ok(Due::Proven(entry, id, thread)) => {
            send::arrived(run, &entry, &id, &thread);
            Duration::ZERO
        }
        Ok(Due::Now(entries)) => {
            if let Some(first) = entries.first() {
                match first.kind {
                    Kind::Send if first.state == Phase::Looking => send::look(run, first),
                    Kind::Send => send::send(run, first),
                    Kind::DropDraft => send::clean(run, first),
                    Kind::Read | Kind::Star | Kind::Unread | Kind::Inbox => {
                        labels(run, &entries);
                    }
                    Kind::Archive | Kind::ToInbox => label(run, first),
                    Kind::Trash | Kind::Restore => whole(run, first),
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
    /// A mail in doubt has turned up in what is held: its entry, and Gmail's ids for it.
    Proven(Box<Entry>, String, String),
    In(Duration),
}

/// Picks what is due. An earlier entry that has to wait holds back later ones of its target.
fn next(run: &Run) -> Result<Due, AppError> {
    let now = wall();
    run.db(|db| {
        let entries = store::outbox(db)?;
        for entry in &entries {
            if let Some((id, thread)) = store::proof(db, entry)? {
                return Ok(Due::Proven(Box::new(entry.clone()), id, thread));
            }
        }
        let mut held = HashSet::new();
        let mut wait = IDLE;
        let mut found = None;
        let waiting = |e: &&Entry| matches!(e.state, Phase::Queued | Phase::Looking);
        for entry in entries.iter().filter(waiting) {
            if entry.due > now {
                let left = Duration::from_millis(u64::try_from(entry.due - now).unwrap_or(0));
                wait = wait.min(left);
                // Removing one draft need not wait for the search for another, nor anything for
                // read marks still being collected: marking unread takes those back.
                if !matches!(entry.kind, Kind::DropDraft | Kind::Read) {
                    held.insert(order(entry).to_string());
                }
            } else if !held.contains(order(entry)) {
                found = Some(entry.clone());
                break;
            }
        }
        let Some(found) = found else {
            return Ok(Due::In(wait));
        };
        let mut picked = match marks::label_of(&found) {
            Some(change) if !matches!(found.kind, Kind::Archive | Kind::ToInbox) => {
                together(entries, change)
            }
            _ => vec![found],
        };
        for entry in &mut picked {
            let mut marked = entry.clone();
            if marked.state == Phase::Looking {
                marked.due = after(run, marked.payload.looks, now);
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

/// What must be done in the order asked: all that is done to one conversation, and otherwise what
/// has one target.
fn order(entry: &Entry) -> &str {
    let of_conversation = !matches!(entry.kind, Kind::Send | Kind::DropDraft);
    match &entry.payload.thread {
        thread if of_conversation && !thread.is_empty() => thread,
        _ => &entry.target,
    }
}

/// Every queued entry that sets the same label the same way, so that one call does them all, but
/// none that something else of its conversation goes before. Read marks not yet due come too.
fn together(entries: Vec<Entry>, change: (&str, bool)) -> Vec<Entry> {
    let mut held = HashSet::new();
    let mut picked = Vec::new();
    for entry in entries {
        let same = marks::label_of(&entry) == Some(change)
            && !matches!(entry.kind, Kind::Archive | Kind::ToInbox)
            && entry.state == Phase::Queued;
        if same && !held.contains(order(&entry)) && picked.len() < MOST {
            picked.push(entry);
        } else if entry.kind != Kind::Read {
            held.insert(order(&entry).to_string());
        }
    }
    picked
}

/// When to try again, counted from `now`.
pub(crate) fn after(run: &Run, tries: u32, now: i64) -> i64 {
    let pause = backoff(run.setup.pace.retry, tries, LONGEST);
    now + i64::try_from(pause.as_millis()).unwrap_or(0)
}

/// Puts an entry back, to be tried after a pause that grows. `false` when it is no longer this
/// try's to put back.
pub(crate) fn later(run: &Run, entry: &Entry, fault: Fault) -> bool {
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
pub(crate) fn put_off(run: &Run, entry: &Entry, fault: Fault) -> Option<bool> {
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

/// Sets one label on many mails in one call.
fn labels(run: &Run, entries: &[Entry]) {
    let Some((label, on)) = entries.first().and_then(marks::label_of) else {
        return;
    };
    let ids: Vec<String> = entries.iter().map(|e| e.target.clone()).collect();
    let (add, remove): (&[&str], &[&str]) = if on { (&[label], &[]) } else { (&[], &[label]) };
    match run.service.label_mails(&ids, add, remove) {
        Ok(()) => {
            made(run);
            let _ = run.db(|db| entries.iter().try_for_each(|e| store::remove(db, e.id)));
            // What the user asked for is in Activity already; what opening did is said here.
            let opened: Vec<&Entry> = entries.iter().filter(|e| !e.payload.quiet).collect();
            let threads: BTreeSet<&str> =
                opened.iter().map(|e| e.payload.thread.as_str()).collect();
            if let (1, Some(first)) = (threads.len(), opened.first()) {
                run.note(
                    "read",
                    "Marked read",
                    &first.payload.about,
                    Some(&first.payload.thread),
                    false,
                );
            } else if !threads.is_empty() {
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

/// Moves a conversation to the trash, or out of it.
fn whole(run: &Run, entry: &Entry) {
    let thread = &entry.target;
    let result = if entry.kind == Kind::Trash {
        run.service.trash(thread)
    } else {
        run.service.untrash(thread)
    };
    match result {
        Ok(()) if entry.kind == Kind::Trash => {
            made(run);
            let _ = run.db(|db| {
                let all = db.unchecked_transaction()?;
                store::remove(&all, entry.id)?;
                // Gmail has it in the trash: it leaves what is held, unless it is to come back.
                let back = store::outbox(&all)?
                    .iter()
                    .any(|e| e.kind == Kind::Restore && e.target == *thread);
                if !back {
                    all.execute(
                        "DELETE FROM mail WHERE thread = ?1 AND id NOT LIKE 'local-%'",
                        [thread],
                    )?;
                    store::sweep(&all)?;
                }
                all.commit()
            });
            run.changed();
        }
        Ok(()) => {
            made(run);
            let _ = run.db(|db| store::remove(db, entry.id));
            let _ = sync::refresh(run, thread, run.load_number());
            run.changed();
        }
        Err(fault) if put_off(run, entry, fault).is_some() => {}
        Err(_) => refused(run, std::slice::from_ref(entry)),
    }
}

/// Gmail would not make a change: said once, and shown as Gmail has it again.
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
        (many, _) => (format!("{many} conversations were not changed"), None),
    };
    let kind = if entries.iter().all(|e| e.kind == Kind::Read) {
        "read"
    } else {
        "action"
    };
    run.note(kind, "Mail could not be changed", &detail, item, true);
    run.changed();
}
