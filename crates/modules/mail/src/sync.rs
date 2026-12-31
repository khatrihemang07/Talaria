//! Keeping what is held in step with the mailbox.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use talaria_core::{AppError, SettingValue};

use crate::run::{Headers, Run, backoff};
use crate::service::{Fault, Letter};
use crate::store::Kind;
use crate::{fetch, marks, place, record, statements, store};

/// Conversations quiet for longer than this are dropped.
pub(crate) const DAYS: i64 = 30;
/// How far the wall clock must run ahead of the running time to mean the Mac slept.
const SLEPT: Duration = Duration::from_secs(30);
/// The longest between two looks, so that a sleep of the Mac is soon noticed.
const LOOK: Duration = Duration::from_secs(30);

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

/// How often the user wants Gmail checked.
fn interval(run: &Run) -> Duration {
    let minutes = match run.ctx.settings().remove("frequency") {
        Some(SettingValue::Text(text)) => text.parse().unwrap_or(5),
        _ => 5,
    };
    Duration::from_secs(minutes * 60)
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
        if slept {
            // The others wait by the running time, which stood still.
            run.look_again();
        }
        if !run.connected() {
            last = None;
            return run.nap();
        }
        let interval = interval(run);
        let wait_after = |failures: u32| {
            if failures == 0 {
                interval
            } else {
                backoff(run.setup.pace.retry, failures - 1, interval)
            }
        };
        let asked = run
            .memory(|m| std::mem::take(&mut m.check_now))
            .unwrap_or_default();
        statements::news(run);
        if asked || slept || last.is_none_or(|at| at.elapsed() >= wait_after(failures)) {
            failures = if check_now(run) {
                0
            } else {
                failures.saturating_add(1)
            };
            last = Some(Instant::now());
        }
        let left = last.map_or(Duration::ZERO, |at| {
            wait_after(failures).saturating_sub(at.elapsed())
        });
        let mut next = left.min(LOOK).min(run.nap());
        // What `statements::news` waits for is a time on Mail's clock, which can be set
        // forward: while one waits, which is about a minute, the clock is looked at often.
        if matches!(run.memory(|m| m.statement_due), Ok(Some(_))) {
            next = next.min(run.tick());
        }
        next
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
    let load = run.load_number();
    let mut seen = HashSet::new();
    for id in history.threads {
        if run.stopped() {
            return Ok(());
        }
        if seen.insert(id.clone()) {
            patiently(run, || refresh(run, &id, load))?;
        }
    }
    if run.stopped() {
        return Ok(());
    }
    run.set_meta("history", Some(&history.now))?;
    prune(run, None)?;
    Ok(())
}

/// How often in a row Google may ask to slow down before a check gives up.
const TOO_FAST: u32 = 10;
/// How long a wait goes on before looking whether Mail was stopped.
const GLANCE: Duration = Duration::from_millis(100);

/// Waits until another conversation may be asked for. `false` when Mail was stopped meanwhile.
fn wait_for_room(run: &Run) -> bool {
    loop {
        if run.stopped() {
            return false;
        }
        let wait = run.service.room();
        if wait.is_zero() {
            return true;
        }
        std::thread::sleep(wait.min(GLANCE));
    }
}

/// Asks at the pace Gmail allows. When it still says that this was too fast, it is asked again
/// later, without giving up what has been done.
fn patiently<T>(run: &Run, mut ask: impl FnMut() -> Result<T, Trouble>) -> Result<T, Trouble> {
    let mut told = 0;
    loop {
        if !wait_for_room(run) {
            return Err(Trouble::Mailbox(Fault::Offline));
        }
        match ask() {
            Err(Trouble::Mailbox(Fault::TooFast)) if told < TOO_FAST => told += 1,
            other => return other,
        }
    }
}

/// During a load, which can take long: takes in what changed meanwhile, such as new mail.
fn catch_up(run: &Run, load: i64, seen: &mut BTreeSet<String>) -> Result<(), Trouble> {
    let Some(since) = run.meta("history")? else {
        return Ok(());
    };
    // Gone, or not to be had just now: the check after the load sees to it.
    let Ok(Some(history)) = run.service.history(&since) else {
        return Ok(());
    };
    let changed: BTreeSet<String> = history.threads.into_iter().collect();
    for id in changed {
        patiently(run, || refresh(run, &id, load))?;
        seen.insert(id);
    }
    run.set_meta("history", Some(&history.now))?;
    run.changed();
    Ok(())
}

