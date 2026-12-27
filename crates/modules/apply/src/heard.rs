//! Replies in Mail (ADR 0014): Auto Apply asks Mail what it recorded of mails about these jobs,
//! places each by code ([`crate::placing`]) and keeps a few lines of it. A job's state from mails
//! is worked out from what is kept each time the job is read. What a mail says is a stranger's:
//! it is shown as text, is given to no AI, and does nothing but what is written here.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, Change, ModuleContext, SettingValue};

use crate::actions::{self, Undo, about, change};
use crate::line::Lines;
use crate::list;
use crate::placing::{self, Sent, Thread, Verdict};
use crate::posting;
use crate::run::{Memory, Run, note};
use crate::store::{self, Job};
use crate::types::{
    ApplyHeard, ApplyMail, ApplyMailOtherInput, ApplyProbable, ApplyState, ApplyStop,
};
use crate::views;

/// What Mail calls itself and its offers.
pub(crate) const FROM: &str = "mail";
pub(crate) const ABOUT: &str = "about";
pub(crate) const PLACED: &str = "placed";
/// The setting of ours that allows them.
pub(crate) const SETTING: &str = "replies";

/// How long Mail is waited for, and how soon it is asked again after it could not be reached.
const WAIT: Duration = Duration::from_secs(30);
const AGAIN: i64 = 5 * 60;
const DAY: i64 = 24 * 60 * 60;
/// The most pages Mail is asked for in one round, each of at most 100 mails.
const PAGES: usize = 10;
/// The most of a line of a mail that is kept, in characters.
const LINE: usize = 300;
/// How long without a mail before a job says there was no reply, in seconds.
const QUIET: i64 = 30 * 24 * 60 * 60;

/// Where a kept mail is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Place {
    On {
        job: i64,
        by_user: bool,
        /// When the job had been sent as the mail was placed, or 0. A mail counts for the job's
        /// state only while that is its latest send.
        send: i64,
    },
    /// A suggestion that waits for the user.
    Maybe {
        job: i64,
        others: Vec<i64>,
        why: String,
        /// As for one that is placed: a job sent again drops what waited on it.
        #[serde(default)]
        send: i64,
    },
    /// The user said it is about none of them.
    Nowhere,
}

/// How a job stood before a mail settled that it was sent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Before {
    applied: Option<i64>,
    confirmation: Option<String>,
    why: String,
    twice: bool,
}

/// What is kept of a mail. Never the mail.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Kept {
    #[serde(skip)]
    id: i64,
    thread: String,
    mail: String,
    sender: String,
    subject: String,
    /// Seconds since 1970.
    at: i64,
    kind: Option<ApplyHeard>,
    sentence: String,
    asks: Option<String>,
    by: Option<String>,
    place: Place,
    /// The user has done what it asks.
    done: bool,
    /// It settled that the job was sent.
    settled: Option<Before>,
}

/// The mail a job's line speaks of.
#[derive(Debug, Clone)]
struct Said {
    probable: bool,
    sentence: String,
    subject: String,
    asks: Option<String>,
    by: Option<String>,
    at: i64,
}

/// What a job's mails come to. Worked out as the job is read, never kept with it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Standing {
    /// Only of an applied job.
    pub heard: Option<ApplyHeard>,
    /// The mail whose request waits until the user says it is done.
    pub asking: Option<i64>,
    /// The mail that may be about it.
    pub probable: Option<i64>,
    /// That one asks for something.
    pub probable_asks: bool,
    /// When the newest mail placed on it came.
    pub newest: Option<i64>,
    said: Option<Said>,
}

/// A mail as Mail tells of it.
#[derive(Debug, Deserialize)]
struct Told {
    thread: String,
    mail: String,
    sender: String,
    subject: String,
    at: i64,
    kind: String,
    company: String,
    title: String,
    number: String,
    asks: Option<String>,
    by: Option<String>,
    sentence: String,
}

#[derive(Debug, Deserialize)]
struct Given {
    mails: Vec<Told>,
    /// There are older ones than these.
    #[serde(default)]
    more: bool,
}

/// What Mail is told of one conversation.
type Tell = (String, Option<String>, Option<String>);

/// Whether the user has replies followed.
pub(crate) fn follows(ctx: &ModuleContext) -> bool {
    matches!(ctx.settings().get(SETTING), Some(SettingValue::Bool(true)))
}

fn all(db: &Connection) -> rusqlite::Result<Vec<Kept>> {
    let mut statement = db.prepare_cached("SELECT id, data FROM mail")?;
    let found = statement.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut kept = Vec::new();
    for row in found {
        let (id, data) = row?;
        // One that cannot be read says nothing.
        if let Ok(mut mail) = serde_json::from_str::<Kept>(&data) {
            mail.id = id;
            kept.push(mail);
        }
    }
    kept.sort_by_key(|m| (m.at, m.id));
    Ok(kept)
}

