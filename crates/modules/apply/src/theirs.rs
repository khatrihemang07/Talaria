//! The employer's own page, once an attempt gets to it from another site: the same job through
//! another link is noticed before anything is filled, and its version of the posting leads.

use rusqlite::Connection;

use crate::actions::halt;
use crate::posting;
use crate::reach::Posting;
use crate::reading;
use crate::run::{self, Memory, squash};
use crate::store::{self, Event, Job};
use crate::types::{ApplyDoingKind, ApplyState, ApplyStop};

/// Whether an address is the employer's own, away from where the link led.
pub(crate) fn away(job: &Job, address: &str) -> bool {
    posting::employers(address) && posting::site(address) != posting::site(&job.link)
}

fn id<'a>(job: &'a Job, address: &'a str, company: &'a str) -> posting::Id<'a> {
    posting::Id {
        address,
        title: &job.title,
        number: job.number.as_deref(),
        company,
    }
}

/// Another job that was sent, or waits to be looked at before it is, and is the one at
/// `reached`.
fn twin(db: &Connection, job: &Job, reached: &str) -> rusqlite::Result<Option<Job>> {
    let company = job.company_key();
    Ok(store::all_jobs(db)?.into_iter().find(|other| {
        let sent = other.applied.is_some();
        let waits = !other.removed && other.stop == Some(ApplyStop::Review);
        let theirs = other.company_key();
        let same = |address: &str| {
            // A sign-in page has one address for every job: a title must say which.
            !job.title.is_empty()
                && !other.title.is_empty()
                && posting::same(&id(job, reached, &company), &id(other, address, &theirs))
        };
        other.id != job.id
            && (sent || waits)
            && (same(&other.address) || other.reached.as_deref().is_some_and(same))
    }))
}

/// Stops a job that turned out to be another one. What it says when it did.
fn stop_as(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    other: &Job,
    now: i64,
) -> rusqlite::Result<String> {
    let kind = if other.applied.is_some() {
        ApplyStop::AlreadyApplied
    } else {
        ApplyStop::NotApplying
    };
    run::stopped_by_itself(db, memory, job, kind, now)?;
    job.why = format!("The same posting as {}", other.about());
    store::save(db, job)?;
    Ok(format!("{}. Nothing is filled for this one.", job.why))
}

/// The attempt got to a page of the employer's. Every one is compared until the posting itself
/// is known, since a sign-in may stand in front of it. Says why the job stops there, when it
/// does.
pub(crate) fn reached(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    address: &str,
    now: i64,
) -> rusqlite::Result<Option<String>> {
    let known = reading::kept(db, job.id)?.is_some_and(|k| k.company_asked);
    if known || !away(job, address) || !posting::identifies(address) {
        return Ok(None);
    }
    let address = posting::address(address);
    job.reached.get_or_insert_with(|| address.clone());
    if !job.company_set && job.company.is_empty() {
        job.company = posting::company_of(&address).unwrap_or_default();
    }
    store::save(db, job)?;
    match twin(db, job, &address)? {
        Some(other) => stop_as(db, memory, job, &other, now).map(Some),
        None => Ok(None),
    }
}

/// Whether the employer's version is still to be read from this page. It is asked for once.
pub(crate) fn wanted(db: &Connection, job: &mut Job, address: &str) -> rusqlite::Result<bool> {
    if !away(job, address) || !posting::identifies(address) {
        return Ok(false);
    }
    let mut kept = reading::kept(db, job.id)?.unwrap_or_default();
    let other = kept
        .reading
        .as_ref()
        .is_some_and(|r| r.first.is_none() && r.site != posting::site(address));
    if kept.company_asked || !other {
        return Ok(false);
    }
    kept.company_asked = true;
    reading::keep(db, job.id, &kept)?;
    // This is the posting itself.
    job.reached = Some(posting::address(address));
    store::save(db, job)?;
    Ok(true)
}

/// Keeps what the employer's page says, ahead of what was read first. Nothing is kept of a page
/// about another job.
pub(crate) fn keep(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    posting: &Posting,
    now: i64,
) -> rusqlite::Result<()> {
    if let Some(usd) = posting.usd {
        store::add(db, job.id, now, &Event::Spent(usd))?;
    }
    let mut kept = reading::kept(db, job.id)?.unwrap_or_default();
    let (Some(first), Some(theirs), true) =
        (kept.reading.take(), &posting.reading, posting.same_job)
    else {
        return Ok(());
    };
    // The site the job led to names the company, never over what the user said. The name must
    // stand on the page: answers kept for a company are given to it by that name.
    let named = squash(&posting.company);
    if !job.company_set && !named.is_empty() && squash(posting.text()).contains(&named) {
        job.company.clone_from(&posting.company);
    }
    if job.number.is_none() {
        job.number.clone_from(&posting.number);
    }
    let reading = first.led_by(theirs.clone());
    reading.mark(job);
    store::set_description(db, job.id, &posting.description)?;
    kept.reading = Some(reading);
    reading::keep(db, job.id, &kept)?;
    store::save(db, job)?;
    let running = job.state == ApplyState::Running;
    if running {
        let read = Event::Doing {
            kind: ApplyDoingKind::Read,
            text: "Read the company's own version of the posting".into(),
            given: Vec::new(),
        };
        store::add(db, job.id, now, &read)?;
    }
    if rule_out(db, memory, job, posting, now)? || !running {
        return Ok(());
    }
    // Its number may only now show that it was sent before; nothing is filled yet.
    let record = store::record(db, job.id, &job.company)?;
    if record.answers.is_empty()
        && !record.clicked
        && let Some(reached) = job.reached.clone()
        && let Some(other) = twin(db, job, &reached)?
    {
        halt(memory, job.id);
        stop_as(db, memory, job, &other, now)?;
    }
    Ok(())
}

/// The employer's version decides the limits too, by the same checks and quoted sentence as the
/// first: a job that breaks one stops before it is sent, unless the user said to apply anyway.
fn rule_out(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    posting: &Posting,
    now: i64,
) -> rusqlite::Result<bool> {
    let open = matches!(job.state, ApplyState::Running | ApplyState::Queued) || job.waits();
    if job.anyway || !open || store::record(db, job.id, &job.company)?.clicked {
        return Ok(false);
    }
    let Some(rule) = run::ruled_out(posting, &store::profile(db)?.limits) else {
        return Ok(false);
    };
    halt(memory, job.id);
    job.rule = Some(rule);
    run::stopped_by_itself(db, memory, job, ApplyStop::NotEligible, now)?;
    store::save(db, job)?;
    Ok(true)
}