/// Loads every conversation of the last 30 days, the newest first. One cut short carries on where
/// it was.
fn load(run: &Run) -> Result<(), Trouble> {
    let load = if let Some(start) = run.meta("load_history")? {
        if run.meta("history")?.is_none() {
            run.set_meta("history", Some(&start))?;
        }
        run.load_number()
    } else {
        // Asked first, so that what changes during the load is caught by the next check.
        let start = run.service.now()?;
        let load = run.load_number() + 1;
        run.set_meta("load", Some(&load.to_string()))?;
        run.set_meta("history", Some(&start))?;
        run.set_meta("load_history", Some(&start))?;
        load
    };
    let mut seen = BTreeSet::new();
    let mut page: Option<String> = None;
    let mut caught_up = Instant::now();
    loop {
        let (ids, next) = patiently(run, || Ok(run.service.list(page.as_deref())?))?;
        for id in ids {
            if run.stopped() {
                return Ok(());
            }
            let asked = run.memory(|m| std::mem::take(&mut m.check_now))?;
            if asked || caught_up.elapsed() >= interval(run) {
                catch_up(run, load, &mut seen)?;
                caught_up = Instant::now();
            }
            let held = run.db(|db| {
                db.query_row(
                    "SELECT COUNT(*) FROM mail WHERE thread = ?1 AND load = ?2",
                    (&id, load),
                    |r| r.get::<_, i64>(0),
                )
            })?;
            if held == 0 {
                patiently(run, || refresh(run, &id, load))?;
            }
            seen.insert(id);
            let have = u32::try_from(seen.len()).unwrap_or(u32::MAX);
            run.memory(|m| {
                m.have = have;
                // It goes on, so nothing is wrong any more.
                m.behind = None;
            })?;
            if have % 10 == 0 {
                run.changed();
            }
        }
        page = next;
        if page.is_none() {
            break;
        }
    }
    gone(run, &seen)?;
    prune(run, Some(&seen))?;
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
    let address = run.known_address().map(|a| a.to_lowercase());
    let statement = run.db(|db| {
        let all = db.unchecked_transaction()?;
        let held = store::thread(&all, id)?;
        let was_in = held.iter().any(|l| l.has(marks::INBOX));
        let statement = recent
            && letters
                .iter()
                .any(|l| !held.iter().any(|h| h.id == l.id) && statements::brings(l));
        all.execute(
            "DELETE FROM mail WHERE thread = ?1 AND id NOT LIKE 'local-%'",
            [id],
        )?;
        if recent {
            for letter in &letters {
                store::put(&all, letter, load)?;
            }
        }
        let mut restoring = false;
        for entry in store::outbox(&all)? {
            restoring |= entry.kind == Kind::Restore && entry.target == id;
            match entry.kind {
                Kind::Archive if entry.target == id => store::label(&all, id, "INBOX", false)?,
                Kind::ToInbox if entry.target == id => store::label(&all, id, "INBOX", true)?,
                Kind::Trash if entry.target == id => store::label(&all, id, marks::TRASH, true)?,
                Kind::Read | Kind::Star | Kind::Unread | Kind::Inbox
                    if entry.payload.thread == id =>
                {
                    if let Some((label, on)) = marks::label_of(&entry)
                        && let Some(mut letter) = store::one(&all, &entry.target)?
                    {
                        letter.labels.retain(|l| l != label);
                        if on {
                            letter.labels.push(label.into());
                        }
                        store::set_labels(&all, &letter)?;
                    }
                }
                _ => {}
            }
        }
        // Its record follows what is shown now. One that only left the 30 days, or that is on
        // its way back from the trash, is not gone from sight.
        if let Some(address) = &address
            && (recent || letters.is_empty())
            && !restoring
        {
            place::arrived(&all, address, id)?;
            let now = store::thread(&all, id)?;
            // Archived in Gmail itself, so it is dealt with.
            if was_in && !now.is_empty() && !now.iter().any(|l| l.has(marks::INBOX)) {
                place::dealt_with(&all, address, id)?;
            }
        }
        all.commit()?;
        Ok(statement)
    })?;
    if statement {
        statements::came(run);
    }
    Ok(())
}