/// Writes a mail, a new one by Mail's id of it, and gives its id here.
fn write(db: &Connection, mail: &Kept) -> rusqlite::Result<i64> {
    let data = serde_json::to_string(mail)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    db.query_row(
        "INSERT INTO mail (mail, data) VALUES (?1, ?2) ON CONFLICT (mail) DO UPDATE SET data = ?2
         RETURNING id",
        params![mail.mail, data],
        |r| r.get(0),
    )
}

fn drop_mail(db: &Connection, mail: &Kept) -> rusqlite::Result<()> {
    db.execute("DELETE FROM mail WHERE id = ?1", [mail.id])?;
    Ok(())
}

/// It was sent, also while a second application of it waits or has stopped.
fn was_sent(job: &Job) -> bool {
    job.state == ApplyState::Applied || job.applied.is_some()
}

/// A mail can be placed on it: it was sent, or may have been.
fn takes(job: &Job) -> bool {
    !job.removed
        && (was_sent(job)
            || job.state == ApplyState::Stopped && job.stop == Some(ApplyStop::Unclear))
}

fn send_of(job: &Job) -> i64 {
    job.sum.clicked_at.unwrap_or(0)
}

fn standing(job: &Job, kept: &[Kept]) -> Standing {
    let on = |m: &&Kept| matches!(m.place, Place::On { job: on, .. } if on == job.id);
    let send_now = send_of(job);
    let current: Vec<&Kept> = kept
        .iter()
        .filter(on)
        .filter(|m| matches!(m.place, Place::On { send, .. } if send == send_now))
        .collect();
    let mut heard = None;
    let mut deciding: Option<&Kept> = None;
    for &mail in &current {
        let Some(kind) = mail.kind else {
            continue;
        };
        // That they have it never takes back what came of it.
        if kind == ApplyHeard::Received && heard.is_some_and(|h| h != ApplyHeard::Received) {
            continue;
        }
        heard = Some(kind);
        deciding = Some(mail);
    }
    if !was_sent(job) {
        (heard, deciding) = (None, None);
    }
    let asking = deciding.filter(|d| {
        matches!(heard, Some(ApplyHeard::Asks | ApplyHeard::Offer))
            && !d.done
            // A later mail of the same conversation answers it.
            && !current
                .iter()
                .any(|m| m.thread == d.thread && m.at > d.at && m.kind.is_some())
    });
    let probable = kept
        .iter()
        .rfind(|m| {
            matches!(m.place, Place::Maybe { job: maybe, send, .. }
                if maybe == job.id && send == send_now)
        })
        .filter(|_| takes(job));
    let probable_asks = probable.is_some_and(|m| {
        matches!(m.kind, Some(ApplyHeard::Asks | ApplyHeard::Offer)) || m.asks.is_some()
    });
    let said = |mail: &Kept, probable: bool| Said {
        probable,
        sentence: mail.sentence.clone(),
        subject: mail.subject.clone(),
        asks: mail.asks.clone(),
        by: mail.by.clone(),
        at: mail.at,
    };
    Standing {
        heard,
        asking: asking.map(|m| m.id),
        probable: probable.map(|m| m.id),
        probable_asks,
        newest: kept.iter().filter(on).map(|m| m.at).max(),
        said: asking
            .map(|m| said(m, false))
            .or_else(|| probable.filter(|_| probable_asks).map(|m| said(m, true)))
            .or_else(|| deciding.map(|m| said(m, false))),
    }
}

/// Says of each job what its mails come to.
pub(crate) fn stamp(db: &Connection, jobs: &mut [Job]) -> rusqlite::Result<()> {
    let kept = all(db)?;
    if !kept.is_empty() {
        for job in jobs {
            job.replies = standing(job, &kept);
        }
    }
    Ok(())
}

fn quoted(text: &str) -> String {
    format!("“{}”", text.trim().trim_end_matches('.'))
}

/// A day such as `2026-12-30` as "Wed 30 Dec".
pub(crate) fn named(day: &str) -> Option<String> {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // 1970-01-01 was a Thursday.
    let weekday = usize::try_from((list::days(day)? + 3).rem_euclid(7)).ok()?;
    let month: usize = day.get(5..7)?.parse().ok()?;
    let date: u32 = day.get(8..10)?.parse().ok()?;
    let month = MONTHS.get(month.checked_sub(1)?)?;
    Some(format!("{} {date} {month}", DAYS[weekday]))
}

/// What a mail asks, and by when; a day that has passed is said to have.
fn asked(said: &Said, now: &str) -> String {
    let mut line = said.asks.clone().unwrap_or_else(|| {
        if said.sentence.is_empty() {
            quoted(&said.subject)
        } else {
            quoted(&said.sentence)
        }
    });
    if let Some(by) = &said.by
        && let Some(day) = named(by)
    {
        if !line.to_lowercase().contains(" by ") {
            line = format!("{line} by {day}");
        }
        if by.as_str() < now.get(..by.len()).unwrap_or(now) {
            line.push_str(", which has passed");
        }
    }
    line
}

