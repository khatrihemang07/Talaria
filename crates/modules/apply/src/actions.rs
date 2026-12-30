//! What the user asks for.

use std::fmt::Write;
use std::fs;
use std::sync::Arc;
use std::thread;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{AppError, Change, ItemRef};

use crate::heard;
use crate::list;
use crate::logins::{Saved, Signup, Vault, write_private};
use crate::messages;
use crate::posting;
use crate::profile::{Fact, Profile, Resume};
use crate::run::{self, Memory, Run};
use crate::steer;
use crate::store::{self, Answer, Event, Job};
use crate::types::{
    ApplyAddInput, ApplyAnswerInput, ApplyBasis, ApplyConflict, ApplyFactInput, ApplyIdInput,
    ApplyImportInput, ApplyLimits, ApplyPickInput, ApplyResumeAddInput, ApplyResumeInput,
    ApplyScope, ApplyState, ApplyStop,
};
use crate::views::{self, IMPORT};

const TEXT_LIMIT: usize = 5000;
const PDF_LIMIT: usize = 10 * 1024 * 1024;

/// What can be taken back, as `apply.db` keeps it.
#[derive(Serialize, Deserialize)]
pub(crate) enum Undo {
    Job {
        id: i64,
        before: Box<Job>,
        /// How the action left it; anything else since means it is too late.
        after: (ApplyState, Option<ApplyStop>, bool),
        /// The job's [`store::acts`] then: once it has moved on, it is too late.
        #[serde(default)]
        acts: u32,
    },
    Profile {
        before: Box<Profile>,
        /// The user's change this was; a later one must be taken back first.
        change: i64,
        /// The sign-ins before are in `logins.json`.
        sheet: bool,
    },
    /// The places the jobs of a stage had, as `(job, place)`.
    Order { was: Vec<(i64, i64)> },
    /// A job's options as they were.
    Options {
        id: i64,
        before: Box<Job>,
        #[serde(default)]
        acts: u32,
    },
    /// A mail as it was, and where the action left it.
    Mail {
        id: i64,
        before: Box<heard::Kept>,
        after: (heard::Place, bool),
    },
}

pub(crate) fn change(message: impl Into<String>, title: &str, detail: impl Into<String>) -> Change {
    Change {
        message: message.into(),
        undo: None,
        title: title.into(),
        detail: detail.into(),
        item: None,
    }
}

pub(crate) fn about(message: impl Into<String>, title: &str, job: &Job) -> Change {
    Change {
        item: Some(ItemRef::new("apply", &job.key())),
        ..change(message, title, job.about())
    }
}

/// "1 job", "3 jobs".
pub(crate) fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub(crate) fn late() -> AppError {
    AppError::not_found("That can no longer be undone.")
}

fn said(text: &str, empty: &str) -> Result<String, AppError> {
    let text = text.trim();
    if text.is_empty() {
        Err(AppError::validation(empty))
    } else if text.chars().count() > TEXT_LIMIT {
        Err(AppError::validation("That is too long."))
    } else {
        Ok(text.into())
    }
}

#[allow(clippy::too_many_lines)] // One action after another.
pub(crate) fn act(run: &Arc<Run>, name: &str, value: Value) -> Result<Change, AppError> {
    // Every act on a job counts, whatever it does: what the agent asked and what the user wrote
    // before it hold no longer. Writing to the job and looking at it are no such acts.
    let on = value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| views::number(id).ok())
        .filter(|_| {
            !matches!(
                name,
                "tell" | "open_browser" | "resume_open" | "reorder" | "company_save"
            )
        });
    // Counted before it is done, so that what it keeps to be undone holds from here on. Acts are
    // one at a time, so nothing is written to the job in between.
    if let Some(job) = on {
        run.db(|db| acted_on(db, job))?;
    }
    let changed = match name {
        "add" => add(run, read(value)?),
        "start" => steer::start(run, &read(value)?),
        "reorder" => steer::reorder(run, &read(value)?),
        "change" => steer::options(run, read(value)?),
        "stop" => steer::stop(run, &read::<ApplyIdInput>(value)?.id),
        "company_save" => steer::company_save(run, &read(value)?),
        "answer" => answer(run, read(value)?),
        "tell" => messages::tell(run, read(value)?),
        "try_again" => try_again(run, &read::<ApplyIdInput>(value)?.id),
        "apply_anyway" => apply_anyway(run, &read::<ApplyIdInput>(value)?.id),
        "send" => send(run, &read::<ApplyIdInput>(value)?.id),
        "mark_applied" => take_back(run, &read::<ApplyIdInput>(value)?.id, Ending::Applied),
        "not_applying" => take_back(run, &read::<ApplyIdInput>(value)?.id, Ending::NotApplying),
        "remove" => take_back(run, &read::<ApplyIdInput>(value)?.id, Ending::Removed),
        "mail_yes" => heard::yes(run, &read::<ApplyIdInput>(value)?.id),
        "mail_other" => heard::other(run, &read(value)?),
        "mail_done" => heard::done(run, &read::<ApplyIdInput>(value)?.id),
        "open_browser" => open_browser(run, &read::<ApplyIdInput>(value)?.id),
        "resume_open" => resume_open(run, &read::<ApplyIdInput>(value)?.id),
        "pick" => pick(run, read(value)?),
        "pause" => {
            run.db(|db| store::set_meta(db, "paused", Some("1")))?;
            Ok(change(
                "Paused. A form that is being filled is still finished.",
                "Paused",
                "",
            ))
        }
        "resume" => {
            run.memory(try_at_once)?;
            run.db(|db| store::set_meta(db, "paused", None))?;
            Ok(change("The queue is running again.", "Resumed", ""))
        }
        "fact_save" => fact_save(run, read(value)?),
        "fact_remove" => fact_remove(run, &read::<ApplyIdInput>(value)?.id),
        "limits_save" => limits_save(run, read(value)?),
        "resume_add" => resume_add(run, read(value)?),
        "resume_save" => resume_save(run, read(value)?),
        "resume_remove" => resume_remove(run, &read::<ApplyIdInput>(value)?.id),
        "login_remove" => login_remove(run, &read::<ApplyIdInput>(value)?.id),
        "import" => import(run, read(value)?),
        "import_accept" => import_accept(run),
        "import_drop" => import_drop(run),
        _ => Err(AppError::not_found(format!("Auto Apply cannot {name}."))),
    };
    run.flush();
    run.ring();
    changed
}

