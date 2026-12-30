//! One start of Auto Apply: the open database, the queue and the one job that runs.
//!
//! The database and the memory share one lock. No [`Reach`] call, nothing slow and nothing of the
//! engine happens while it is held. Stopping closes the database, so a session still under way can
//! write nothing afterwards: what it leaves behind is recovered at the next start, exactly as after
//! a crash.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rusqlite::Connection;
use talaria_core::{AppError, Asker, ErrorCode, ItemRef, ModuleContext, Note};

use crate::desk::SessionDesk;
use crate::guard;
use crate::heard;
use crate::line;
use crate::live::{self, Live};
use crate::logins::Vault;
use crate::messages;
use crate::posting;
use crate::proof;
use crate::reach::{Brief, Desk as _, Halt, Posting, Reach};
use crate::reading;
use crate::resumes::{self, Asked, Made};
use crate::setup::Setup;
use crate::store::{self, Event, Job};
use crate::theirs;
use crate::tidy;
use crate::types::{ApplyBusyWith, ApplyCostOn, ApplyMissing, ApplyState, ApplyStop};

/// The most jobs at one company that wait before the user picks.
const RIVALS: usize = 3;
/// The most stopped pages left open in the browser.
const OPEN_PAGES: usize = 5;
/// What `sent_resume` holds for one Resume made, which is no uploaded one's id.
const MADE: &str = "made";
/// How often what is missing is looked for again.
const LOOK: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(crate) struct Memory {
    /// The job that runs, and the way to stop it.
    pub running: Option<(i64, Halt)>,
    /// What the browser and AI lack; `None` until it was looked for.
    pub lacks: Option<Vec<ApplyMissing>>,
    /// Places in the browser to close.
    pub closing: Vec<String>,
    /// The queue waits out a fault of the world.
    pub hold: Option<Hold>,
    /// Whether Resume could give one; `None` while the link is off or before the first look.
    pub resume_ready: Option<bool>,
    /// The attempt under way.
    pub live: Live,
    /// The readings of an employer's version under way, by the job and the attempt that asked:
    /// one may outlast its attempt, and the job's last click waits for it.
    pub readings: HashSet<(i64, u32)>,
    /// The way to stop the cleaning of an old job's text, while one is cleaned.
    pub cleaning: Option<Halt>,
    /// No more old jobs are cleaned until Talaria starts again.
    pub clean_off: bool,
    /// Who sent each message that waits to be read, by its event, to say so in Activity.
    pub askers: HashMap<i64, Asker>,
    /// The way to stop the request that reads a message.
    pub hearing: Option<Halt>,
    /// Mail said that something new came.
    pub news: bool,
    /// What Mail was last asked about: the jobs that were sent, as they then were.
    pub asked_of: Option<String>,
    /// When to ask Mail again, after it could not be reached.
    pub ask_again: Option<i64>,
    /// Whether Mail could give when last looked.
    pub mail_ready: bool,
    /// When Mail was last asked, whatever came of it.
    pub asked_at: Option<i64>,
    /// When the last round that brought all Mail had was asked.
    pub round: Option<i64>,
    /// What to keep in Activity once the lock is let go.
    notes: Vec<Note>,
}

/// Why the queue waits after the browser, AI, the network or a usage limit failed.
#[derive(Debug, Clone)]
pub(crate) struct Hold {
    pub reason: String,
    /// Faults in a row.
    tries: u32,
    /// When it is tried again.
    pub until: i64,
    /// The user was told.
    told: bool,
}

/// The waits after the first, second and every later fault.
const WAITS: [i64; 3] = [60, 300, 900];

/// Whether a fault is the browser's, AI's or the network's, and not one of this page.
pub(crate) fn of_the_world(error: &AppError) -> bool {
    !matches!(error.code, ErrorCode::NotFound | ErrorCode::Validation)
}

struct State {
    db: Option<Connection>,
    memory: Memory,
}

pub(crate) struct Run {
    pub setup: Setup,
    pub ctx: ModuleContext,
    pub reach: Arc<dyn Reach>,
    state: Mutex<State>,
    rung: Mutex<u64>,
    bell: Condvar,
    stopped: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn unreadable(e: rusqlite::Error) -> AppError {
    AppError::io("Auto Apply could not read or keep what it holds.", e)
}

pub(crate) fn vault_failed(e: std::io::Error) -> AppError {
    AppError::io("The saved sign-ins could not be read or kept.", e)
}

/// Keeps in Activity, once the lock is let go, that a job was applied to or stopped.
pub(crate) fn note(memory: &mut Memory, job: &Job, title: &str, detail: String) {
    memory.notes.push(Note {
        kind: "apply".into(),
        title: title.into(),
        detail,
        item: Some(ItemRef::new("apply", &job.key())),
        failed: false,
    });
}

/// The line of a stopped job, in a few words.
pub(crate) fn why(stop: ApplyStop) -> &'static str {
    use ApplyStop as S;
    match stop {
        S::Questions => "Has questions for you",
        S::Review => "Ready for you to look at",
        S::Captcha => "Asks for a check only you can do",
        S::Code => "Asks for a code from your mail",
        S::Unclear => "Sent, but nothing confirms it",
        S::Stuck => "Could not get through the form",
        S::Pick => "Several jobs at this company: pick",
        S::Trouble => "Something outside the job got in the way",
        S::Closed => "The posting is closed",
        S::NotEligible => "Not for you by its rules",
        S::CompanyLimit => "The company takes no more for now",
        S::AlreadyApplied => "You have applied before",
        S::NotApplying => "Not applying",
        S::NoWay => "No way to apply",
    }
}