/// The line of a job that its mails give, when they give one.
pub(crate) fn line(run: &Run, job: &Job) -> Option<String> {
    let replies = &job.replies;
    if let Some(said) = replies.said.as_ref().filter(|s| s.probable) {
        let asked = asked(said, &run.local(run.now()));
        return Some(format!("Probably for this job: {asked}"));
    }
    // One that asks nothing changes no state, and is still said.
    if job.state == ApplyState::Applied && replies.heard.is_none() && replies.probable.is_some() {
        return Some("A mail from them is probably about this job".into());
    }
    // While a second application waits or has stopped, the line says where that stands.
    if job.state != ApplyState::Applied {
        return None;
    }
    let said = replies.said.as_ref()?;
    let shown = if said.sentence.is_empty() {
        &said.subject
    } else {
        &said.sentence
    };
    Some(match job.replies.heard? {
        _ if job.replies.asking.is_some() => asked(said, &run.local(run.now())),
        ApplyHeard::Rejected => {
            let sent = job.sum.clicked_at.or(job.applied)?;
            let days = list::days(&run.local(said.at))? - list::days(&run.local(sent))?;
            let after = match days {
                ..=0 => "the same day".into(),
                1 => "after 1 day".into(),
                n => format!("after {n} days"),
            };
            format!("Rejected {after}: {}", quoted(shown))
        }
        _ => quoted(shown),
    })
}

/// How many days an applied job has had no word, once that is 30. `round` is when Mail was last
/// asked for all it has and answered, while it could still give: without one since the job was
/// sent, or with only an old one, nothing is known and nothing is said.
pub(crate) fn silent(job: &Job, round: Option<i64>, now: impl FnOnce() -> i64) -> Option<i64> {
    let said_nothing = job.state == ApplyState::Applied
        && job.replies.heard.is_none()
        && job.replies.probable.is_none();
    if !said_nothing {
        return None;
    }
    let sent = job.sum.clicked_at.or(job.applied)?;
    let round = round.filter(|at| *at >= sent)?;
    let now = now();
    let passed = now - job.applied?.max(job.replies.newest.unwrap_or(0));
    (now - round < 2 * DAY && passed >= QUIET).then_some(passed / DAY)
}

/// Every job that was sent, as a mail is matched with them.
fn sent(jobs: &[Job], kept: &[Kept]) -> Vec<Sent> {
    jobs.iter()
        .filter_map(|job| {
            let at = job
                .sum
                .clicked_at
                .or_else(|| job.applied.map(|_| job.added))?;
            Some(Sent {
                job: job.id,
                company: job.company.clone(),
                title: job.title.clone(),
                number: job.number.clone().unwrap_or_default(),
                at,
                clicked: job.sum.clicked_at.is_some(),
                takes: takes(job),
                answered: kept.iter().any(|m| {
                    matches!(m.place, Place::On { job: on, .. } if on == job.id)
                        && m.kind.is_some_and(|k| k != ApplyHeard::Received)
                }),
                twice: job.sum.applied_again,
            })
        })
        .collect()
}

/// What Mail is asked about.
fn input(jobs: &[Job], sent: &[Sent], kept: &[Kept]) -> Value {
    let mine: Vec<&Job> = jobs.iter().filter(|j| takes(j)).collect();
    let each = |mut all: Vec<String>| {
        all.retain(|s| !s.is_empty());
        all.sort();
        all.dedup();
        all
    };
    let companies = mine.iter().map(|j| j.company.clone()).collect();
    let titles = mine.iter().map(|j| j.title.clone()).collect();
    let numbers = mine.iter().filter_map(|j| j.number.clone()).collect();
    let sites = mine
        .iter()
        .flat_map(|j| [&j.link, &j.address].into_iter().chain(&j.reached))
        .filter(|a| !posting::google(a))
        .map(|a| posting::site(a))
        .collect();
    let threads = kept.iter().map(|m| m.thread.clone()).collect();
    let since = sent.iter().filter(|s| s.takes).map(|s| s.at).min();
    json!({
        "companies": each(companies),
        "titles": each(titles),
        "numbers": each(numbers),
        "sites": each(sites),
        "threads": each(threads),
        "since": since.map_or(0, |at| at - 120),
    })
}

/// Something new may be in Mail: it is asked on a thread of our own.
pub(crate) fn news(run: &Run) {
    let _ = run.memory(|m| m.news = true);
    run.ring();
}