/// A queue that waits out a fault is tried again now.
pub(crate) fn try_at_once(memory: &mut Memory) {
    if let Some(hold) = &mut memory.hold {
        hold.until = 0;
    }
}

fn new_job(link: String, address: String, input: &ApplyAddInput, now: i64) -> Job {
    Job {
        mark: crate::store::mark(),
        id: 0,
        link,
        address,
        number: None,
        title: String::new(),
        company: String::new(),
        place: String::new(),
        state: if input.start {
            ApplyState::Queued
        } else {
            ApplyState::Ready
        },
        stop: None,
        added: now,
        at: now,
        applied: None,
        review: input.review,
        approved: false,
        anyway: false,
        picked: false,
        removed: false,
        resume: input.resume.clone(),
        sent_with: None,
        sent_resume: None,
        // A resume the user chose is sent as it is.
        tailor: input.tailor && input.resume.is_none(),
        made: None,
        unmade: None,
        undescribed: false,
        rule: None,
        confirmation: None,
        read: false,
        fresh: false,
        attempt: 0,
        faults: 0,
        page_open: false,
        stopped: 0,
        by_user: false,
        why: String::new(),
        told: Vec::new(),
        before: Vec::new(),
        order: 0,
        again: false,
        company_set: false,
        reached: Vec::new(),
        same_as: None,
        rule_ours: false,
        limit: None,
        twice: false,
        pay: None,
        experience: None,
        fit: None,
        sum: store::Sum::default(),
        replies: heard::Standing::default(),
        settled_by: None,
    }
}