/// Fetches the headers of one mail that is held without knowing whether it was sent to many,
/// at loading's pace and apart from it. One whose words say how to leave a list needs none.
pub(crate) fn headers_worker() -> impl FnMut(&Arc<Run>) -> Duration + Send {
    // What was written when a look found none: until more is, there is none to find.
    let mut none_at = None;
    // Until when Gmail is left alone after it did not answer.
    let mut held_off: Option<Instant> = None;
    move |run| {
        let left = held_off.map_or(Duration::ZERO, |until| {
            until.saturating_duration_since(Instant::now())
        });
        if !left.is_zero() {
            return left.min(run.nap());
        }
        let Ok(at) = run.changes() else {
            return run.tick();
        };
        if none_at == Some(at) {
            return run.nap();
        }
        let tick = run.tick();
        let Ok(unmarked) = run.db(store::unmarked) else {
            return tick;
        };
        let now = run.now();
        let count = u32::try_from(unmarked.len()).unwrap_or(u32::MAX);
        let Ok((looked, done)) = run.memory(|m| {
            let done = count == 0 && m.headers.total > 0;
            if count == 0 {
                m.headers = Headers::default();
            }
            m.headers.left = count;
            m.headers.total = m.headers.total.max(count);
            if count > 0 {
                m.headers.heard.get_or_insert(now);
            }
            (m.headers.looked.clone(), done)
        }) else {
            return tick;
        };
        // The interface shows how far this is, and which mails a person wrote.
        let marked = || {
            if count > 1 && count % 10 == 1 {
                run.changed();
            }
        };
        if done {
            run.changed();
        }
        for id in unmarked.iter().filter(|id| !looked.contains(*id)) {
            let Ok(mail) = run.db(|db| store::one(db, id)) else {
                return tick;
            };
            let listed = mail.is_some_and(|m| m.said().to_lowercase().contains("unsubscribe"));
            let kept = if listed {
                run.db(|db| store::mark_bulk(db, id, true))
            } else {
                run.memory(|m| {
                    m.headers.looked.insert(id.clone());
                })
            };
            if kept.is_err() || run.stopped() {
                return tick;
            }
            if listed {
                marked();
                return Duration::from_millis(1);
            }
        }
        let Some(id) = unmarked.first() else {
            none_at = Some(at);
            return run.nap();
        };
        // Said when it turns: reading shows that it waits for Gmail.
        let unanswered = |yes| {
            let was = run.memory(|m| std::mem::replace(&mut m.headers.unanswered, yes));
            if was.is_ok_and(|was| was != yes) {
                run.changed();
            }
        };
        if run.known_address().is_none() || run.meta("signed_out").ok().flatten().is_some() {
            unanswered(true);
            return run.nap();
        }
        let wait = run.service.room();
        if !wait.is_zero() {
            return wait;
        }
        let later = run.setup.pace.retry.saturating_mul(30);
        let Ok(bulk) = run.service.bulk(id) else {
            unanswered(true);
            held_off = Some(Instant::now() + later);
            return later.min(run.nap());
        };
        if run
            .db(|db| store::mark_bulk(db, id, bulk.unwrap_or(false)))
            .is_err()
        {
            held_off = Some(Instant::now() + later);
            return later.min(run.nap());
        }
        unanswered(false);
        let _ = run.memory(|m| m.headers.heard = Some(now));
        marked();
        Duration::from_millis(1)
    }
}

/// A full load found no trace of these, though they are not old: trashed or deleted in Gmail.
fn gone(run: &Run, seen: &BTreeSet<String>) -> Result<(), AppError> {
    let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
        return Ok(());
    };
    let cutoff = cutoff(run) / 1000;
    run.db(|db| {
        let waiting: HashSet<String> = store::outbox(db)?
            .into_iter()
            .flat_map(|e| [e.target, e.payload.thread, e.payload.gmail_thread])
            .collect();
        for mut r in record::all(db, &address)? {
            let missing = !seen.contains(&r.thread) && !waiting.contains(&r.thread);
            if missing && !r.trashed && r.at >= cutoff && !r.thread.starts_with("local-") {
                r.trashed = true;
                record::put(db, &address, &r)?;
            }
        }
        Ok(())
    })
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
    run.memory(|_| fetch::sweep(run, &held))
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