/// Asks Mail when there is news, or the jobs that were sent are not the same. `true` when it
/// asked and there may be more to do at once.
pub(crate) fn step(run: &Arc<Run>) -> bool {
    if !follows(&run.ctx) {
        return false;
    }
    // Looked at with no lock held: it takes Mail's own.
    let ready = run.ctx.offers().unavailable(FROM, ABOUT).is_none();
    if run
        .memory(|m| std::mem::replace(&mut m.mail_ready, ready) != ready)
        .unwrap_or(false)
    {
        run.changed();
    }
    let now = run.now();
    let due = run.with(|db, memory| {
        let jobs = store::all_jobs(db)?;
        let kept = all(db)?;
        let sent = sent(&jobs, &kept);
        if !sent.iter().any(|s| s.takes) {
            return Ok(None);
        }
        let now_so: Vec<_> = sent
            .iter()
            .map(|s| {
                (
                    s.job, s.at, s.takes, s.twice, &s.company, &s.title, &s.number,
                )
            })
            .collect();
        let now_so = format!("{now_so:?}");
        let again = memory.ask_again.is_some_and(|at| now >= at);
        // Once a day also with nothing new, so that a silence can be told from not knowing.
        let stale = memory.asked_at.is_some_and(|at| now - at >= DAY);
        if !memory.news && !again && !stale && memory.asked_of.as_ref() == Some(&now_so) {
            return Ok(None);
        }
        memory.news = false;
        memory.ask_again = None;
        memory.asked_of = Some(now_so);
        memory.asked_at = Some(now);
        Ok(Some(input(&jobs, &sent, &kept)))
    });
    let Ok(Some(input)) = due else {
        return false;
    };
    let Some((mails, complete)) = pages(run, &input, now) else {
        return false;
    };
    heard_of(run, &mails);
    if complete {
        let _ = run.memory(|m| m.round = Some(now));
        run.changed();
    }
    complete
}

/// Asks Mail once and waits, with no lock held. `None` when there is nobody to wait for any more.
fn ask(run: &Run, input: Value) -> Option<Result<Value, AppError>> {
    let (done, answered) = mpsc::channel();
    let asked = run
        .ctx
        .offers()
        .ask(FROM, ABOUT, input, WAIT, move |result| {
            let _ = done.send(result);
        });
    if asked.is_err() {
        return None;
    }
    loop {
        match answered.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Timeout) if !run.stopped() => {}
            Err(_) => return None,
        }
    }
}

/// The pages of one round, newest first and each mail once, and whether that was all there is.
fn pages(run: &Run, input: &Value, now: i64) -> Option<(Vec<Told>, bool)> {
    let mut mails: Vec<Told> = Vec::new();
    let mut seen = HashSet::new();
    let mut before: Option<i64> = None;
    for _ in 0..PAGES {
        if !follows(&run.ctx) {
            return None;
        }
        let mut input = input.clone();
        input["before"] = json!(before);
        let given = match ask(run, input)? {
            Ok(value) => serde_json::from_value::<Given>(value).ok(),
            // A Mail that is off, or not started, says when it has something; one that could
            // not be reached is asked again.
            Err(e) => {
                if e.code == talaria_core::ErrorCode::Io {
                    let _ = run.memory(|m| m.ask_again = Some(now + AGAIN));
                }
                None
            }
        };
        let Some(given) = given else {
            break;
        };
        // Also those of the very second the page ends with: one of them may not have fitted.
        before = given.mails.last().map(|m| m.at);
        let known = mails.len();
        mails.extend(
            given
                .mails
                .into_iter()
                .filter(|m| seen.insert(m.mail.clone())),
        );
        if !given.more {
            return Some((mails, true));
        }
        if mails.len() == known {
            break;
        }
    }
    Some((mails, false))
}

/// The thread that asks.
pub(crate) fn begin(run: &Arc<Run>) -> Result<(), AppError> {
    let run = run.clone();
    thread::Builder::new()
        .name("talaria-apply-mails".into())
        .spawn(move || {
            while !run.stopped() {
                let heard = run.rung();
                if !step(&run) {
                    run.sleep(heard);
                }
            }
        })
        .map(drop)
        .map_err(|e| AppError::io("Auto Apply could not start.", e))
}

fn kind(kind: &str) -> Option<ApplyHeard> {
    match kind {
        "received" => Some(ApplyHeard::Received),
        "asks" => Some(ApplyHeard::Asks),
        "interview" => Some(ApplyHeard::Interview),
        "offer" => Some(ApplyHeard::Offer),
        "rejected" => Some(ApplyHeard::Rejected),
        _ => None,
    }
}

fn cut(text: &str) -> String {
    text.chars().take(LINE).collect()
}