fn add(run: &Run, input: ApplyAddInput) -> Result<Change, AppError> {
    let links = posting::links(&input.links);
    if links.is_empty() {
        return Err(AppError::validation("There is no link in that."));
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
    run.memory(try_at_once)?;
    let (added, already) = run.with(|db, memory| {
        let mut added = Vec::new();
        let mut already = Vec::new();
        let mut all = store::all_jobs(db)?;
        for link in links {
            let address = posting::address(&link);
            if let Some(job) = list::here(&all, &address) {
                already.push(job.about());
                continue;
            }
            let mut job = new_job(link, address, &input, now);
            job.order = store::next_order(db)?;
            store::insert(db, &mut job)?;
            all.push(job.clone());
            added.push(job);
        }
        for job in &added {
            if let Some(job) = store::job(db, job.id)?
                && job.state == ApplyState::Queued
            {
                run::rivals(db, memory, &job, now)?;
            }
        }
        Ok((added, already))
    })?;
    if added.is_empty() {
        let those = if already.len() == 1 {
            "That posting is"
        } else {
            "Those postings are"
        };
        return Err(AppError::validation(format!(
            "{those} already here: {}.",
            already.join("; ")
        )));
    }
    let jobs = counted(added.len(), "job");
    let mut message = format!("Added {jobs}.");
    if !input.start {
        message.push_str(match added.len() {
            1 => " It waits in Ready.",
            _ => " They wait in Ready.",
        });
    }
    // Writing to a String cannot fail.
    let _ = match already.as_slice() {
        [] => Ok(()),
        [one] => write!(message, " 1 is already here: {one}."),
        more => write!(message, " {} are already here.", more.len()),
    };
    Ok(Change {
        item: match added.as_slice() {
            [one] => Some(ItemRef::new("apply", &one.key())),
            _ => None,
        },
        ..change(message, "Added", jobs)
    })
}

/// Queues every job that waited only for answers it now has.
fn free(db: &Connection) -> rusqlite::Result<usize> {
    let mut freed = 0;
    for mut job in store::jobs(db)? {
        if job.state == ApplyState::Stopped
            && job.stop == Some(ApplyStop::Questions)
            && store::record(db, job.id, &job.company)?.open.is_empty()
        {
            // A second application waits for the user's own Start or Try again.
            if second(db, &job)? {
                job.why = "Your answers are saved. Try again to send it a second time".into();
                store::save(db, &job)?;
                continue;
            }
            job.state = ApplyState::Queued;
            job.stop = None;
            job.why = String::new();
            store::save(db, &job)?;
            freed += 1;
        }
    }
    Ok(freed)
}

/// Closes the open questions this change to the profile answers, and frees their jobs.
fn settle(db: &Connection, before: &Profile, after: &Profile, now: i64) -> rusqlite::Result<usize> {
    for group in views::groups(db)? {
        for (job, question, _) in group.jobs {
            let value = |p: &Profile| p.find(&question, &job.company).map(|f| f.value.clone());
            let answered = value(after).filter(|v| value(before).as_ref() != Some(v));
            // What must be one of a few choices is left for the user.
            if answered.is_some() && group.options.is_empty() {
                store::add(db, job.id, now, &Event::Settled(question))?;
            }
        }
    }
    free(db)
}

/// The number of the change the user made last.
fn next_change(db: &Connection) -> rusqlite::Result<i64> {
    let change = store::number(db, "changes")? + 1;
    store::set_meta(db, "changes", Some(&change.to_string()))?;
    Ok(change)
}

fn answer(run: &Run, input: ApplyAnswerInput) -> Result<Change, AppError> {
    if input.answers.is_empty() {
        return Err(AppError::validation("There is nothing to save."));
    }
    let now = run.now();
    let groups = run.db(views::groups)?;
    let mut given = Vec::new();
    for answer in &input.answers {
        let group = groups
            .iter()
            .find(|g| g.id == answer.id)
            .ok_or_else(|| AppError::not_found("That question is not open any more."))?;
        let value = said(&answer.value, "Write an answer.")?;
        let chosen = |v: &str| group.options.iter().any(|o| o.trim() == v.trim());
        let fits = if group.many {
            value.lines().all(chosen)
        } else {
            chosen(&value)
        };
        if !group.options.is_empty() && !fits {
            return Err(AppError::validation("Choose one of the options."));
        }
        given.push((group, value, answer.scope));
    }
    let freed = run.with(|db, _| {
        let before = store::profile(db)?;
        let mut profile = before.clone();
        for (group, value, scope) in &given {
            for (job, question, page) in &group.jobs {
                let answer = Answer {
                    page: *page,
                    question: question.clone(),
                    value: value.clone(),
                    basis: ApplyBasis::You,
                    reason: None,
                    consent: false,
                };
                store::add(db, job.id, now, &Event::Answer(answer))?;
                acted_on(db, job.id)?;
            }
            if *scope == ApplyScope::Job {
                continue;
            }
            // Kept for every company that asks, when it is a company's own.
            let mut companies: Vec<Option<String>> = Vec::new();
            for (job, _, _) in &group.jobs {
                let company = (*scope == ApplyScope::Company).then(|| job.company.clone());
                if !companies.contains(&company) {
                    companies.push(company);
                }
            }
            let name = group.question.trim().trim_end_matches(['?', ':', '*']);
            for company in companies {
                profile.save(Fact {
                    id: String::new(),
                    name: name.into(),
                    value: value.clone(),
                    group: "Answers".into(),
                    company,
                    wordings: group.jobs.iter().map(|(_, q, _)| q.clone()).collect(),
                });
            }
        }
        store::save_profile(db, &profile)?;
        next_change(db)?;
        settle(db, &before, &profile, now)
    })?;
    let earlier = run.db(|db| {
        let earlier = store::meta(db, "undoable")?;
        store::set_meta(db, "undoable", None)?;
        Ok(earlier)
    })?;
    withdraw(run, earlier.as_deref());
    let detail = counted(given.len(), "question");
    let message = match freed {
        0 => "Saved.".to_string(),
        1 => "Saved. 1 job goes on.".to_string(),
        n => format!("Saved. {n} jobs go on."),
    };
    Ok(change(message, "Answered", detail))
}

/// Stopped, by itself or by the user.
fn stopped(job: &Job) -> bool {
    job.state == ApplyState::Stopped || job.state == ApplyState::Ready && job.again
}

/// Does something to a job that is stopped, and queues it.
fn queue_again(
    run: &Run,
    id: &str,
    check: impl FnOnce(&Job) -> Option<&'static str>,
    set: impl FnOnce(&Connection, &mut Job) -> rusqlite::Result<()>,
) -> Result<Job, AppError> {
    let mut job = views::one(run, id)?;
    if !stopped(&job) {
        return Err(AppError::validation("That job is not stopped."));
    }
    if let Some(reason) = check(&job) {
        return Err(AppError::validation(reason));
    }
    let now = run.now();
    run.db(|db| {
        // Starting it by hand is the user's own word for this attempt.
        if second(db, &job)? {
            job.twice = true;
        }
        set(db, &mut job)?;
        job.state = ApplyState::Queued;
        job.stop = None;
        job.again = false;
        job.why = String::new();
        job.at = now;
        store::save(db, &job)
    })?;
    Ok(job)
}

/// The user starts it over: nothing is open, and no earlier click counts.
pub(crate) fn start_over(db: &Connection, job: &mut Job, now: i64) -> rusqlite::Result<()> {
    job.picked |= job.stop == Some(ApplyStop::Pick);
    // A posting that was ruled out or closed is read again.
    if matches!(
        job.stop,
        Some(
            ApplyStop::Closed | ApplyStop::NoWay | ApplyStop::NotEligible | ApplyStop::NotApplying
        )
    ) {
        job.read = false;
    }
    job.fresh = false;
    job.approved = false;
    job.tailor_anew();
    store::add(db, job.id, now, &Event::Cleared).map(drop)
}

/// Whether a last click of this job may have gone through.
fn clicked(run: &Run, id: &str) -> Result<bool, AppError> {
    let job = views::one(run, id)?;
    run.db(|db| Ok(store::record(db, job.id, &job.company)?.clicked))
}

fn try_again(run: &Run, id: &str) -> Result<Change, AppError> {
    let now = run.now();
    let twice = clicked(run, id)?;
    let job = queue_again(run, id, |_| None, |db, job| start_over(db, job, now))?;
    let message = if twice {
        "Queued again. The last try may have gone through, so it may be sent twice."
    } else {
        "Queued again."
    };
    Ok(about(as_second(message, &job), "Trying again", &job))
}

fn apply_anyway(run: &Run, id: &str) -> Result<Change, AppError> {
    let now = run.now();
    let second = views::one(run, id)?.same_as.is_some();
    let job = queue_again(
        run,
        id,
        |job| {
            (job.stop != Some(ApplyStop::NotEligible) && job.same_as.is_none())
                .then_some("No rule stopped that job.")
        },
        |db, job| {
            // Sending the same posting again is said on its own, never by the way.
            if job.same_as.take().is_some() {
                job.twice = true;
                store::add(db, job.id, now, &Event::Cleared)?;
            } else {
                job.anyway = true;
            }
            Ok(())
        },
    )?;
    let message = if second {
        "Queued again. This may be the second application for this posting."
    } else {
        "Queued again."
    };
    Ok(about(as_second(message, &job), "Applying anyway", &job))
}

/// Says of a job that was sent before that what is queued is a second application.
fn as_second(message: &str, job: &Job) -> String {
    if job.applied.is_some() {
        format!("{message} This is a second application.")
    } else {
        message.into()
    }
}

fn send(run: &Run, id: &str) -> Result<Change, AppError> {
    let job = queue_again(
        run,
        id,
        |job| (job.stop != Some(ApplyStop::Review)).then_some("That job is not up for review."),
        |_, job| {
            job.approved = true;
            Ok(())
        },
    )?;
    Ok(about(as_second("It will be sent.", &job), "Sending", &job))
}

#[derive(Clone, Copy)]
pub(crate) enum Ending {
    Applied,
    NotApplying,
    Removed,
}

/// The three ways the user ends a job, each of which can be taken back.
fn take_back(run: &Run, id: &str, ending: Ending) -> Result<Change, AppError> {
    let before = views::one(run, id)?;
    match ending {
        Ending::Applied if before.state == ApplyState::Applied => {
            return Err(AppError::validation("That one is applied already."));
        }
        Ending::NotApplying
            if before.state == ApplyState::Applied
                || before.stop == Some(ApplyStop::NotApplying) =>
        {
            return Err(AppError::validation("There is nothing to stop."));
        }
        _ => {}
    }
    let now = run.now();
    let token = run.with(|db, memory| end_job(db, memory, &before, ending, now))?;
    let (message, title) = match ending {
        Ending::Applied => ("Marked as applied.", "Marked applied"),
        Ending::NotApplying => ("You are not applying to this job.", "Not applying"),
        Ending::Removed => ("Removed.", "Removed"),
    };
    let given_back = matches!(ending, Ending::NotApplying)
        .then(|| views::one(run, id).ok())
        .flatten()
        .filter(|job| job.stop != Some(ApplyStop::NotApplying));
    let message = match given_back {
        Some(job) => stands_said(run, &job),
        None => message.into(),
    };
    Ok(Change {
        undo: token.map(|token| format!("u{token}")),
        ..about(message, title, &before)
    })
}

/// A job that was sent before and is stopped before another last click is as it was: applied,
/// with what confirmed it. It is not left where a start would send it again.
pub(crate) fn stand_as_sent(db: &Connection, job: &mut Job, now: i64) -> rusqlite::Result<()> {
    job.state = ApplyState::Applied;
    job.stop = None;
    job.again = false;
    job.why = String::new();
    job.at = now;
    job.twice = false;
    job.approved = false;
    job.page_open = false;
    store::add(db, job.id, now, &Event::TakenBack).map(drop)
}

/// Taking back a second application gives the job back as it stood before it was asked for, as
/// long as it has made no last click. `false` when there is none to take back.
pub(crate) fn take_back_second(db: &Connection, job: &mut Job, now: i64) -> rusqlite::Result<bool> {
    let record = store::record(db, job.id, &job.company)?;
    if record.clicked {
        return Ok(false);
    }
    // One that was sent stands as sent, also once the second ended by itself and was tried
    // again.
    if job.applied.is_some() {
        stand_as_sent(db, job, now)?;
        return Ok(true);
    }
    let Some(stood) = record.stood else {
        return Ok(false);
    };
    job.state = ApplyState::Stopped;
    job.stop = stood.stop;
    job.why = stood.why;
    job.same_as = stood.same_as;
    job.again = false;
    // They know: it is their own doing.
    job.by_user = true;
    job.at = now;
    job.twice = false;
    job.approved = false;
    job.page_open = false;
    store::add(db, job.id, now, &Event::TakenBack)?;
    Ok(true)
}

/// What is said of a job that [`take_back_second`] gave back.
pub(crate) fn stands_said(run: &Run, job: &Job) -> String {
    if job.state != ApplyState::Applied {
        let unclear = job.stop == Some(ApplyStop::Unclear);
        return if unclear {
            "Stopped. It stands as before: it may have gone through.".into()
        } else {
            "Stopped. It stands as before.".into()
        };
    }
    let day = job
        .applied
        .and_then(|at| heard::named(run.local(at).get(..10)?));
    match day {
        Some(day) => format!("Stopped. It stands as sent on {day}."),
        None => "Stopped. It stands as sent.".into(),
    }
}

/// Ends a job as `ending` says, and keeps the way back. Gives the number of its undo.
pub(crate) fn end_job(
    db: &Connection,
    memory: &mut Memory,
    before: &Job,
    ending: Ending,
    now: i64,
) -> rusqlite::Result<Option<i64>> {
    let mut job = before.clone();
    // Not applying, when that takes back a second application, is no end of the job.
    let given_back = matches!(ending, Ending::NotApplying) && take_back_second(db, &mut job, now)?;
    match ending {
        Ending::NotApplying if given_back => {}
        Ending::Applied => {
            job.state = ApplyState::Applied;
            job.stop = None;
            job.again = false;
            job.applied = Some(now);
            job.why = String::new();
            job.at = now;
        }
        Ending::NotApplying => {
            job.state = ApplyState::Stopped;
            job.stop = Some(ApplyStop::NotApplying);
            job.again = false;
            job.why = String::new();
            job.at = now;
        }
        Ending::Removed => job.removed = true,
    }
    job.page_open = false;
    // However the user ends it, a word for a second application ends too.
    job.twice = false;
    halt(memory, job.id);
    memory.closing.push(job.space());
    store::save(db, &job)?;
    // Undo would bring the second application back.
    if given_back {
        return Ok(None);
    }
    store::keep_undo(
        db,
        &Undo::Job {
            id: job.id,
            before: Box::new(before.clone()),
            after: (job.state, job.stop, job.removed),
            acts: store::acts(db, job.id)?,
        },
    )
    .map(Some)
}

/// Whether a second application of the job was asked for, or the job was sent before it came to
/// wait again.
pub(crate) fn second(db: &Connection, job: &Job) -> rusqlite::Result<bool> {
    Ok(job.applied.is_some() || store::record(db, job.id, &job.company)?.stood.is_some())
}

/// A second application that waits, runs or has stopped, and has made no last click.
pub(crate) fn second_under_way(db: &Connection, job: &Job) -> rusqlite::Result<bool> {
    Ok(job.state != ApplyState::Applied
        && !store::record(db, job.id, &job.company)?.clicked
        && second(db, job)?)
}

/// An act of the user on a job, any but moving it in line or correcting the company's name: what
/// was asked or written before it holds no longer, and neither does a word for a second
/// application.
pub(crate) fn acted_on(db: &Connection, id: i64) -> rusqlite::Result<()> {
    store::acted(db, id)?;
    if let Some(mut job) = store::job(db, id)?
        && job.twice
        && second(db, &job)?
    {
        job.twice = false;
        store::save(db, &job)?;
    }
    Ok(())
}

/// Halts the session of a job the user ends.
pub(crate) fn halt(memory: &mut Memory, id: i64) {
    if let Some((running, halt)) = &memory.running
        && *running == id
    {
        halt.halt();
        memory.live.by_user = true;
    }
}

pub(crate) fn undo(run: &Run, token: &str) -> Result<Change, AppError> {
    let number: i64 = token
        .strip_prefix('u')
        .and_then(|n| n.parse().ok())
        .ok_or_else(late)?;
    let undo: Undo = run
        .db(|db| store::take_undo(db, number))?
        .ok_or_else(late)?;
    let done = match undo {
        Undo::Job {
            id,
            before,
            after,
            acts,
        } => undo_job(run, id, *before, (after, acts))?,
        Undo::Order { was } => undo_order(run, &was)?,
        Undo::Options { id, before, acts } => undo_options(run, id, &before, acts)?,
        Undo::Mail { id, before, after } => heard::undo(run, id, *before, &after)?,
        Undo::Profile {
            before,
            change: made,
            sheet,
        } => {
            if run.db(|db| store::number(db, "changes"))? != made {
                return Err(late());
            }
            if sheet {
                run.vault(|vault| {
                    let (earlier, last) = vault.kept.remove(&number).ok_or_else(late)?;
                    vault.put_back(earlier, last);
                    Ok(())
                })?;
            }
            run.db(|db| {
                store::save_profile(db, &before)?;
                store::set_meta(db, "changes", Some(&(made - 1).to_string()))
            })?;
            change("Undone.", "Undone", "Profile changed")
        }
    };
    run.db(|db| store::drop_undo(db, number))?;
    run.flush();
    run.ring();
    Ok(done)
}

/// Puts back the places of those that still wait.
fn undo_order(run: &Run, was: &[(i64, i64)]) -> Result<Change, AppError> {
    let restored = run.with(|db, _| {
        let mut restored = false;
        for &(id, order) in was {
            if let Some(mut job) = store::job(db, id)?
                && !job.removed
                && matches!(job.state, ApplyState::Ready | ApplyState::Queued)
            {
                job.order = order;
                store::save(db, &job)?;
                restored = true;
            }
        }
        Ok(restored)
    })?;
    if !restored {
        return Err(late());
    }
    Ok(change("Undone.", "Undone", "Reordered"))
}

fn undo_options(run: &Run, id: i64, before: &Job, acts: u32) -> Result<Change, AppError> {
    let now = run.now();
    let undone = run.with(|db, _| {
        if store::acts(db, id)? != acts {
            return Ok(None);
        }
        let found = store::job(db, id)?
            .filter(|j| !j.removed && matches!(j.state, ApplyState::Ready | ApplyState::Queued))
            // What an attempt has since gone with is no longer to be changed back.
            .filter(|j| j.attempt == before.attempt);
        let Some(mut job) = found else {
            return Ok(None);
        };
        job.review = before.review;
        job.tailor = before.tailor;
        job.resume.clone_from(&before.resume);
        job.made.clone_from(&before.made);
        job.unmade.clone_from(&before.unmade);
        // An approval that was withdrawn is given again only by the user looking again.
        job.approved &= before.approved;
        job.at = now;
        store::save(db, &job)?;
        acted_on(db, job.id)?;
        Ok(Some(job))
    })?;
    let job = undone.ok_or_else(late)?;
    Ok(about("Undone.", "Undone", &job))
}

fn undo_job(
    run: &Run,
    id: i64,
    mut before: Job,
    (after, acts): ((ApplyState, Option<ApplyStop>, bool), u32),
) -> Result<Change, AppError> {
    before.id = id;
    let now = run.now();
    let undone = run.with(|db, memory| {
        if store::acts(db, id)? != acts {
            return Ok(false);
        }
        let Some(job) = store::job(db, id)? else {
            return Ok(false);
        };
        let taken = store::jobs(db)?
            .iter()
            .any(|j| j.id != id && j.address == job.address);
        if (job.state, job.stop, job.removed) != after || job.removed && taken {
            return Ok(false);
        }
        // Undo gives no approval back.
        before.approved &= job.approved;
        // Not the session that was halted.
        before.attempt = job.attempt;
        // Its page was closed.
        before.page_open = false;
        // A word for a second application is not given back either.
        before.twice = false;
        store::save(db, &before)?;
        // One that waited or ran comes back as the job stood before it was asked for.
        if matches!(before.state, ApplyState::Queued | ApplyState::Running)
            && second_under_way(db, &before)?
            && take_back_second(db, &mut before, now)?
        {
            store::save(db, &before)?;
        }
        run::recover(db, memory, &mut before, now)?;
        Ok(true)
    })?;
    if undone {
        Ok(about("Undone.", "Undone", &before))
    } else {
        Err(late())
    }
}

fn open_browser(run: &Arc<Run>, id: &str) -> Result<Change, AppError> {
    let job = views::one(run, id)?;
    let (space, shown) = (job.space(), run.clone());
    // Off the module's lock: the browser may take its time.
    thread::Builder::new()
        .name("talaria-apply-show".into())
        .spawn(move || {
            if let Err(e) = shown.reach.show(&space) {
                // Nothing else waits for it; the job's steps say so.
                let now = shown.now();
                let text = e.message;
                let _ = shown.db(|db| {
                    store::add(
                        db,
                        job.id,
                        now,
                        &Event::Step {
                            text,
                            trouble: true,
                        },
                    )
                    .map(drop)
                });
                shown.changed();
            }
        })
        .map_err(|e| AppError::io("The browser could not be opened.", e))?;
    Ok(change("Opening the page.", "Opened the browser", ""))
}

fn resume_open(run: &Arc<Run>, id: &str) -> Result<Change, AppError> {
    let job = views::one(run, id)?;
    let profile = run.db(store::profile)?;
    let file = run::going(&profile, &job)
        .map(|going| going.file(run))
        .filter(|file| file.exists())
        .ok_or_else(|| AppError::not_found("That job has no resume yet."))?;
    let shown = run.clone();
    // Off the module's lock, as the browser is.
    thread::Builder::new()
        .name("talaria-apply-resume".into())
        .spawn(move || {
            if let Err(e) = shown.reach.open_file(&file) {
                let now = shown.now();
                let text = e.message;
                let _ = shown.db(|db| {
                    store::add(
                        db,
                        job.id,
                        now,
                        &Event::Step {
                            text,
                            trouble: true,
                        },
                    )
                    .map(drop)
                });
                shown.changed();
            }
        })
        .map_err(|e| AppError::io("The resume could not be opened.", e))?;
    Ok(change("Opening the resume.", "Opened the resume", ""))
}

fn pick(run: &Run, input: ApplyPickInput) -> Result<Change, AppError> {
    let company = posting::company_key(&input.company);
    let now = run.now();
    let at_company: Vec<Job> = run
        .db(store::jobs)?
        .into_iter()
        .filter(|j| j.stop == Some(ApplyStop::Pick) && j.company_key() == company)
        .collect();
    if at_company.is_empty() {
        return Err(AppError::not_found("Nothing waits to be picked there."));
    }
    if input
        .keep
        .iter()
        .any(|id| !at_company.iter().any(|j| j.key() == *id))
    {
        return Err(AppError::validation("Pick among that company's jobs."));
    }
    run.with(|db, memory| {
        for mut job in at_company.clone() {
            if input.keep.contains(&job.key()) {
                job.picked = true;
                job.state = ApplyState::Queued;
                job.stop = None;
            } else {
                // A second application that is dropped leaves the job as it stood.
                if !take_back_second(db, &mut job, now)? {
                    job.stop = Some(ApplyStop::NotApplying);
                }
                job.page_open = false;
                job.twice = false;
                memory.closing.push(job.space());
            }
            job.at = now;
            store::save(db, &job)?;
        }
        Ok(())
    })?;
    let kept = input.keep.len();
    let message = match kept {
        0 => "Not applying to any of them.".to_string(),
        n => format!("Going on with {}.", counted(n, "job")),
    };
    Ok(change(
        message,
        "Picked jobs",
        format!("{kept} of {} at {}", at_company.len(), input.company),
    ))
}

/// A change to the sign-ins that goes with one to the profile.
type Sheets = Box<dyn FnOnce(&mut Vault)>;

/// Changes the profile in a way that can be taken back, and the sign-ins with it.
fn change_profile(
    run: &Run,
    sign_ins: Option<Sheets>,
    message: &str,
    what: &str,
    work: impl FnOnce(&mut Profile) -> Result<(), AppError>,
) -> Result<Change, AppError> {
    let now = run.now();
    let earlier = run.db(|db| store::meta(db, "undoable"))?;
    let sheet = sign_ins.is_some();
    // Read and written under one lock: a session notes gaps in it too.
    let token = run.with(|db, _| {
        let before = store::profile(db)?;
        let mut after = before.clone();
        if let Err(refused) = work(&mut after) {
            return Ok(Err(refused));
        }
        store::save_profile(db, &after)?;
        let change = next_change(db)?;
        settle(db, &before, &after, now)?;
        store::keep_undo(
            db,
            &Undo::Profile {
                before: Box::new(before),
                change,
                sheet,
            },
        )
        .map(Ok)
    })??;
    if let Some(sign_ins) = sign_ins {
        run.vault(|vault| {
            let before = vault.sheet.clone();
            sign_ins(vault);
            vault.kept.insert(token, (before, vault.next));
            Ok(())
        })?;
    }
    let undo = format!("u{token}");
    run.db(|db| store::set_meta(db, "undoable", Some(&undo)))?;
    // Only the latest change can be taken back, so Undo is offered nowhere else.
    withdraw(run, earlier.as_deref());
    Ok(Change {
        undo: Some(undo),
        ..change(message, "Profile changed", what)
    })
}

/// Takes the offer of Undo from an earlier change. Without Activity there is none to take.
fn withdraw(run: &Run, token: Option<&str>) {
    if let Some(token) = token {
        let _ = run.ctx.amend(token, None, false);
    }
}

fn fact_save(run: &Run, input: ApplyFactInput) -> Result<Change, AppError> {
    let name = said(&input.name, "Say what it is.")?;
    let value = said(&input.value, "Write its value.")?;
    change_profile(run, None, "Saved.", &name.clone(), |profile| {
        if let Some(id) = &input.id
            && !profile.facts.iter().any(|f| f.id == *id)
        {
            return Err(AppError::not_found("That fact is not here any more."));
        }
        let company = input.company.filter(|c| !c.trim().is_empty());
        profile.save(Fact {
            id: input.id.unwrap_or_default(),
            name,
            value,
            group: input.group.trim().into(),
            company,
            wordings: Vec::new(),
        });
        Ok(())
    })
}

/// Takes the one with `id` out of a list.
fn remove<T>(list: &mut Vec<T>, found: impl Fn(&T) -> bool) -> Result<(), AppError> {
    let at = list
        .iter()
        .position(found)
        .ok_or_else(|| AppError::not_found("That is not here any more."))?;
    list.remove(at);
    Ok(())
}

fn fact_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let name = run
        .db(store::profile)?
        .facts
        .into_iter()
        .find(|f| f.id == id);
    let name = name.map(|f| f.name).unwrap_or_default();
    change_profile(run, None, "Removed.", &name, |p| {
        remove(&mut p.facts, |f| f.id == id)
    })
}

