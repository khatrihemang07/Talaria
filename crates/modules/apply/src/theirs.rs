//! The employer's own page, once an attempt gets to it from another site: the same job through
//! another link is noticed before anything is filled, and its version of the posting leads.

use rusqlite::Connection;

use crate::actions::halt;
use crate::posting;
use crate::reach::Posting;
use crate::reading;
use crate::run::{self, Memory, squash};
use crate::store::{self, Event, Job};
use crate::types::{ApplyCostOn, ApplyDoingKind, ApplyState, ApplyStop};

/// Whether an address is the employer's own, away from where the link led.
pub(crate) fn away(job: &Job, address: &str) -> bool {
    posting::employers(address) && posting::site(address) != posting::site(&job.link)
}

/// The most addresses kept of a job.
const ADDRESSES: usize = 20;
/// The job has been sent, or waits to be looked at before it is.
pub(crate) const MAYBE_TWICE: &str = "Apply anyway may send a second application";

fn id<'a>(job: &'a Job, address: &'a str, company: &'a str) -> posting::Id<'a> {
    posting::Id {
        address,
        title: &job.title,
        number: job.number.as_deref(),
        company,
    }
}

/// Every address that says which posting a job is: its link's, and all it got to.
fn addresses(job: &Job) -> Vec<String> {
    [posting::address(&job.link), job.address.clone()]
        .into_iter()
        .chain(job.reached.iter().cloned())
        .filter(|a| posting::identifies(a))
        .collect()
}

/// A last click was made, or may have been.
pub(crate) fn sent(job: &Job) -> bool {
    job.applied.is_some() || job.sum.click.is_some()
}

/// Another job that was or may have been sent, or waits to be looked at before it is, and is
/// this one: compared on every address either of them got to.
pub(crate) fn twin(db: &Connection, job: &Job) -> rusqlite::Result<Option<Job>> {
    if job.twice {
        return Ok(None);
    }
    let company = job.company_key();
    let mine = addresses(job);
    Ok(store::all_jobs(db)?.into_iter().find(|other| {
        let waits = !other.removed && other.stop == Some(ApplyStop::Review);
        if other.id == job.id || !sent(other) && !waits {
            return false;
        }
        let theirs = other.company_key();
        let their_addresses = addresses(other);
        // A title must say which: many jobs may share one page on the way.
        !job.title.is_empty()
            && !other.title.is_empty()
            && mine.iter().any(|a| {
                their_addresses
                    .iter()
                    .any(|b| posting::same(&id(job, a, &company), &id(other, b, &theirs)))
            })
    }))
}

/// Stops a job that turned out to be another one. What it says when it did.
pub(crate) fn stop_as(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    other: &Job,
    now: i64,
) -> rusqlite::Result<String> {
    let kind = if sent(other) {
        ApplyStop::AlreadyApplied
    } else {
        ApplyStop::NotApplying
    };
    run::stopped_by_itself(db, memory, job, kind, now)?;
    job.same_as = Some(other.key());
    job.why = format!("The same posting as {}. {MAYBE_TWICE}", other.about());
    store::save(db, job)?;
    Ok(format!(
        "This is the same posting as {}. Nothing is sent for this one.",
        other.about()
    ))
}

/// The attempt got to a page. Its address is kept for the job, and compared with what every
/// other job got to. Says why the job stops there, when it does.
pub(crate) fn reached(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    address: &str,
    now: i64,
) -> rusqlite::Result<Option<String>> {
    if posting::google(address) || !posting::identifies(address) {
        return Ok(None);
    }
    let address = posting::address(address);
    if !job.reached.contains(&address) && job.reached.len() < ADDRESSES {
        job.reached.push(address.clone());
    }
    if away(job, &address) && !job.company_set && job.company.is_empty() {
        job.company = posting::company_of(&address).unwrap_or_default();
    }
    store::save(db, job)?;
    match twin(db, job)? {
        Some(other) => stop_as(db, memory, job, &other, now).map(Some),
        None => Ok(None),
    }
}

/// Whether the employer's version is still to be read from this page. It is asked for once.
pub(crate) fn wanted(db: &Connection, job: &Job, address: &str) -> rusqlite::Result<bool> {
    if !away(job, address) || !posting::identifies(address) {
        return Ok(false);
    }
    let kept = reading::kept(db, job.id)?.unwrap_or_default();
    let other = kept
        .reading
        .as_ref()
        .is_some_and(|r| r.first.is_none() && r.site != posting::site(address));
    if kept.company_asked || !other {
        return Ok(false);
    }
    Ok(true)
}

/// The employer's version counts as asked for: it was read, or could not be.
pub(crate) fn asked(db: &Connection, job: i64) -> rusqlite::Result<()> {
    let mut kept = reading::kept(db, job)?.unwrap_or_default();
    kept.company_asked = true;
    reading::keep(db, job, &kept)
}

/// Keeps what the employer's page says, ahead of what was read first. Nothing is kept of a page
/// about another job, and only the company's name and number of one that describes none.
pub(crate) fn keep(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    posting: &Posting,
    now: i64,
) -> rusqlite::Result<()> {
    if let Some(usd) = posting.usd {
        let on = ApplyCostOn::Reading;
        store::add(db, job.id, now, &Event::Cost { on, usd })?;
    }
    asked(db, job.id)?;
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
    // A form or a bare title is no version of the posting: what was read first stays.
    if posting.describes {
        job.undescribed = false;
        let reading = first.led_by(theirs.clone());
        reading.mark(job);
        store::set_description(db, job.id, &posting.description)?;
        kept.reading = Some(reading);
        reading::keep(db, job.id, &kept)?;
    }
    store::save(db, job)?;
    let running = job.state == ApplyState::Running;
    if posting.describes && running {
        let read = Event::Doing {
            kind: ApplyDoingKind::Read,
            text: "Read the company's own version of the posting".into(),
            given: Vec::new(),
        };
        memory.live.showed();
        store::add(db, job.id, now, &read)?;
    }
    if posting.describes && rule_out(db, memory, job, posting, now)? || !running {
        return Ok(());
    }
    // Its number may only now show that it was sent before; nothing is filled yet.
    let record = store::record(db, job.id, &job.company)?;
    if record.answers.is_empty()
        && !record.clicked
        && let Some(other) = twin(db, job)?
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
    job.rule = Some(rule.said);
    job.rule_ours = rule.ours;
    job.limit = rule.limit;
    run::stopped_by_itself(db, memory, job, ApplyStop::NotEligible, now)?;
    store::save(db, job)?;
    Ok(true)
}