fn thread_of(kept: &[Kept], thread: &str, mail: &str) -> Thread {
    let others = || kept.iter().filter(|m| m.thread == thread && m.mail != mail);
    // Kept in the order they came, so the newest placed one is found first from the end.
    let on = others().rev().find_map(|m| match m.place {
        Place::On { job, .. } => Some((job, m.at)),
        _ => None,
    });
    match on {
        Some((job, last)) => Thread::On { job, last },
        None if others().any(|m| m.place == Place::Nowhere) => Thread::Refused,
        None => Thread::New,
    }
}

/// The name of a state in Activity.
fn title(heard: ApplyHeard) -> &'static str {
    match heard {
        ApplyHeard::Received => "Application received",
        ApplyHeard::Asks => "They ask for something",
        ApplyHeard::Interview => "Interview",
        ApplyHeard::Offer => "Offer",
        ApplyHeard::Rejected => "Rejected",
    }
}

/// Marks a job whose mails now come to something else as changed, and says so when a mail did it:
/// what the user does is already in Activity.
fn restate(
    db: &Connection,
    memory: &mut Memory,
    before: &Job,
    now: i64,
    by_mail: bool,
) -> rusqlite::Result<()> {
    let Some(mut job) = store::job(db, before.id)? else {
        return Ok(());
    };
    let (old, new) = (&before.replies, &job.replies);
    if (old.heard, old.asking) == (new.heard, new.asking) {
        return Ok(());
    }
    if let Some(heard) = new.heard
        && old.heard != new.heard
        && by_mail
    {
        note(memory, &job, title(heard), job.about());
    }
    job.at = now;
    store::save(db, &job)
}

/// "Did it go through?" is answered by the company's own mail: the job was sent. `by_mail` when
/// code alone placed it; else the user said the mail is about this job, and their word takes an
/// offer too.
fn settle(
    db: &Connection,
    memory: &mut Memory,
    id: i64,
    mail: &mut Kept,
    now: i64,
    by_mail: bool,
) -> rusqlite::Result<()> {
    let confirms = match mail.kind {
        Some(
            ApplyHeard::Received | ApplyHeard::Asks | ApplyHeard::Interview | ApplyHeard::Rejected,
        ) => true,
        Some(ApplyHeard::Offer) => !by_mail,
        None => false,
    };
    let Some(mut job) = store::job(db, id)? else {
        return Ok(());
    };
    let unclear = job.state == ApplyState::Stopped && job.stop == Some(ApplyStop::Unclear);
    // One from before the last send says nothing of whether that one went through.
    let older = job
        .sum
        .clicked_at
        .is_some_and(|click| mail.at < click - placing::SLACK);
    if !confirms || !unclear || older || job.removed || mail.sentence.is_empty() {
        return Ok(());
    }
    mail.settled = Some(Before {
        applied: job.applied,
        confirmation: job.confirmation.clone(),
        why: job.why.clone(),
        twice: job.twice,
    });
    job.state = ApplyState::Applied;
    job.stop = None;
    job.why = String::new();
    job.again = false;
    job.applied = Some(job.sum.clicked_at.unwrap_or(mail.at));
    job.twice = false;
    job.confirmation = Some(mail.sentence.clone());
    job.page_open = false;
    job.settled_by = Some((mail.id, job.applied));
    job.at = now;
    memory.closing.push(job.space());
    store::save(db, &job)?;
    if by_mail {
        let detail = format!("{}: their mail confirms it", job.about());
        note(memory, &job, "Applied", detail);
    }
    Ok(())
}

/// The mail that settled a job no longer does: whether it was sent is open again.
fn unsettle(db: &Connection, mail: &Kept, id: i64, now: i64) -> rusqlite::Result<()> {
    let (Some(before), Some(mut job)) = (&mail.settled, store::job(db, id)?) else {
        return Ok(());
    };
    // Only the sending this mail settled: one made since is not its to take back.
    if job.state != ApplyState::Applied || job.settled_by != Some((mail.id, job.applied)) {
        return Ok(());
    }
    job.settled_by = None;
    job.state = ApplyState::Stopped;
    job.stop = Some(ApplyStop::Unclear);
    job.applied = before.applied;
    job.confirmation.clone_from(&before.confirmation);
    job.why.clone_from(&before.why);
    job.twice = before.twice;
    job.at = now;
    store::save(db, &job)
}