fn limits_save(run: &Run, limits: ApplyLimits) -> Result<Change, AppError> {
    if limits.max_years.is_some_and(|y| y > 60) {
        return Err(AppError::validation(
            "Years of experience can be 60 at most.",
        ));
    }
    if limits
        .graduation_year
        .is_some_and(|y| !(1950..=2100).contains(&y))
    {
        return Err(AppError::validation(
            "Write the graduation year in full, such as 2025.",
        ));
    }
    change_profile(run, None, "Saved.", "Limits", |p| {
        p.limits = limits;
        Ok(())
    })
}

fn resume_add(run: &Run, input: ApplyResumeAddInput) -> Result<Change, AppError> {
    let name = said(&input.name, "Name the resume.")?;
    let data = STANDARD
        .decode(input.data.trim())
        .ok()
        .filter(|d| d.starts_with(b"%PDF"))
        .ok_or_else(|| AppError::validation("That file is not a PDF."))?;
    if data.len() > PDF_LIMIT {
        return Err(AppError::validation("A resume can be 10 MB at most."));
    }
    let id = run.db(|db| {
        let mut profile = store::profile(db)?;
        let id = profile.id('r');
        store::save_profile(db, &profile)?;
        Ok(id)
    })?;
    let failed = |e| AppError::io("The resume could not be kept.", e);
    let file = run.resume_file(&id);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    write_private(&file, &data).map_err(failed)?;
    // Read without the database held: the reader takes its time.
    let text = (run.setup.read_pdf)(&file).and_then(|text| {
        if text.trim().is_empty() {
            Err("That PDF has no text that can be read.".into())
        } else {
            Ok(text)
        }
    });
    let text = match text {
        Ok(text) => text,
        Err(reason) => {
            let _ = fs::remove_file(&file);
            return Err(AppError::validation(reason));
        }
    };
    change_profile(run, None, "Resume added.", "Resumes", |profile| {
        let usual = !profile.resumes.iter().any(|r| r.usual);
        profile.resumes.push(Resume {
            id,
            name,
            about: input.about.trim().into(),
            usual,
            text,
        });
        Ok(())
    })
}

