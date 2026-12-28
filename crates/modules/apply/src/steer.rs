//! Steering the queue: starting, ordering, changing and stopping jobs.

use rusqlite::Connection;
use talaria_core::{AppError, Change};

use crate::actions::{self, Undo, about, change, counted, halt, try_at_once};
use crate::line;
use crate::proof;
use crate::run::{self, Memory, Run};
use crate::store::{self, Event, Job};
use crate::types::{
    ApplyChangeInput, ApplyCompanyInput, ApplyReorderInput, ApplyStartInput, ApplyState, ApplyStop,
};
use crate::views;

/// The longest company name taken.
const NAME: usize = 200;

/// Whether a job still waits for its turn, or to be started.
fn waiting(job: &Job) -> bool {
    matches!(job.state, ApplyState::Ready | ApplyState::Queued)
}

pub(crate) fn start(run: &Run, input: &ApplyStartInput) -> Result<Change, AppError> {
    let now = run.now();
    run.memory(try_at_once)?;
    let (started, paused) = run.with(|db, memory| {
        let jobs = store::jobs(db)?;
        let mut chosen: Vec<Job> = if input.ids.is_empty() {
            // Never one that was sent: a second application is started by its own name.
            jobs.into_iter()
                .filter(|j| j.state == ApplyState::Ready && !j.again && j.applied.is_none())
                .collect()
        } else {
            let asked: Vec<Job> = jobs
                .into_iter()
                .filter(|j| input.ids.contains(&j.key()))
                .collect();
            if asked.len() < input.ids.len() || asked.iter().any(|j| j.state != ApplyState::Ready) {
                return Ok((Err("Only a job that is ready can be started."), false));
            }
            asked
        };
        chosen.sort_by_key(Job::rank);
        for job in &mut chosen {
            actions::acted_on(db, job.id)?;
            // Starting one by hand is the user's own word for this attempt. (Read after the
            // act was counted, which may have changed it.)
            if actions::second(db, job)? {
                job.twice = true;
            }
            // What an attempt the user stopped left open is asked anew.
            if job.again {
                store::add(db, job.id, now, &Event::Cleared)?;
            }
            job.tailor_anew();
            job.state = ApplyState::Queued;
            job.again = false;
            job.stop = None;
            job.why = String::new();
            job.fresh = false;
            job.faults = 0;
            job.at = now;
            job.order = store::next_order(db)?;
            store::save(db, job)?;
        }
        for one in &chosen {
            if let Some(job) = store::job(db, one.id)?
                && job.state == ApplyState::Queued
            {
                run::rivals(db, memory, &job, now)?;
            }
        }
        let paused = store::meta(db, "paused")?.is_some();
        Ok((Ok(chosen), paused))
    })?;
    let started = started.map_err(AppError::validation)?;
    let jobs = counted(started.len(), "job");
    let mut message = match started.len() {
        0 => return Err(AppError::validation("There is nothing to start.")),
        _ => format!("Started {jobs}."),
    };
    match started.iter().filter(|j| j.applied.is_some()).count() {
        0 => {}
        _ if started.len() == 1 => message.push_str(" This is a second application."),
        1 => message.push_str(" 1 of them is a second application."),
        n => {
            message = format!("{message} {n} of them are second applications.");
        }
    }
    if paused {
        message.push_str(" The queue is paused.");
    }
    Ok(match started.as_slice() {
        [one] => about(message, "Started", one),
        _ => change(message, "Started", jobs),
    })
}

pub(crate) fn reorder(run: &Run, input: &ApplyReorderInput) -> Result<Change, AppError> {
    let places = [input.before.is_some(), input.after.is_some(), input.first];
    if places.iter().filter(|p| **p).count() > 1 {
        return Err(AppError::validation("Say one place to move it to."));
    }
    let moved = views::one(run, &input.id)?;
    if !waiting(&moved) {
        return Err(AppError::validation(
            "Only a job that is ready or in line can be moved.",
        ));
    }
    let token = run.with(|db, _| {
        let mut stage: Vec<Job> = store::jobs(db)?
            .into_iter()
            .filter(|j| j.state == moved.state)
            .collect();
        stage.sort_by_key(line::turn);
        let places: Vec<i64> = {
            let mut ranks: Vec<i64> = stage.iter().map(Job::rank).collect();
            ranks.sort_unstable();
            ranks
        };
        let was: Vec<(i64, i64)> = stage.iter().map(|j| (j.id, j.order)).collect();
        let Some(from) = stage.iter().position(|j| j.id == moved.id) else {
            return Ok(None);
        };
        let job = stage.remove(from);
        let at = |key: &str| stage.iter().position(|j| j.key() == key);
        let to = match (&input.before, &input.after) {
            _ if input.first => Some(0),
            (Some(before), _) => at(before),
            (None, Some(after)) => at(after).map(|n| n + 1),
            (None, None) => Some(stage.len()),
        };
        let Some(to) = to else {
            return Ok(None);
        };
        stage.insert(to, job);
        for (job, place) in stage.iter_mut().zip(places) {
            job.order = place;
            // The user's order comes before a turn that failed.
            job.faults = 0;
            store::save(db, job)?;
        }
        store::keep_undo(db, &Undo::Order { was }).map(Some)
    })?;
    let token =
        token.ok_or_else(|| AppError::validation("A job is moved among those of its stage."))?;
    Ok(Change {
        undo: Some(format!("u{token}")),
        ..about("Moved.", "Reordered", &moved)
    })
}