/// Keeps what Mail told of, each mail where it belongs.
#[allow(clippy::too_many_lines)] // One mail, told in order.
fn take(
    db: &Connection,
    memory: &mut Memory,
    mails: &[Told],
    now: i64,
) -> rusqlite::Result<Vec<Tell>> {
    let mut tells = Vec::new();
    // Oldest first, so that a conversation's first mail places the rest.
    for told in mails.iter().rev() {
        let jobs = store::all_jobs(db)?;
        let kept = all(db)?;
        let old = kept.iter().find(|m| m.mail == told.mail);
        let mut mail = Kept {
            id: old.map_or(0, |m| m.id),
            thread: told.thread.clone(),
            mail: told.mail.clone(),
            sender: cut(&told.sender),
            subject: cut(&told.subject),
            at: told.at,
            kind: kind(&told.kind),
            sentence: cut(&told.sentence),
            asks: told.asks.as_deref().map(cut),
            by: told.by.as_deref().map(cut),
            place: Place::Nowhere,
            done: old.is_some_and(|m| m.done),
            settled: old.and_then(|m| m.settled.clone()),
        };
        // What was placed, by code or by the user, stays there.
        if let Some(old) = old
            && !matches!(old.place, Place::Maybe { .. })
        {
            mail.place = old.place.clone();
            write(db, &mail)?;
            if let Place::On { job, .. } = old.place
                && let Some(before) = jobs.iter().find(|j| j.id == job)
            {
                restate(db, memory, before, now, true)?;
            }
            continue;
        }
        let said = placing::Mail {
            company: told.company.clone(),
            title: told.title.clone(),
            number: told.number.clone(),
            sender: told.sender.clone(),
            subject: told.subject.clone(),
            at: told.at,
            kind: mail.kind,
        };
        let thread = thread_of(&kept, &told.thread, &told.mail);
        match placing::decide(&said, thread, &sent(&jobs, &kept)) {
            Verdict::Alone(id) => {
                let Some(before) = jobs.iter().find(|j| j.id == id) else {
                    continue;
                };
                mail.place = Place::On {
                    job: id,
                    by_user: false,
                    send: send_of(before),
                };
                // It has its id before it can settle anything.
                mail.id = write(db, &mail)?;
                settle(db, memory, id, &mut mail, now, true)?;
                write(db, &mail)?;
                restate(db, memory, before, now, true)?;
                let state = store::job(db, id)?.and_then(|j| j.replies.heard);
                tells.push((
                    mail.thread.clone(),
                    Some(before.key()),
                    state.map(|s| format!("{s:?}").to_lowercase()),
                ));
            }
            Verdict::Suggest { job, others, why } => {
                let send = jobs.iter().find(|j| j.id == job).map_or(0, send_of);
                mail.place = Place::Maybe {
                    job,
                    others,
                    why,
                    send,
                };
                write(db, &mail)?;
            }
            Verdict::Nothing => {
                if let Some(old) = old {
                    drop_mail(db, old)?;
                }
            }
        }
    }
    Ok(tells)
}

/// Tells Mail what became of conversations. It is of no use to wait, or to try again.
fn tell(ctx: &ModuleContext, tells: Vec<Tell>) {
    for (thread, job, state) in tells {
        let input = json!({"thread": thread, "job": job, "state": state});
        let _ = ctx.offers().ask(FROM, PLACED, input, WAIT, |_| {});
    }
}

fn heard_of(run: &Run, mails: &[Told]) {
    // Turned off meanwhile: nothing new comes.
    if !follows(&run.ctx) {
        return;
    }
    let now = run.now();
    let mut tells = BTreeMap::new();
    // The oldest page first, so that a conversation's first mail places the rest, and each on
    // its own, so that the lock is not held long.
    for page in mails.chunks(100).rev() {
        let Ok(told) = run.with(|db, memory| take(db, memory, page, now)) else {
            return;
        };
        tells.extend(
            told.into_iter()
                .map(|(thread, job, state)| (thread, (job, state))),
        );
        run.flush();
    }
    run.changed();
    // A job that was settled has a page to close.
    run.ring();
    // One after another: there may be hundreds.
    for (thread, (job, state)) in tells {
        if run.stopped() {
            return;
        }
        let input = json!({"thread": thread, "job": job, "state": state});
        let (done, answered) = mpsc::channel();
        let asked = run.ctx.offers().ask(FROM, PLACED, input, WAIT, move |_| {
            let _ = done.send(());
        });
        if asked.is_ok() {
            let _ = answered.recv_timeout(WAIT);
        }
    }
}

fn shown(run: &Run, mail: &Kept) -> ApplyMail {
    ApplyMail {
        id: format!("m{}", mail.id),
        thread: mail.thread.clone(),
        mail: mail.mail.clone(),
        sender: mail.sender.clone(),
        subject: mail.subject.clone(),
        at: run.local(mail.at),
        sentence: mail.sentence.clone(),
        kind: mail.kind,
        asks: mail.asks.clone(),
        by: mail.by.clone(),
    }
}

/// What the job's page shows of its mails.
pub(crate) struct Shown {
    /// Newest first.
    pub mails: Vec<ApplyMail>,
    pub probable: Option<ApplyProbable>,
    pub asking: Option<ApplyMail>,
    /// When the mail that settled it came.
    pub settled: Option<String>,
}

