//! Keeping what is held in step with the mailbox.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use talaria_core::{AppError, SettingValue};

use crate::run::Run;
use crate::service::{Fault, Letter};
use crate::{fetch, store};

/// Conversations quiet for longer than this are dropped.
pub(crate) const DAYS: i64 = 30;
/// How far the wall clock must run ahead of the running time to mean the Mac slept.
const SLEPT: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_secs(1);

pub(crate) enum Trouble {
    Mailbox(Fault),
    Kept(AppError),
}

impl From<Fault> for Trouble {
    fn from(fault: Fault) -> Self {
        Self::Mailbox(fault)
    }
}

impl From<AppError> for Trouble {
    fn from(error: AppError) -> Self {
        Self::Kept(error)
    }
}

/// Whether the Mac slept between two looks.
fn woke(wall: Duration, running: Duration) -> bool {
    wall.saturating_sub(running) > SLEPT
}

/// Checks at start, every few minutes, after sleep and when asked.
pub(crate) fn worker(checked: bool) -> impl FnMut(&Arc<Run>) -> Duration + Send {
    let mut last = checked.then(Instant::now);
    let mut looked = (SystemTime::now(), Instant::now());
    let mut failures = 0_u32;
    move |run| {
        let wall = looked.0.elapsed().unwrap_or_default();
        let slept = woke(wall, looked.1.elapsed());
        looked = (SystemTime::now(), Instant::now());
        if !run.connected() {
            last = None;
            return TICK;
        }
        let minutes = match run.ctx.settings().remove("frequency") {
            Some(SettingValue::Text(text)) => text.parse().unwrap_or(5),
            _ => 5,
        };
        let interval = Duration::from_secs(minutes * 60);
        let wait = if failures == 0 {
            interval
        } else {
            (run.setup.pace.retry * 2_u32.saturating_pow(failures - 1)).min(interval)
        };
        let asked = run
            .memory(|m| std::mem::take(&mut m.check_now))
            .unwrap_or_default();
        if asked || slept || last.is_none_or(|at| at.elapsed() >= wait) {
            failures = if check_now(run) {
                0
            } else {
                failures.saturating_add(1)
            };
            last = Some(Instant::now());
        }
        TICK.min(run.setup.pace.retry)
    }
}

/// One check, with what it means for the status. `false` when it did not work.
pub(crate) fn check_now(run: &Run) -> bool {
    let _ = run.memory(|m| m.checking = true);
    let result = check(run);
    let _ = run.memory(|m| m.checking = false);
    let worked = match result {
        Ok(()) => {
            let at = run.now().to_string();
            let _ = run.set_meta("checked_at", Some(&at));
            let _ = run.memory(|m| m.behind = None);
            true
        }
        Err(Trouble::Mailbox(Fault::SignedOut)) => {
            run.signed_out();
            false
        }
        Err(Trouble::Mailbox(fault)) => {
            behind(run, fault.reason());
            false
        }
        Err(Trouble::Kept(error)) => {
            behind(run, &error.message);
            false
        }
    };
    run.changed();
    worked
}

fn behind(run: &Run, reason: &str) {
    if run.stopped() {
        return;
    }
    let _ = run.memory(|m| m.behind = Some(reason.into()));
    run.note("sync", "Mail could not be checked", reason, None, true);
}

fn check(run: &Run) -> Result<(), Trouble> {
    let loaded = run.meta("loaded")?.as_deref() == Some("1");
    let since = run.meta("history")?;
    let Some(since) = since.filter(|_| loaded) else {
        return load(run);
    };
    let Some(history) = run.service.history(&since)? else {
        run.set_meta("loaded", Some("0"))?;
        run.set_meta("load_history", None)?;
        return load(run);
    };
    let load = number(run, "load")?;
    let mut seen = HashSet::new();
    for id in history.threads {
        if run.stopped() {
            return Ok(());
        }
        if seen.insert(id.clone()) {
            refresh(run, &id, load)?;
        }
    }
    run.set_meta("history", Some(&history.now))?;
    prune(run, None)?;
    Ok(())
}

fn number(run: &Run, key: &str) -> Result<i64, AppError> {
    Ok(run.meta(key)?.and_then(|n| n.parse().ok()).unwrap_or(0))
}