/// Closes pages beyond the latest few stopped ones.
fn trim_pages(db: &Connection, memory: &mut Memory) -> rusqlite::Result<()> {
    let mut open: Vec<Job> = store::jobs(db)?
        .into_iter()
        .filter(|j| j.page_open && j.state == ApplyState::Stopped)
        .collect();
    open.sort_by_key(|j| std::cmp::Reverse(j.stopped));
    for mut job in open.into_iter().skip(OPEN_PAGES) {
        job.page_open = false;
        memory.closing.push(job.space());
        store::save(db, &job)?;
    }
    Ok(())
}

/// Stops a job and keeps it.
pub(crate) fn stop(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    stop: ApplyStop,
    now: i64,
) -> rusqlite::Result<()> {
    job.state = ApplyState::Stopped;
    job.stop = Some(stop);
    job.why = String::new();
    job.again = false;
    job.by_user = false;
    job.same_as = None;
    job.at = now;
    job.stopped = store::number(db, "stops")? + 1;
    store::set_meta(db, "stops", Some(&job.stopped.to_string()))?;
    let record = store::record(db, job.id, &job.company)?;
    // The word for a second application was for one last click, and this one had it.
    if record.clicked {
        job.twice = false;
    }
    let seen = !record.pages.is_empty();
    job.page_open = seen && job.waits();
    if seen && !job.page_open {
        memory.closing.push(job.space());
    }
    if job.waits() {
        store::set_meta(db, "tell", Some("1"))?;
    }
    store::save(db, job)?;
    trim_pages(db, memory)
}

/// As [`stop`], for what Auto Apply did by itself: Activity says so. Once a last click counts,
/// every such stop is unclear, unless the page itself says the posting is closed or was applied
/// to before.
pub(crate) fn stopped_by_itself(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    kind: ApplyStop,
    now: i64,
) -> rusqlite::Result<()> {
    let record = store::record(db, job.id, &job.company)?;
    // The site has said it went through: whatever stops the session now stops nothing.
    if let Some(sentence) = proof::after_the_click(job, &record) {
        return applied(db, memory, job, &sentence, now);
    }
    let page = record.pages.last().map_or("", |(_, p)| &p.text);
    let said = match kind {
        ApplyStop::Closed => guard::says_closed(page),
        ApplyStop::AlreadyApplied => guard::says_applied_before(page),
        _ => false,
    };
    let kind = if record.clicked && !said {
        ApplyStop::Unclear
    } else {
        kind
    };
    stop(db, memory, job, kind, now)?;
    let sentence = match kind {
        ApplyStop::Closed => guard::closed_sentence(page),
        ApplyStop::AlreadyApplied => guard::applied_before_sentence(page),
        _ => None,
    };
    if let Some(sentence) = sentence {
        job.why = format!("“{sentence}”");
        store::save(db, job)?;
    }
    note(
        memory,
        job,
        "Stopped",
        format!("{}. {}", job.about(), why(kind)),
    );
    Ok(())
}

pub(crate) fn applied(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    words: &str,
    now: i64,
) -> rusqlite::Result<()> {
    job.state = ApplyState::Applied;
    job.stop = None;
    job.why = String::new();
    job.again = false;
    job.at = now;
    job.applied = Some(now);
    job.twice = false;
    job.confirmation = Some(words.into());
    job.page_open = false;
    memory.closing.push(job.space());
    store::save(db, job)?;
    note(memory, job, "Applied", job.about());
    Ok(())
}

/// The company takes no more: its other queued jobs stop too.
pub(crate) fn company_limit(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    now: i64,
) -> rusqlite::Result<()> {
    stopped_by_itself(db, memory, job, ApplyStop::CompanyLimit, now)?;
    let company = job.company_key();
    for mut other in store::jobs(db)? {
        if other.id != job.id && other.state == ApplyState::Queued && other.company_key() == company
        {
            stopped_by_itself(db, memory, &mut other, ApplyStop::CompanyLimit, now)?;
        }
    }
    Ok(())
}

/// More than a few jobs waiting at one company stop for the user to pick. Returns whether `job`
/// was one of them.
pub(crate) fn rivals(
    db: &Connection,
    memory: &mut Memory,
    job: &Job,
    now: i64,
) -> rusqlite::Result<bool> {
    let company = job.company_key();
    if company.is_empty() || job.picked {
        return Ok(false);
    }
    let waiting: Vec<Job> = store::jobs(db)?
        .into_iter()
        .filter(|j| j.company_key() == company)
        .filter(|j| matches!(j.state, ApplyState::Queued | ApplyState::Running) || j.waits())
        .collect();
    if waiting.len() <= RIVALS {
        return Ok(false);
    }
    let mut stopped = false;
    for mut other in waiting {
        let now_running = other.id == job.id;
        // What the user approved or had tried already is left alone. A job being read for the
        // first time is in its first attempt and has not been tried yet.
        let tried = other.approved
            || other.attempt > u32::from(now_running)
            || !store::record(db, other.id, &other.company)?
                .answers
                .is_empty();
        if !other.picked && !tried && (other.state == ApplyState::Queued || now_running) {
            stopped |= now_running;
            stop(db, memory, &mut other, ApplyStop::Pick, now)?;
        }
    }
    Ok(stopped)
}