pub(crate) fn of(
    db: &Connection,
    run: &Run,
    job: &Job,
    jobs: &[Job],
    lines: &Lines,
) -> rusqlite::Result<Shown> {
    let kept = all(db)?;
    let mine = |m: &&Kept| matches!(m.place, Place::On { job: on, .. } if on == job.id);
    let find = |id: Option<i64>| id.and_then(|id| kept.iter().find(|m| m.id == id));
    let probable = find(job.replies.probable).and_then(|mail| {
        let Place::Maybe { others, why, .. } = &mail.place else {
            return None;
        };
        let others = others
            .iter()
            .filter_map(|id| jobs.iter().find(|j| j.id == *id))
            .map(|j| list::row(run, j, lines))
            .collect();
        Some(ApplyProbable {
            mail: shown(run, mail),
            why: why.clone(),
            others,
        })
    });
    Ok(Shown {
        mails: kept
            .iter()
            .rev()
            .filter(mine)
            .map(|m| shown(run, m))
            .collect(),
        probable,
        asking: find(job.replies.asking).map(|m| shown(run, m)),
        settled: kept
            .iter()
            .filter(mine)
            .find(|m| m.settled.is_some())
            .map(|m| run.local(m.at)),
    })
}

/// When the mail that a job waits on came.
pub(crate) fn since(job: &Job) -> Option<i64> {
    job.replies.said.as_ref().map(|s| s.at)
}

fn found(db: &Connection, id: &str) -> rusqlite::Result<Option<Kept>> {
    let number: Option<i64> = id.strip_prefix('m').and_then(|n| n.parse().ok());
    Ok(all(db)?.into_iter().find(|m| Some(m.id) == number))
}

fn gone() -> AppError {
    AppError::not_found("That mail is not here any more.")
}

fn job_of(place: &Place) -> Option<i64> {
    match place {
        Place::On { job, .. } | Place::Maybe { job, .. } => Some(*job),
        Place::Nowhere => None,
    }
}

/// Puts a mail as the user says, with the way back.
fn put(
    run: &Run,
    before: &Kept,
    after: Kept,
    message: Option<&str>,
    title: &str,
) -> Result<Change, AppError> {
    let now = run.now();
    let (old, new) = (job_of(&before.place), job_of(&after.place));
    let token = run.with(|db, memory| {
        let jobs = store::all_jobs(db)?;
        // One that settled a job it is no longer on leaves the question open again.
        let mut after = after.clone();
        if let Some(old) = old
            && new != Some(old)
        {
            unsettle(db, before, old, now)?;
            after.settled = None;
        }
        // The user's word that it is about a job answers whether that one was sent.
        if let Place::On { job, .. } = after.place {
            settle(db, memory, job, &mut after, now, false)?;
        }
        write(db, &after)?;
        for job in jobs
            .iter()
            .filter(|j| Some(j.id) == old || Some(j.id) == new)
        {
            restate(db, memory, job, now, false)?;
        }
        store::keep_undo(
            db,
            &Undo::Mail {
                id: after.id,
                before: Box::new(before.clone()),
                after: (after.place.clone(), after.done),
            },
        )
    })?;
    told(run, &after)?;
    let job = new.or(old);
    let job = run.db(|db| job.map_or(Ok(None), |id| store::job(db, id)))?;
    // Without words of its own, it says where the mail went and what that job now reads.
    let message = match (message, &job) {
        (Some(message), _) => message.to_owned(),
        (None, Some(job)) => placed_with(job),
        (None, None) => "Placed.".into(),
    };
    let done = match &job {
        Some(job) => about(message, title, job),
        None => change(message, title, after.subject.clone()),
    };
    Ok(Change {
        undo: Some(format!("u{token}")),
        ..done
    })
}

fn placed_with(job: &Job) -> String {
    let with = if job.title.is_empty() {
        job.about()
    } else {
        job.title.clone()
    };
    let reads = job.replies.heard.map(|heard| match heard {
        ApplyHeard::Received => "Received",
        ApplyHeard::Asks | ApplyHeard::Offer => "Asks you",
        ApplyHeard::Interview => "Interview",
        ApplyHeard::Rejected => "Rejected",
    });
    match reads {
        Some(reads) => format!("Placed with {with}. It reads {reads}."),
        None => format!("Placed with {with}."),
    }
}

/// Tells Mail where the user left a conversation.
fn told(run: &Run, mail: &Kept) -> Result<(), AppError> {
    let job = match mail.place {
        Place::On { job, .. } => run.db(|db| store::job(db, job))?,
        _ => None,
    };
    let state = job
        .as_ref()
        .and_then(|j| j.replies.heard)
        .map(|s| format!("{s:?}").to_lowercase());
    tell(
        &run.ctx,
        vec![(mail.thread.clone(), job.map(|j| j.key()), state)],
    );
    Ok(())
}

fn kept(run: &Run, id: &str) -> Result<Kept, AppError> {
    run.db(|db| found(db, id))?.ok_or_else(gone)
}