fn resume_save(run: &Run, input: ApplyResumeInput) -> Result<Change, AppError> {
    let name = said(&input.name, "Name the resume.")?;
    change_profile(run, None, "Saved.", "Resumes", |profile| {
        if !profile.resumes.iter().any(|r| r.id == input.id) {
            return Err(AppError::not_found("That resume is not here."));
        }
        for resume in &mut profile.resumes {
            if resume.id == input.id {
                resume.name.clone_from(&name);
                resume.about = input.about.trim().into();
                resume.usual = input.usual;
            } else if input.usual {
                resume.usual = false;
            }
        }
        Ok(())
    })
}

/// Whether an application that may have been sent went with this resume.
fn sent_with(db: &Connection, resume: &Resume) -> rusqlite::Result<bool> {
    for job in store::all_jobs(db)? {
        let with = match &job.sent_resume {
            Some(id) => *id == resume.id,
            None => job.sent_with.as_ref() == Some(&resume.name),
        };
        if with && (job.applied.is_some() || store::record(db, job.id, &job.company)?.clicked) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn without_resume(profile: &mut Profile, id: &str) -> Result<(), AppError> {
    remove(&mut profile.resumes, |r| r.id == id)?;
    if !profile.resumes.iter().any(|r| r.usual)
        && let Some(first) = profile.resumes.first_mut()
    {
        first.usual = true;
    }
    Ok(())
}

/// A resume that went with an application is kept; any other is deleted, file and text.
fn resume_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let mut profile = run.db(store::profile)?;
    let resume = profile.resumes.iter().find(|r| r.id == id).cloned();
    let resume = resume.ok_or_else(|| AppError::not_found("That resume is not here."))?;
    if run.db(|db| sent_with(db, &resume))? {
        return change_profile(
            run,
            None,
            "Removed. Its file is kept, because an application was sent with it.",
            "Resumes",
            |p| without_resume(p, id),
        );
    }
    let earlier = run.db(|db| store::meta(db, "undoable"))?;
    without_resume(&mut profile, id)?;
    run.db(|db| {
        let mut profile = store::profile(db)?;
        profile.resumes.retain(|r| r.id != id);
        if !profile.resumes.iter().any(|r| r.usual)
            && let Some(first) = profile.resumes.first_mut()
        {
            first.usual = true;
        }
        store::save_profile(db, &profile)?;
        next_change(db)?;
        // Earlier states of the profile hold its text.
        store::drop_profile_undos(db)?;
        store::set_meta(db, "undoable", None)
    })?;
    run.scrub_deleted()?;
    match fs::remove_file(run.resume_file(id)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(AppError::io("The resume's file could not be deleted.", e));
        }
        _ => {}
    }
    withdraw(run, earlier.as_deref());
    Ok(change("Removed and deleted.", "Profile changed", "Resumes"))
}