/// What becomes of a job that was running when its session was lost: after a last click it is
/// unclear, before one it is queued once more. It is never sent twice.
pub(crate) fn recover(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    now: i64,
) -> rusqlite::Result<()> {
    if job.state != ApplyState::Running {
        return Ok(());
    }
    let record = store::record(db, job.id, &job.company)?;
    if record.clicked {
        stopped_by_itself(db, memory, job, ApplyStop::Unclear, now)?;
    } else {
        job.state = ApplyState::Queued;
        store::save(db, job)?;
    }
    // The attempt ran until the last thing it wrote.
    let why = "Talaria closed before it was done, so it was queued again";
    live::end(db, job, Some(why), record.last_at, false)
}

/// A fault of one page: one fresh attempt, then the job's trouble.
pub(crate) fn fault(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    why: &str,
    now: i64,
) -> rusqlite::Result<()> {
    if job.fresh || store::record(db, job.id, &job.company)?.clicked {
        stopped_by_itself(db, memory, job, ApplyStop::Trouble, now)?;
        if job.stop == Some(ApplyStop::Trouble) {
            job.why = why.into();
        }
    } else {
        job.fresh = true;
        job.state = ApplyState::Queued;
        job.before.push(format!("Ran into trouble: {why}"));
        memory.closing.push(job.space());
    }
    store::save(db, job)
}

/// The sticking point of an attempt that did not get through: one fresh one, then it stops.
pub(crate) fn stuck(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    why: &str,
    now: i64,
) -> rusqlite::Result<()> {
    let record = store::record(db, job.id, &job.company)?;
    if record.clicked {
        stopped_by_itself(db, memory, job, ApplyStop::Unclear, now)
    } else if !record.open.is_empty() {
        stopped_by_itself(db, memory, job, ApplyStop::Questions, now)
    } else {
        let at = record.pages.last().map_or("the posting", |(_, p)| &p.title);
        let said = if why.trim().is_empty() {
            format!("Stuck at {at}")
        } else {
            format!("Stuck at {at}: {why}")
        };
        if job.fresh {
            stopped_by_itself(db, memory, job, ApplyStop::Stuck, now)?;
            job.why = said;
            return store::save(db, job);
        }
        job.fresh = true;
        job.state = ApplyState::Queued;
        job.before.push(said);
        // The fresh one starts from the posting.
        memory.closing.push(job.space());
        store::save(db, job)
    }
}

/// Why a posting is not for the user, if it is not.
/// Why a posting is not for the user: a sentence, and whether it is our own rather than the
/// posting's.
pub(crate) struct Rule {
    pub said: String,
    pub ours: bool,
    /// The limit it goes past, in words.
    pub limit: Option<String>,
}

pub(crate) fn ruled_out(posting: &Posting, limits: &crate::types::ApplyLimits) -> Option<Rule> {
    let quoted_as = |said: &String, limit: String| Rule {
        said: said.clone(),
        ours: false,
        limit: Some(limit),
    };
    let page = squash(posting.text());
    // A sentence it quotes must be on the page, or the rule is ignored.
    let quoted = |s: &str| !s.trim().is_empty() && page.contains(&squash(s));
    if let (Some(max), Some((years, sentence))) = (limits.max_years, &posting.years)
        && *years > max
        && quoted(sentence)
    {
        return Some(quoted_as(sentence, format!("your limit is {max}")));
    }
    if let (Some(year), Some((years, sentence))) = (limits.graduation_year, &posting.graduation)
        && !years.is_empty()
        && !years.contains(&year)
        && quoted(sentence)
    {
        return Some(quoted_as(sentence, format!("you graduated in {year}")));
    }
    elsewhere(posting, limits).map(|said| Rule {
        said,
        ours: true,
        limit: None,
    })
}

/// One name for a country that goes by several.
fn country_name(name: &str) -> String {
    let name = squash(&name.replace('.', ""));
    match name.as_str() {
        "usa" | "us" | "united states of america" | "america" => "united states",
        "uk" | "great britain" | "england" => "united kingdom",
        "uae" => "united arab emirates",
        "bharat" => "india",
        other => other,
    }
    .to_string()
}

/// A place rules a job out only when its country is known and neither it nor the city is wanted.
fn elsewhere(posting: &Posting, limits: &crate::types::ApplyLimits) -> Option<String> {
    let country = country_name(&posting.country);
    if limits.places.is_empty() || country.is_empty() || posting.remote && limits.remote {
        return None;
    }
    let place = squash(&posting.place);
    let wanted = limits.places.iter().any(|wanted| {
        let name = squash(wanted);
        !name.is_empty()
            && (country_name(wanted) == country
                || !place.is_empty() && (place.contains(&name) || name.contains(&place)))
    });
    let said = posting.country.trim();
    let city = posting.place.trim();
    (!wanted).then(|| {
        if city.is_empty() || squash(city).contains(&squash(said)) {
            format!(
                "The job is in {}.",
                if city.is_empty() { said } else { city }
            )
        } else {
            format!("The job is in {city}, {said}.")
        }
    })
}

