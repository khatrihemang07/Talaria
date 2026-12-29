//! Jobs of earlier versions hold the posting's page as it came. Their text is cleaned once, one
//! at a time, when nothing runs: no page is opened for it.

use std::sync::Arc;
use std::thread;

use crate::reach::{Brief, Halt};
use crate::reading;
use crate::run::{self, Run};
use crate::store::{self, Event, Job};
use crate::types::{ApplyCostOn, ApplyMissing};

/// How often a job's text is given before it is left as it is.
const TRIES: u32 = 2;

/// The next job whose text was never read into sections.
fn next(run: &Run, db: &rusqlite::Connection) -> rusqlite::Result<Option<(Job, Brief)>> {
    for job in store::jobs(db)? {
        let kept = reading::kept(db, job.id)?.unwrap_or_default();
        if !job.read || kept.reading.is_some() || kept.tries >= TRIES {
            continue;
        }
        let brief = run::brief(run, db, &job)?;
        if !brief.description.trim().is_empty() {
            return Ok(Some((job, brief)));
        }
    }
    Ok(None)
}

/// Cleans one job's text beside the queue, if none is being cleaned.
pub(crate) fn start(run: &Arc<Run>) {
    let found = run.with(|db, memory| {
        // A paused queue asks AI for nothing.
        if store::meta(db, "paused")?.is_some()
            || memory.cleaning.is_some()
            || memory.clean_off
            || memory
                .lacks
                .as_ref()
                .is_none_or(|l| l.contains(&ApplyMissing::Ai))
        {
            return Ok(None);
        }
        let Some((job, mut brief)) = next(run, db)? else {
            return Ok(None);
        };
        // Counted before it is asked, so that a crash cannot make it ask for ever.
        let mut kept = reading::kept(db, job.id)?.unwrap_or_default();
        kept.tries += 1;
        reading::keep(db, job.id, &kept)?;
        // A request is counted from the first try.
        brief.attempt = brief.attempt.max(1);
        let halt = Halt::default();
        memory.cleaning = Some(halt.clone());
        Ok(Some((job.id, brief, halt)))
    });
    let Ok(Some((id, brief, halt))) = found else {
        return;
    };
    let run = run.clone();
    thread::spawn(move || {
        let cleaned = run.reach.clean(&brief, &halt);
        if halt.halted() {
            return;
        }
        let _ = run.with(|db, memory| {
            memory.cleaning = None;
            let posting = match &cleaned {
                Ok(Some(posting)) => posting,
                // Nothing here can: it did not count.
                Ok(None) => {
                    memory.clean_off = true;
                    let mut kept = reading::kept(db, id)?.unwrap_or_default();
                    kept.tries = kept.tries.saturating_sub(1);
                    return reading::keep(db, id, &kept);
                }
                // With AI or the network down, the others are not asked for either.
                Err(error) => {
                    memory.clean_off |= run::of_the_world(error);
                    return Ok(());
                }
            };
            let job = store::job(db, id)?.filter(|j| !j.removed);
            let (Some(mut job), Some(mut read)) = (job, posting.reading.clone()) else {
                return Ok(());
            };
            if let Some(usd) = posting.usd {
                let on = ApplyCostOn::Reading;
                store::add(db, id, run.now(), &Event::Cost { on, usd })?;
            }
            read.original.clone_from(&brief.description);
            read.mark(&mut job);
            let mut kept = reading::kept(db, id)?.unwrap_or_default();
            kept.reading = Some(read);
            kept.cleaned = true;
            reading::keep(db, id, &kept)?;
            store::save(db, &job)
        });
        run.changed();
        run.ring();
    });
}