fn login_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    if !run.sheet()?.sheet.logins.iter().any(|l| l.id == id) {
        return Err(AppError::not_found("That sign-in is not here."));
    }
    let id = id.to_string();
    let forget: Sheets = Box::new(move |vault| vault.sheet.logins.retain(|l| l.id != id));
    change_profile(run, Some(forget), "Removed.", "Sign-ins", |_| Ok(()))
}

/// The shape of an import file; see `docs/modules/apply.md`. It holds passwords.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Import {
    pub facts: Vec<Fact>,
    #[serde(default)]
    pub gaps: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<ApplyConflict>,
    #[serde(default)]
    pub limits: ApplyLimits,
    #[serde(default)]
    pub sign_up: Option<Signup>,
    #[serde(default)]
    pub logins: Vec<Saved>,
}

pub(crate) fn import_of(text: &[u8]) -> Result<Import, AppError> {
    // The parser's own words can quote the file, which holds passwords.
    serde_json::from_slice(text)
        .map_err(|_| AppError::validation("That is not an import file Auto Apply understands."))
}

fn import(run: &Run, input: ApplyImportInput) -> Result<Change, AppError> {
    let facts = import_of(input.text.as_bytes())?.facts.len();
    write_private(&run.ctx.data_dir().join(IMPORT), input.text.as_bytes())
        .map_err(|e| AppError::io("The import could not be kept.", e))?;
    let facts = counted(facts, "fact");
    Ok(change(
        format!("Read {facts}. Check them, then accept."),
        "Imported a profile",
        "",
    ))
}