/// Text as quotes are compared: one space, lower case.
pub(crate) fn squash(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Keeps what was read of the posting. `true` when the job goes on to be filled.
fn read_posting(
    db: &Connection,
    memory: &mut Memory,
    job: &mut Job,
    posting: &Posting,
    now: i64,
) -> rusqlite::Result<bool> {
    job.read = true;
    job.title.clone_from(&posting.title);
    if !job.company_set {
        job.company.clone_from(&posting.company);
    }
    job.place.clone_from(&posting.place);
    job.number.clone_from(&posting.number);
    job.undescribed = !posting.describes;
    if !posting.address.is_empty() {
        job.address = posting::address(&posting.address);
    }
    job.at = now;
    store::set_description(db, job.id, &posting.description)?;
    if let Some(reading) = &posting.reading {
        reading.mark(job);
        let mut kept = reading::kept(db, job.id)?.unwrap_or_default();
        kept.reading = Some(reading.clone());
        reading::keep(db, job.id, &kept)?;
    }
    store::save(db, job)?;
    if posting.closed {
        stopped_by_itself(db, memory, job, ApplyStop::Closed, now)?;
        let said = guard::closed_sentence(posting.text()).or(posting.closed_quote.as_deref());
        if let Some(sentence) = said {
            job.why = format!("“{sentence}”");
            store::save(db, job)?;
        }
        return Ok(false);
    }
    let company = job.company_key();
    let id = |j: &Job, company: &str| {
        posting::same(
            &posting::Id {
                address: &job.address,
                title: &job.title,
                number: job.number.as_deref(),
                company: &job.company_key(),
            },
            &posting::Id {
                address: &j.address,
                title: &j.title,
                number: j.number.as_deref(),
                company,
            },
        )
    };
    let sent = |j: &Job| j.applied.is_some() || j.sum.click.is_some();
    let twin = store::all_jobs(db)?.into_iter().find(|j| {
        j.id != job.id
            && !job.twice
            && (sent(j) || !j.removed && j.id < job.id && j.read)
            && id(j, &j.company_key())
    });
    if let Some(twin) = twin {
        let kind = if sent(&twin) {
            ApplyStop::AlreadyApplied
        } else {
            ApplyStop::NotApplying
        };
        stopped_by_itself(db, memory, job, kind, now)?;
        job.same_as = Some(twin.key());
        job.why = if sent(&twin) {
            format!(
                "The same posting as {}. {}",
                twin.about(),
                theirs::MAYBE_TWICE
            )
        } else {
            format!("The same posting as {}", twin.about())
        };
        store::save(db, job)?;
        return Ok(false);
    }
    let limited = store::jobs(db)?.into_iter().any(|j| {
        j.id != job.id && j.stop == Some(ApplyStop::CompanyLimit) && j.company_key() == company
    });
    if limited && !job.anyway && !job.picked {
        stopped_by_itself(db, memory, job, ApplyStop::CompanyLimit, now)?;
        return Ok(false);
    }
    if !job.anyway
        && let Some(rule) = ruled_out(posting, &store::profile(db)?.limits)
    {
        job.rule = Some(rule.said);
        job.rule_ours = rule.ours;
        job.limit = rule.limit;
        stopped_by_itself(db, memory, job, ApplyStop::NotEligible, now)?;
        return Ok(false);
    }
    if rivals(db, memory, job, now)? {
        return Ok(false);
    }
    Ok(true)
}

/// The resume a job goes with.
pub(crate) enum Going<'a> {
    /// One Resume made for it.
    Made(&'a Made),
    Uploaded(&'a crate::profile::Resume),
}

impl Going<'_> {
    pub fn file(&self, run: &Run) -> std::path::PathBuf {
        match self {
            Self::Made(made) => resumes::folder(&run.ctx).join(&made.file),
            Self::Uploaded(resume) => run.resume_file(&resume.id),
        }
    }

    fn text(&self) -> &str {
        match self {
            Self::Made(made) => &made.text,
            Self::Uploaded(resume) => &resume.text,
        }
    }
}

/// The uploaded resume the user chose for the job, while it is kept.
fn chosen<'a>(
    profile: &'a crate::profile::Profile,
    job: &Job,
) -> Option<&'a crate::profile::Resume> {
    let id = job.resume.as_ref()?;
    profile.resumes.iter().find(|r| r.id == *id)
}

/// The one the user chose, else the one made for the job, else the uploaded one the user
/// approved, else the one whose "about" fits the title best.
pub(crate) fn going<'a>(profile: &'a crate::profile::Profile, job: &'a Job) -> Option<Going<'a>> {
    if let Some(resume) = chosen(profile, job) {
        return Some(Going::Uploaded(resume));
    }
    if let Some(made) = &job.made {
        return Some(Going::Made(made));
    }
    let title = squash(&job.title);
    let fit = |r: &crate::profile::Resume| {
        r.about
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 3 && title.contains(w))
            .count()
    };
    profile
        .resumes
        .iter()
        .find(|r| job.approved && job.sent_resume.as_ref() == Some(&r.id))
        .or_else(|| profile.resumes.iter().max_by_key(|r| (fit(r), r.usual)))
        .map(Going::Uploaded)
}