/// Loads every conversation of the last 30 days. One cut short carries on where it was.
fn load(run: &Run) -> Result<(), Trouble> {
    let (start, load) = if let Some(start) = run.meta("load_history")? {
        (start, number(run, "load")?)
    } else {
        // Asked first, so that what changes during the load is caught by the next check.
        let start = run.service.now()?;
        let load = number(run, "load")? + 1;
        run.set_meta("load", Some(&load.to_string()))?;
        run.set_meta("load_history", Some(&start))?;
        (start, load)
    };
    let mut seen = BTreeSet::new();
    let mut page = None;
    loop {
        let (ids, next) = run.service.list(page.as_deref())?;
        for id in ids {
            if run.stopped() {
                return Ok(());
            }
            let held = run.db(|db| {
                db.query_row(
                    "SELECT COUNT(*) FROM mail WHERE thread = ?1 AND load = ?2",
                    (&id, load),
                    |r| r.get::<_, i64>(0),
                )
            })?;
            if held == 0 {
                refresh(run, &id, load)?;
            }
            seen.insert(id);
            let have = u32::try_from(seen.len()).unwrap_or(u32::MAX);
            run.memory(|m| m.have = have)?;
            if have % 10 == 0 {
                run.changed();
            }
        }
        page = next;
        if page.is_none() {
            break;
        }
    }
    prune(run, Some(&seen))?;
    run.set_meta("history", Some(&start))?;
    run.set_meta("load_history", None)?;
    run.set_meta("loaded", Some("1"))?;
    Ok(())
}

fn cutoff(run: &Run) -> i64 {
    (run.now() - DAYS * 24 * 60 * 60) * 1000
}

/// Takes a conversation as the mailbox has it now, keeping what is still to be done to it.
pub(crate) fn refresh(run: &Run, id: &str, load: i64) -> Result<(), Trouble> {
    let letters: Vec<Letter> = run.service.thread(id)?.unwrap_or_default();
    let recent = letters.iter().any(|l| l.at >= cutoff(run));
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        all.execute(
            "DELETE FROM mail WHERE thread = ?1 AND id NOT LIKE 'local-%'",
            [id],
        )?;
        if recent {
            for letter in &letters {
                store::put(&all, letter, load)?;
            }
        }
        store::settle(&all, id, &letters)?;
        for entry in store::outbox(&all)? {
            match entry.kind.as_str() {
                "archive" if entry.target == id => store::label(&all, id, "INBOX", false)?,
                "to_inbox" if entry.target == id => store::label(&all, id, "INBOX", true)?,
                "read" if entry.payload.thread == id => {
                    if let Some(mut letter) = store::one(&all, &entry.target)? {
                        letter.labels.retain(|l| l != "UNREAD");
                        store::set_labels(&all, &letter)?;
                    }
                }
                _ => {}
            }
        }
        all.commit()
    })?;
    Ok(())
}

/// Drops conversations that left the 30 days, or that a full load did not find.
fn prune(run: &Run, keep: Option<&BTreeSet<String>>) -> Result<(), AppError> {
    let cutoff = cutoff(run);
    let held = run.db(|db| {
        let waiting: HashSet<String> = store::outbox(db)?
            .into_iter()
            .flat_map(|e| [e.target, e.payload.thread, e.payload.gmail_thread])
            .collect();
        let mut statement = db.prepare(
            "SELECT thread, MAX(at) FROM mail WHERE id NOT LIKE 'local-%' GROUP BY thread",
        )?;
        let threads = statement
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (thread, at) in threads {
            let gone = at < cutoff || keep.is_some_and(|keep| !keep.contains(&thread));
            if gone && !waiting.contains(&thread) {
                db.execute("DELETE FROM mail WHERE thread = ?1", [&thread])?;
            }
        }
        store::sweep(db)?;
        let mut statement = db.prepare("SELECT id FROM mail")?;
        statement
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    fetch::sweep(run, &held);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_clock_that_ran_ahead_means_the_mac_slept() {
        assert!(!woke(Duration::from_secs(2), Duration::from_secs(1)));
        assert!(woke(Duration::from_hours(1), Duration::from_secs(1)));
        assert!(!woke(Duration::from_secs(0), Duration::from_mins(1)));
    }
}