/// Sets the options of a job that has not been started on.
pub(crate) fn options(run: &Run, input: ApplyChangeInput) -> Result<Change, AppError> {
    let before = views::one(run, &input.id)?;
    if !waiting(&before) {
        return Err(AppError::validation(
            "Only a job that is ready or in line can be changed.",
        ));
    }
    if let Some(resume) = &input.resume
        && !run
            .db(store::profile)?
            .resumes
            .iter()
            .any(|r| r.id == *resume)
    {
        return Err(AppError::not_found("That resume is not here."));
    }
    let now = run.now();
    let changed = run.with(|db, _| {
        // Read again under the lock: the queue may have taken it meanwhile.
        let Some(before) = store::job(db, before.id)?.filter(|j| !j.removed && waiting(j)) else {
            return Ok(None);
        };
        let mut job = before.clone();
        // A resume the user chose is sent as it is.
        let tailor = input.tailor && input.resume.is_none();
        let other_resume = job.resume != input.resume || job.tailor != tailor;
        // What was approved is what was seen.
        job.approved &= !other_resume && job.review == input.review;
        if other_resume {
            job.made = None;
            job.unmade = None;
        }
        job.review = input.review;
        job.tailor = tailor;
        job.resume = input.resume;
        job.at = now;
        store::save(db, &job)?;
        let undo = Undo::Options {
            id: before.id,
            acts: store::acts(db, before.id)?,
            before: Box::new(before),
        };
        store::keep_undo(db, &undo).map(|token| Some((job, token)))
    })?;
    let (job, token) = changed
        .ok_or_else(|| AppError::validation("Its turn has begun: it can no longer be changed."))?;
    Ok(Change {
        undo: Some(format!("u{token}")),
        ..about("Saved.", "Changed", &job)
    })
}

pub(crate) fn company_save(run: &Run, input: &ApplyCompanyInput) -> Result<Change, AppError> {
    let company = input.company.trim();
    if company.is_empty() || company.chars().count() > NAME {
        return Err(AppError::validation("Write the company's name."));
    }
    let mut job = views::one(run, &input.id)?;
    let now = run.now();
    job = run.with(|db, _| {
        // Read again under the lock: a session may be writing to it.
        if let Some(fresh) = store::job(db, job.id)? {
            job = fresh;
        }
        job.company = company.into();
        job.company_set = true;
        job.at = now;
        store::save(db, &job)?;
        Ok(job)
    })?;
    Ok(about("Saved.", "Company corrected", &job))
}

/// Ends one job's turn. It waits to be started again, unless a last click may have been made:
/// then it may have been sent, and it waits for the user's word like any such job.
pub(crate) fn stop(run: &Run, id: &str) -> Result<Change, AppError> {
    let number = views::number(id)?;
    let now = run.moment(number);
    let stopped = run.with(|db, memory| stop_in(db, memory, number, now))?;
    let (job, clicked) = stopped
        .ok_or_else(|| AppError::validation("That job is not running or in line any more."))?;
    // Without a last click, only a second application given back is applied or stopped.
    let message = if !clicked && job.state != ApplyState::Ready {
        actions::stands_said(run, &job)
    } else {
        stopped_message(&job, clicked).into()
    };
    Ok(actions::about(message, "Stopped", &job))
}

/// What [`stop_in`] did, for the user.
pub(crate) fn stopped_message(job: &Job, clicked: bool) -> &'static str {
    if clicked {
        "Stopped. The last click was made, so it may have been sent."
    } else if !job.again {
        "Moved back to Ready."
    } else {
        "Stopped. It waits until you start it again."
    }
}

/// [`stop`] under a lock that is held. `None` for a job that is not running or in line;
/// otherwise it and whether a last click was made.
pub(crate) fn stop_in(
    db: &Connection,
    memory: &mut Memory,
    number: i64,
    now: i64,
) -> rusqlite::Result<Option<(Job, bool)>> {
    let Some(mut job) = store::job(db, number)?.filter(|j| !j.removed) else {
        return Ok(None);
    };
    if !matches!(job.state, ApplyState::Running | ApplyState::Queued) {
        return Ok(None);
    }
    // Read under the same lock a click is written under, so none slips between.
    let clicked = store::record(db, job.id, &job.company)?.clicked;
    let running = job.state == ApplyState::Running;
    halt(memory, job.id);
    job.approved = false;
    // The word for a second application ends with the user's Stop.
    job.twice = false;
    let record = store::record(db, job.id, &job.company)?;
    if let Some(sentence) = proof::after_the_click(&job, &record) {
        run::applied(db, memory, &mut job, &sentence, now)?;
    } else if clicked {
        let untold = store::meta(db, "tell")?;
        run::stop(db, memory, &mut job, ApplyStop::Unclear, now)?;
        // They know: they stopped it.
        store::set_meta(db, "tell", untold.as_deref())?;
        job.by_user = true;
        job.why = "You stopped it after the last click, so it may have been sent".into();
    } else if actions::take_back_second(db, &mut job, now)? {
        memory.closing.push(job.space());
    } else {
        job.state = ApplyState::Ready;
        job.stop = None;
        job.why = String::new();
        // One that never ran is only moved back.
        job.again = running || job.sum.attempts > 0;
        job.at = now;
        job.page_open = false;
        memory.closing.push(job.space());
    }
    store::save(db, &job)?;
    Ok(Some((job, clicked)))
}