/// The posting as a session is given it: an old job's in the sections it was cleaned into.
fn given(db: &Connection, job: i64) -> rusqlite::Result<String> {
    let sections = reading::kept(db, job)?
        .filter(|k| k.cleaned)
        .and_then(|k| k.reading)
        .map(|r| r.text())
        .filter(|text| !text.is_empty());
    sections.map_or_else(|| store::description(db, job), Ok)
}

/// The job as the work needs it.
pub(crate) fn brief(run: &Run, db: &Connection, job: &Job) -> rusqlite::Result<Brief> {
    let profile = store::profile(db)?;
    let record = store::record(db, job.id, &job.company)?;
    let resume = going(&profile, job);
    Ok(Brief {
        job: job.key(),
        space: job.space(),
        link: job.link.clone(),
        title: job.title.clone(),
        company: job.company.clone(),
        description: given(db, job.id)?,
        profile: profile.lines(&job.company),
        resume: resume.as_ref().map(|r| r.file(run)),
        resume_text: resume.as_ref().map_or("", Going::text).to_owned(),
        stretched: match &resume {
            Some(Going::Made(made)) => made.stretched.clone(),
            _ => Vec::new(),
        },
        told: job.told.clone(),
        before: job.before.clone(),
        answered: record
            .applying()
            .map(|a| (a.question.clone(), a.value.clone()))
            .collect(),
        review: job.review,
        approved: job.approved,
        attempt: job.attempt,
    })
}

/// What keeps the queue from running, apart from the user's pause.
pub(crate) fn missing(
    db: &Connection,
    memory: &Memory,
    linked: bool,
) -> rusqlite::Result<Vec<ApplyMissing>> {
    let profile = store::profile(db)?;
    let mut missing = Vec::new();
    if profile.facts.is_empty() {
        missing.push(ApplyMissing::Profile);
    }
    // Resume gives one where the user allowed it, unless it cannot.
    if profile.resumes.is_empty() && !(linked && memory.resume_ready != Some(false)) {
        missing.push(ApplyMissing::Resume);
    }
    missing.extend(memory.lacks.clone().unwrap_or_default());
    Ok(missing)
}

impl Run {
    pub fn open(setup: Setup, ctx: ModuleContext) -> Result<Arc<Self>, AppError> {
        let (db, damaged) =
            store::open(ctx.data_dir()).map_err(|e| AppError::new(ErrorCode::Io, e.to_string()))?;
        let reach = setup.reach(&ctx);
        let run = Arc::new(Self {
            setup,
            ctx,
            reach,
            state: Mutex::new(State {
                db: Some(db),
                memory: Memory::default(),
            }),
            rung: Mutex::new(0),
            bell: Condvar::new(),
            stopped: AtomicBool::new(false),
        });
        // What was running when Talaria quit or crashed.
        let now = run.now();
        run.with(|db, memory| {
            for mut job in store::jobs(db)? {
                recover(db, memory, &mut job, now)?;
            }
            messages::restarted(db, memory, now)
        })?;
        run.flush();
        if damaged {
            run.record(Note {
                kind: "apply".into(),
                title: "Auto Apply started afresh".into(),
                detail: "What was held could not be read.".into(),
                item: None,
                failed: true,
            });
        }
        Ok(run)
    }

    pub fn begin(self: &Arc<Self>) -> Result<(), AppError> {
        let run = self.clone();
        thread::Builder::new()
            .name("talaria-apply".into())
            .spawn(move || {
                while !run.stopped() {
                    let heard = *lock(&run.rung);
                    // A fault must not leave the queue silently dead.
                    let again = catch_unwind(AssertUnwindSafe(|| run.step()));
                    if again.is_err() {
                        run.broke();
                    }
                    if !matches!(again, Ok(true)) {
                        run.sleep(heard);
                    }
                }
            })
            .map(drop)
            .map_err(|e| AppError::io("Auto Apply could not start.", e))?;
        // Mail is asked beside the queue too: it may take its time.
        heard::begin(self)?;
        // Messages are read beside the queue: a form being filled holds none of them up.
        let run = self.clone();
        thread::Builder::new()
            .name("talaria-apply-messages".into())
            .spawn(move || {
                while !run.stopped() {
                    let heard = *lock(&run.rung);
                    let read = catch_unwind(AssertUnwindSafe(|| messages::read_next(&run)));
                    if read.is_err() {
                        messages::give_up(&run);
                    }
                    if !matches!(read, Ok(true)) {
                        run.sleep(heard);
                    }
                }
            })
            .map(drop)
            .map_err(|e| AppError::io("Auto Apply could not start.", e))
    }

    /// Takes the saved passwords out of words that are kept or shown.
    pub fn scrubbed(&self, text: &str) -> String {
        let Ok(vault) = self.sheet() else {
            return String::new();
        };
        let sheet = vault.sheet;
        sheet
            .logins
            .into_iter()
            .filter_map(|l| l.password)
            .chain(sheet.sign_up.map(|s| s.password))
            .filter(|p| p.chars().count() > 3)
            .fold(text.to_owned(), |text, p| text.replace(&p, "[hidden]"))
    }