fn import_drop(run: &Run) -> Result<Change, AppError> {
    fs::remove_file(run.ctx.data_dir().join(IMPORT))
        .map_err(|_| AppError::not_found("No import waits."))?;
    Ok(change(
        "The import was dropped. Your profile is as it was.",
        "Dropped an import",
        "",
    ))
}

fn import_accept(run: &Run) -> Result<Change, AppError> {
    let file = run.ctx.data_dir().join(IMPORT);
    let text = fs::read(&file).map_err(|_| AppError::not_found("No import waits."))?;
    let import = import_of(&text)?;
    let (facts, gaps, conflicts, limits) =
        (import.facts, import.gaps, import.conflicts, import.limits);
    let (sign_up, logins) = (import.sign_up, import.logins);
    let sign_ins: Sheets = Box::new(move |vault| {
        if sign_up.is_some() {
            vault.sheet.sign_up = sign_up;
        }
        for login in logins {
            vault
                .sheet
                .logins
                .retain(|l| l.site != login.site || l.username != login.username);
            vault.add(login);
        }
    });
    let change = change_profile(
        run,
        Some(sign_ins),
        "The imported profile is in use now.",
        "Imported",
        |profile| {
            profile.facts.clear();
            // Kept as written, one for one: no value is merged, cut or reworded.
            for fact in facts {
                let id = profile.id('f');
                profile.facts.push(Fact { id, ..fact });
            }
            profile.gaps = gaps;
            profile.conflicts = conflicts;
            profile.limits = limits;
            Ok(())
        },
    )?;
    fs::remove_file(&file).map_err(|e| AppError::io("The import file could not be deleted.", e))?;
    Ok(change)
}