/// A job a mail can be put on.
fn taking(run: &Run, id: &str) -> Result<Job, AppError> {
    let job = views::one(run, id)?;
    if takes(&job) {
        Ok(job)
    } else {
        Err(AppError::validation("That job was not sent."))
    }
}

/// Where the user puts a mail. One from before the job's last send is kept with it and says
/// nothing of that send.
fn on(job: &Job, at: i64) -> Place {
    let older = job
        .sum
        .clicked_at
        .is_some_and(|click| at < click - placing::SLACK);
    Place::On {
        job: job.id,
        by_user: true,
        send: if older { 0 } else { send_of(job) },
    }
}

pub(crate) fn yes(run: &Run, id: &str) -> Result<Change, AppError> {
    let before = kept(run, id)?;
    let nothing = || AppError::validation("There is nothing to say yes to.");
    let Place::Maybe { job, send, .. } = before.place else {
        return Err(nothing());
    };
    let job = taking(run, &format!("j{job}"))?;
    // It waited on a send that is not the job's latest any more.
    if send != send_of(&job) {
        return Err(nothing());
    }
    let after = Kept {
        place: on(&job, before.at),
        ..before.clone()
    };
    put(run, &before, after, None, "Placed a mail")
}

pub(crate) fn other(run: &Run, input: &ApplyMailOtherInput) -> Result<Change, AppError> {
    let before = kept(run, &input.id)?;
    let (place, message) = match &input.job {
        Some(job) => (on(&taking(run, job)?, before.at), None),
        None => (Place::Nowhere, Some("Left the mail alone.")),
    };
    let after = Kept {
        place,
        ..before.clone()
    };
    put(run, &before, after, message, "Placed a mail")
}

pub(crate) fn done(run: &Run, id: &str) -> Result<Change, AppError> {
    let before = kept(run, id)?;
    let asks = matches!(before.kind, Some(ApplyHeard::Asks | ApplyHeard::Offer));
    if before.done || !asks || !matches!(before.place, Place::On { .. }) {
        return Err(AppError::validation("That mail asks for nothing now."));
    }
    let after = Kept {
        done: true,
        ..before.clone()
    };
    put(run, &before, after, Some("Marked done."), "Marked done")
}

/// Puts a mail back as it was, unless it was moved since.
pub(crate) fn undo(
    run: &Run,
    id: i64,
    mut before: Kept,
    after: &(Place, bool),
) -> Result<Change, AppError> {
    before.id = id;
    let now = run.now();
    let undone = run.with(|db, memory| {
        let Some(current) = all(db)?.into_iter().find(|m| m.id == id) else {
            return Ok(false);
        };
        if (&current.place, current.done) != (&after.0, after.1) {
            return Ok(false);
        }
        let jobs = store::all_jobs(db)?;
        let mut before = before.clone();
        let (old, new) = (job_of(&current.place), job_of(&before.place));
        // What the action settled is taken back with it.
        if let Some(job) = old
            && (old != new || before.settled.is_none())
        {
            unsettle(db, &current, job, now)?;
        }
        // Settled again only as that job stands now: by the same rule as any placing.
        if let Some(job) = new
            && before.settled.is_some()
            && current.settled.is_none()
        {
            before.settled = None;
            settle(db, memory, job, &mut before, now, false)?;
        }
        write(db, &before)?;
        for job in jobs
            .iter()
            .filter(|j| Some(j.id) == old || Some(j.id) == new)
        {
            restate(db, memory, job, now, false)?;
        }
        Ok(true)
    })?;
    if !undone {
        return Err(actions::late());
    }
    told(run, &before)?;
    Ok(change("Undone.", "Undone", before.subject.clone()))
}

/// Keeps an invented mail on a job, for the Sandbox.
#[cfg(feature = "invented")]
pub(crate) fn invent(
    db: &Connection,
    job: &Job,
    mail: &crate::invented::Reply,
    at: i64,
) -> rusqlite::Result<()> {
    let place = if mail.others.is_empty() {
        Place::On {
            job: job.id,
            by_user: false,
            send: send_of(job),
        }
    } else {
        Place::Maybe {
            job: job.id,
            others: mail.others.clone(),
            why: mail.why.into(),
            send: send_of(job),
        }
    };
    let slug = job.company.to_lowercase().replace(' ', "-");
    write(
        db,
        &Kept {
            id: 0,
            thread: format!("t-reply-{}", job.id),
            mail: format!("reply-{}", job.id),
            sender: format!("{} Careers <careers@{slug}.example>", job.company),
            subject: mail.subject.into(),
            at,
            kind: Some(mail.kind),
            sentence: mail.sentence.into(),
            asks: mail.asks.map(Into::into),
            by: mail.by.clone(),
            place,
            done: false,
            settled: None,
        },
    )
    .map(drop)
}