    /// Closes pages, looks for what is missing and runs the next job. `true` when it ran one.
    fn step(self: &Arc<Self>) -> bool {
        self.close_pages();
        let lacks = self.reach.missing();
        let changed = self.memory(|m| {
            let changed = m.lacks.as_ref() != Some(&lacks);
            m.lacks = Some(lacks);
            changed
        });
        if matches!(changed, Ok(true)) {
            self.changed();
        }
        self.look_for_resume();
        if let Ok(Some((id, session, halt, brief, read))) = self.take() {
            self.changed();
            self.work(id, session, &halt, brief, read);
            let _ = self.memory(|m| m.running = None);
            self.changed();
            true
        } else {
            self.tell();
            tidy::start(self);
            false
        }
    }

    /// Asks whether Resume could give one, with no lock held: it takes Resume's.
    fn look_for_resume(&self) {
        let ready = resumes::allowed(&self.ctx).then(|| {
            let offers = self.ctx.offers();
            offers.unavailable(resumes::FROM, resumes::OFFER).is_none()
        });
        let changed = self.memory(|m| std::mem::replace(&mut m.resume_ready, ready) != ready);
        if matches!(changed, Ok(true)) {
            self.changed();
        }
    }

    /// Takes the next job off the queue, if one may run.
    #[allow(clippy::type_complexity)]
    fn take(&self) -> Result<Option<(i64, u32, Halt, Brief, bool)>, AppError> {
        let now = self.now();
        let linked = resumes::allowed(&self.ctx);
        self.with(|db, memory| {
            let waits = memory.hold.as_ref().is_some_and(|h| h.until > now);
            let lacks = !missing(db, memory, linked)?.is_empty();
            if waits || lacks || store::meta(db, "paused")?.is_some() {
                return Ok(None);
            }
            // A job with a message not read yet waits for that: it may say not to.
            let unread = messages::unread(db)?;
            let next = store::jobs(db)?
                .into_iter()
                .filter(|j| j.state == ApplyState::Queued && !unread.contains(&j.id))
                .min_by_key(line::turn);
            let Some(mut job) = next else {
                return Ok(None);
            };
            job.state = ApplyState::Running;
            job.stop = None;
            job.attempt += 1;
            job.at = now;
            job.page_open = false;
            store::save(db, &job)?;
            store::add(db, job.id, now, &Event::Attempt)?;
            memory.live.begin(job.id, job.attempt, now);
            let halt = Halt::default();
            memory.running = Some((job.id, halt.clone()));
            let brief = brief(self, db, &job)?;
            Ok(Some((job.id, job.attempt, halt, brief, job.read)))
        })
    }

