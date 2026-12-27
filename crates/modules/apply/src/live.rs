//! The attempt under way, as far as it is only in memory, and the writing down of how each
//! attempt ended, whatever ended it.

use std::time::Instant;

use rusqlite::Connection;

use crate::line;
use crate::messages;
use crate::run::Memory;
use crate::store::{self, Ended, Event, Job};
use crate::types::{ApplyBusyWith, ApplyState};

/// What is held about the attempt under way. Pictures of it are never written down, but for the
/// last of each page after the session acted on it.
#[derive(Default)]
pub(crate) struct Live {
    /// The attempt whose end is not written yet: job and session.
    open: Option<(i64, u32)>,
    /// The user ended it.
    pub by_user: bool,
    /// The agent's latest sentence.
    pub words: Option<String>,
    picture: Option<Vec<u8>>,
    /// How many pictures there were, over every attempt, so that a new one is told apart.
    taken: u32,
    page: u32,
    /// The picture of a page after an action, until the page is left.
    after: Option<(u32, Vec<u8>)>,
    /// The job whose attempt ended last.
    pub ended: Option<i64>,
    /// When the attempt began, by the engine's clock and by one that only goes forward.
    since: Option<(i64, Instant)>,
    /// What AI has cost this attempt so far, as far as it is not written down.
    pub usd: Option<f64>,
    /// What is waited for.
    pub busy: ApplyBusyWith,
    /// When something new was last shown: a doing, words or a page.
    shown: Option<Instant>,
}

impl Live {
    /// A new attempt at a job.
    pub fn begin(&mut self, job: i64, session: u32, now: i64) {
        *self = Self {
            open: Some((job, session)),
            since: Some((now, Instant::now())),
            shown: Some(Instant::now()),
            taken: self.taken,
            ended: self.ended,
            ..Self::default()
        };
    }

    /// Whether this is the attempt under way.
    pub fn is_of(&self, job: i64, session: u32) -> bool {
        self.open == Some((job, session))
    }

    /// Something new was just shown.
    pub fn showed(&mut self) {
        self.shown = Some(Instant::now());
    }

    /// Waited for from now on, with something just shown.
    pub fn busy_with(&mut self, what: ApplyBusyWith) {
        self.busy = what;
        self.showed();
    }

    /// How long ago that was.
    pub fn quiet(&self) -> u32 {
        self.shown.map_or(0, |at| {
            u32::try_from(at.elapsed().as_secs()).unwrap_or(u32::MAX)
        })
    }

    /// The job under way and how long its attempt has taken. A clock that is set, or stands
    /// still as the Sandbox's does, changes nothing about it.
    pub fn elapsed(&self) -> Option<(i64, i64)> {
        let (job, _) = self.open?;
        let (_, from) = self.since?;
        Some((job, i64::try_from(from.elapsed().as_secs()).unwrap_or(0)))
    }

    /// The moment it is for the job under way: when its attempt began, and the time passed.
    pub fn moment(&self, job: i64) -> Option<i64> {
        let (id, passed) = self.elapsed()?;
        let (began, _) = self.since?;
        (id == job).then_some(began + passed)
    }

    /// The latest picture and its number; 0 and none before the first of an attempt.
    pub fn picture(&self) -> (u32, Option<&[u8]>) {
        match &self.picture {
            Some(picture) => (self.taken, Some(picture)),
            None => (0, None),
        }
    }

    pub fn show(&mut self, picture: &[u8]) {
        self.taken += 1;
        self.picture = Some(picture.to_vec());
    }

    /// The picture of the whole filled page is kept: what was seen of it is not needed.
    pub fn filled(&mut self) {
        self.after = None;
    }

    /// The session is on this page now. Gives the picture from after of the one it left.
    pub fn turn_to(&mut self, page: u32) -> Option<(u32, Vec<u8>)> {
        if self.page == page {
            return None;
        }
        self.page = page;
        self.after.take()
    }

    /// The session acted on the page, which looks like this now.
    pub fn acted(&mut self, picture: Vec<u8>) {
        self.show(&picture);
        if self.page > 0 {
            self.after = Some((self.page, picture));
        }
    }
}

/// Writes how the latest attempt of a job ended, unless that is written. `at` is when it did.
pub(crate) fn end(
    db: &Connection,
    job: &Job,
    hold: Option<&str>,
    at: i64,
    by_user: bool,
) -> rusqlite::Result<()> {
    let record = store::record(db, job.id, &job.company)?;
    if !record.unended {
        return Ok(());
    }
    // The line is made from the summary, which has to be up to date.
    let mut job = job.clone();
    job.sum = record.sum();
    let seconds = record.attempt_at.map_or(0, |from| (at - from).max(0));
    // The job stands as sent again, but this attempt sent nothing.
    let (state, stop) = if job.removed || record.taken_back {
        (ApplyState::Stopped, None)
    } else {
        (job.state, job.stop)
    };
    let ended = Ended {
        state,
        stop,
        line: if record.taken_back {
            "You stopped it before it was sent again".into()
        } else {
            line::ended(&job, hold)
        },
        by_user,
        seconds: u32::try_from(seconds).unwrap_or(u32::MAX),
    };
    store::add(db, job.id, at, &Event::Ended(ended)).map(drop)
}

/// Run at the end of every transaction: works out the summaries, and writes the attempt's end
/// once its job runs no more. One place for every way an attempt can end.
pub(crate) fn settle(db: &Connection, memory: &mut Memory, now: i64) -> rusqlite::Result<()> {
    store::summarise(db)?;
    let Some((id, session)) = memory.live.open else {
        return Ok(());
    };
    let job = store::job(db, id)?;
    let goes_on = job
        .as_ref()
        .is_some_and(|j| !j.removed && j.state == ApplyState::Running && j.attempt == session);
    if goes_on {
        return Ok(());
    }
    let now = memory.live.moment(id).unwrap_or(now);
    memory.live.open = None;
    memory.live.ended = Some(id);
    // Nobody is shown the page of an attempt that is over.
    memory.live.picture = None;
    if let Some((page, picture)) = memory.live.after.take() {
        store::keep_picture_after(db, id, page, &picture)?;
    }
    if let Some(job) = job {
        let hold = memory.hold.as_ref().map(|h| h.reason.as_str());
        end(db, &job, hold, now, memory.live.by_user)?;
        // What the session was never given is said to the job as it stands now.
        messages::undelivered(db, memory, id, now)?;
        store::summarise(db)?;
    }
    Ok(())
}