    /// Does something to the job, if this session still runs it.
    pub fn on_job<T>(
        &self,
        id: i64,
        session: u32,
        work: impl FnOnce(&Connection, &mut Memory, &mut Job) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, AppError> {
        let found = self.with(|db, memory| {
            let job = store::job(db, id)?
                .filter(|j| !j.removed && j.state == ApplyState::Running && j.attempt == session);
            job.map(|mut job| work(db, memory, &mut job)).transpose()
        });
        self.flush();
        found
    }

    fn work(self: &Arc<Self>, id: i64, session: u32, halt: &Halt, brief: Brief, read: bool) {
        if !read {
            let desk = SessionDesk::new(self.clone(), id, session, &brief);
            desk.busy(ApplyBusyWith::Reading);
            let posting = self.reach.read(&brief, &desk, halt);
            desk.busy(ApplyBusyWith::Thinking);
            if halt.halted() {
                return;
            }
            let posting = match posting {
                Ok(posting) => posting,
                Err(e) => return self.trouble(id, session, &e),
            };
            let now = self.moment(id);
            let goes_on = self.on_job(id, session, |db, memory, job| {
                if let Some(usd) = posting.usd {
                    let on = ApplyCostOn::Reading;
                    store::add(db, job.id, now, &Event::Cost { on, usd })?;
                }
                read_posting(db, memory, job, &posting, now)
            });
            if !matches!(goes_on, Ok(Some(true))) {
                let _ = self.memory(|m| m.hold = None);
                return;
            }
            self.changed();
        }
        if !self.resume_from_resume(id, session, halt) {
            return;
        }
        let ready = self.on_job(id, session, |db, _, job| {
            let profile = store::profile(db)?;
            let (name, kept) = match going(&profile, job) {
                Some(Going::Made(made)) => (Some(made.name.clone()), Some(MADE.to_string())),
                Some(Going::Uploaded(r)) => (Some(r.name.clone()), Some(r.id.clone())),
                None => (None, None),
            };
            job.sent_with = name;
            job.sent_resume = kept;
            store::save(db, job)?;
            crate::run::brief(self, db, job)
        });
        let Ok(Some(brief)) = ready else {
            return;
        };
        let desk = Arc::new(SessionDesk::new(self.clone(), id, session, &brief));
        let result = self.reach.attempt(&brief, desk.clone(), halt);
        // Also of a session that was stopped: it cost what it cost.
        desk.settle();
        if halt.halted() {
            return;
        }
        if let Err(e) = result {
            return self.trouble(id, session, &e);
        }
        // The browser and AI did their part.
        let _ = self.memory(|m| m.hold = None);
        // The session is over and said nothing.
        let now = self.moment(id);
        let _ = self.on_job(id, session, |db, memory, job| {
            stuck(db, memory, job, "the session ended without a word", now)
        });
    }

    /// Has Resume make the job's resume, when it is to and the job has none. `false` when the
    /// attempt goes no further.
    fn resume_from_resume(self: &Arc<Self>, id: i64, session: u32, halt: &Halt) -> bool {
        if !resumes::allowed(&self.ctx) {
            return true;
        }
        let wanted = self.on_job(id, session, |db, memory, job| {
            let profile = store::profile(db)?;
            // What was approved goes as it was seen.
            if job.made.is_some() || job.approved || chosen(&profile, job).is_some() {
                return Ok(None);
            }
            job.unmade = None;
            store::save(db, job)?;
            let step = Event::Step {
                text: "Making the resume".into(),
                trouble: false,
            };
            let now = memory.live.moment(job.id).unwrap_or_else(|| self.now());
            store::add(db, job.id, now, &step)?;
            memory.live.busy_with(ApplyBusyWith::Resume);
            Ok(Some((job.clone(), store::description(db, job.id)?)))
        });
        let Ok(Some(wanted)) = wanted else {
            return false;
        };
        let Some((job, posting)) = wanted else {
            return true;
        };
        self.changed();
        let asked = resumes::ask(self, &job, &posting, halt);
        let now = self.moment(id);
        let goes_on = self.on_job(id, session, |db, memory, job| {
            memory.live.busy_with(ApplyBusyWith::Thinking);
            match asked {
                Asked::Halted => return Ok(false),
                Asked::Paused => {
                    job.state = ApplyState::Queued;
                    store::save(db, job)?;
                    return Ok(false);
                }
                Asked::Given(made) => {
                    // The posting was judged before there was a resume that stretches anything.
                    if let Some(mut kept) = reading::kept(db, job.id)?
                        && let Some(read) = &mut kept.reading
                    {
                        read.cap(&made.stretched);
                        read.mark(job);
                        reading::keep(db, job.id, &kept)?;
                    }
                    job.made = Some(*made);
                }
                Asked::Failed(why) => {
                    if store::profile(db)?.resumes.is_empty() {
                        stopped_by_itself(db, memory, job, ApplyStop::Trouble, now)?;
                        job.why = format!("{why} Add a resume in Auto Apply, or try again.");
                        store::save(db, job)?;
                        return Ok(false);
                    }
                    job.unmade = Some(why);
                }
            }
            store::save(db, job)?;
            Ok(true)
        });
        self.changed();
        matches!(goes_on, Ok(Some(true))) && !halt.halted()
    }

    /// The browser or AI failed. A fault of the world puts the job back and holds the queue; one
    /// of this page is the job's own.
    fn trouble(&self, id: i64, session: u32, error: &AppError) {
        let now = self.moment(id);
        let _ = self.on_job(id, session, |db, memory, job| {
            if store::record(db, job.id, &job.company)?.clicked {
                return stopped_by_itself(db, memory, job, ApplyStop::Unclear, now);
            }
            if !of_the_world(error) {
                return fault(db, memory, job, &error.message, now);
            }
            let before = memory.hold.take();
            // It fails while others go through: the fault is its own after all.
            if before.is_none() && job.faults >= 3 {
                return fault(db, memory, job, &error.message, now);
            }
            job.faults += 1;
            job.state = ApplyState::Queued;
            store::save(db, job)?;
            let tries = before.as_ref().map_or(0, |h| h.tries) + 1;
            let wait = WAITS[usize::try_from(tries - 1).map_or(2, |n| n.min(2))];
            memory.hold = Some(Hold {
                reason: error.message.clone(),
                tries,
                until: now + wait,
                told: before.is_some_and(|h| h.told),
            });
            Ok(())
        });
    }

    fn broke(&self) {
        let now = self.now();
        let _ = self.with(|db, memory| {
            if let Some((id, halt)) = memory.running.take() {
                halt.halt();
                if let Some(mut job) = store::job(db, id)?
                    && job.state == ApplyState::Running
                {
                    stopped_by_itself(db, memory, &mut job, ApplyStop::Trouble, now)?;
                }
            }
            Ok(())
        });
        self.flush();
        self.changed();
    }

    /// One notification, when nothing more can run and something waits.
    fn tell(&self) {
        // A first fault may pass by itself; one that stays is worth a word, once.
        let held = self.memory(|m| {
            let hold = m.hold.as_mut().filter(|h| h.tries > 1)?;
            (!std::mem::replace(&mut hold.told, true)).then(|| hold.reason.clone())
        });
        if let Ok(Some(reason)) = held {
            (self.setup.tell)("Auto Apply is waiting", &reason);
        }
        if matches!(self.memory(|m| m.hold.is_some()), Ok(true)) {
            return;
        }
        let linked = resumes::allowed(&self.ctx);
        let waiting = self.with(|db, memory| {
            // Before the first look, nothing is known.
            if store::meta(db, "tell")?.is_none() || memory.lacks.is_none() {
                return Ok(0);
            }
            let held =
                store::meta(db, "paused")?.is_some() || !missing(db, memory, linked)?.is_empty();
            let jobs = store::jobs(db)?;
            if !held && jobs.iter().any(|j| j.state == ApplyState::Queued) {
                return Ok(0);
            }
            store::set_meta(db, "tell", None)?;
            Ok(jobs.iter().filter(|j| j.waits() && !j.by_user).count())
        });
        let line = match waiting {
            Ok(1) => "1 job waits for you.".to_string(),
            Ok(n) if n > 1 => format!("{n} jobs wait for you."),
            _ => return,
        };
        (self.setup.tell)("Auto Apply", &line);
    }

    fn close_pages(&self) {
        let closing = self.memory(|m| std::mem::take(&mut m.closing));
        for space in closing.unwrap_or_default() {
            self.reach.close(&space);
        }
    }

    /// How often the threads were woken, to sleep until the next time.
    pub fn rung(&self) -> u64 {
        *lock(&self.rung)
    }

    pub fn sleep(&self, heard: u64) {
        let mut rung = lock(&self.rung);
        while *rung == heard && !self.stopped() {
            let (next, timeout) = self
                .bell
                .wait_timeout(rung, LOOK)
                .unwrap_or_else(PoisonError::into_inner);
            rung = next;
            if timeout.timed_out() {
                break;
            }
        }
    }

    /// Wakes the queue: there is something to do.
    pub fn ring(&self) {
        *lock(&self.rung) += 1;
        self.bell.notify_all();
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Ends the queue without waiting for a session: the caller holds the module's lock. With the
    /// database closed, under the same lock as every write, nothing is kept afterwards.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        {
            let mut state = lock(&self.state);
            if let Some((_, halt)) = state.memory.running.take() {
                halt.halt();
            }
            if let Some(halt) = state.memory.cleaning.take() {
                halt.halt();
            }
            if let Some(halt) = state.memory.hearing.take() {
                halt.halt();
            }
            state.db = None;
            state.memory = Memory::default();
        }
        self.ring();
    }

    /// Does `work` on the database and the memory, in one transaction.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&Connection, &mut Memory) -> rusqlite::Result<T>,
    ) -> Result<T, AppError> {
        let mut state = lock(&self.state);
        let State { db, memory } = &mut *state;
        let Some(db) = db else {
            return Err(AppError::validation("Auto Apply is turned off."));
        };
        let all = db.unchecked_transaction().map_err(unreadable)?;
        let done = work(&all, memory).map_err(unreadable)?;
        live::settle(&all, memory, self.now()).map_err(unreadable)?;
        all.commit().map_err(unreadable)?;
        Ok(done)
    }

    pub fn db<T>(
        &self,
        work: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, AppError> {
        self.with(|db, _| work(db))
    }

    pub fn memory<T>(&self, work: impl FnOnce(&mut Memory) -> T) -> Result<T, AppError> {
        self.with(|_, memory| Ok(work(memory)))
    }

    /// Records what was done, outside the lock.
    pub fn flush(&self) {
        let notes = self.memory(|m| std::mem::take(&mut m.notes));
        for note in notes.unwrap_or_default() {
            self.record(note);
        }
    }

    fn record(&self, note: Note) {
        if !self.stopped() {
            // Without Activity there is nowhere to say so.
            let _ = self.ctx.record(note);
        }
    }

    pub fn changed(&self) {
        if !self.stopped() {
            self.ctx.changed();
        }
    }

    /// Now, for what is written about a job: while its attempt runs, the time it has taken is
    /// counted by a clock that only goes forward.
    pub fn moment(&self, id: i64) -> i64 {
        let running = self.memory(|m| m.live.moment(id));
        running.ok().flatten().unwrap_or_else(|| self.now())
    }

    pub fn now(&self) -> i64 {
        (self.setup.clock.now)()
    }

    pub fn local(&self, seconds: i64) -> String {
        (self.setup.clock.local)(seconds)
    }

    pub fn resume_file(&self, id: &str) -> std::path::PathBuf {
        self.ctx
            .data_dir()
            .join("resumes")
            .join(format!("{id}.pdf"))
    }

    /// What was deleted leaves the database's log as well.
    pub fn scrub_deleted(&self) -> Result<(), AppError> {
        let state = lock(&self.state);
        if let Some(db) = &state.db {
            db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .map_err(unreadable)?;
        }
        Ok(())
    }

    /// The sign-ins as they are.
    pub fn sheet(&self) -> Result<Vault, AppError> {
        let _held = lock(&self.state);
        Vault::load(self.ctx.data_dir()).map_err(vault_failed)
    }

    /// The sign-ins. Read and written under the lock, so no change is lost.
    pub fn vault<T>(
        &self,
        work: impl FnOnce(&mut Vault) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let state = lock(&self.state);
        if state.db.is_none() {
            return Err(AppError::validation("Auto Apply is turned off."));
        }
        let dir = self.ctx.data_dir();
        let mut vault = Vault::load(dir).map_err(vault_failed)?;
        let done = work(&mut vault)?;
        vault.store(dir).map_err(vault_failed)?;
        Ok(done)
    }
}
