//! `apply.db`: the jobs, everything that happened to each, the profile and what can be undone.
//! A job's own row says where it stands; what was seen, answered, asked and clicked is only ever
//! added to.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ring::rand::SecureRandom as _;
use rusqlite::{Connection, OptionalExtension, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::guard;
use crate::heard::{self, Standing};
use crate::profile::{self, Profile};
use crate::resumes::Made;
use crate::run::squash;
use crate::types::{
    ApplyAsks, ApplyBasis, ApplyCostOn, ApplyDoingKind, ApplyFit, ApplyGave, ApplyHeard,
    ApplyStage, ApplyState, ApplyStop,
};

const VERSION: i64 = 3;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS job (
    id INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS event (
    id INTEGER PRIMARY KEY AUTOINCREMENT, job INTEGER NOT NULL, at INTEGER NOT NULL,
    data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS event_job ON event (job, id);
CREATE TABLE IF NOT EXISTS picture (
    job INTEGER NOT NULL, page INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (job, page));
CREATE TABLE IF NOT EXISTS picture_after (
    job INTEGER NOT NULL, page INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (job, page));
CREATE TABLE IF NOT EXISTS reading (job INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS undo (id INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL);
-- What is kept of mails about jobs, each mail once by Mail's id of it.
CREATE TABLE IF NOT EXISTS mail (
    id INTEGER PRIMARY KEY AUTOINCREMENT, mail TEXT NOT NULL UNIQUE, data TEXT NOT NULL);
-- The jobs whose summary is to be worked out again before the transaction ends.
CREATE TEMP TABLE IF NOT EXISTS touched (job INTEGER PRIMARY KEY);
";

/// Why `apply.db` cannot be used.
#[derive(Debug)]
pub(crate) enum Closed {
    /// A newer Talaria wrote it. It is left alone.
    Newer,
    /// The file may be fine and only out of reach for now. It is left alone.
    Passing(rusqlite::Error),
}

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Newer => write!(
                f,
                "A newer Talaria wrote what Auto Apply holds. Update Talaria to use it."
            ),
            Self::Passing(e) => write!(
                f,
                "Auto Apply could not open what it holds ({e}). Turn it on again later."
            ),
        }
    }
}

/// Whether the file may be fine and only out of reach for now.
fn passing(error: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode as Sqlite;
    matches!(
        error.sqlite_error_code(),
        Some(
            Sqlite::DatabaseBusy
                | Sqlite::DatabaseLocked
                | Sqlite::DiskFull
                | Sqlite::CannotOpen
                | Sqlite::PermissionDenied
                | Sqlite::SystemIoFailure
        )
    )
}

/// Moves a damaged database out of the way, under a name of its own.
fn set_aside(dir: &Path) -> std::io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = format!("apply.damaged-{stamp}.db");
    let mut n = 1;
    while dir.join(&name).exists() {
        n += 1;
        name = format!("apply.damaged-{stamp}-{n}.db");
    }
    fs::rename(dir.join("apply.db"), dir.join(&name))?;
    for suffix in ["-wal", "-shm"] {
        let beside = dir.join(format!("apply.db{suffix}"));
        if beside.exists() {
            fs::rename(beside, dir.join(format!("{name}{suffix}")))?;
        }
    }
    Ok(())
}

/// Opens `apply.db`. A damaged one is moved aside, and `true` says so.
pub(crate) fn open(dir: &Path) -> Result<(Connection, bool), Closed> {
    let path = dir.join("apply.db");
    match connect(&path) {
        Ok(db) => Ok((db, false)),
        Err(Some(e)) if passing(&e) => Err(Closed::Passing(e)),
        Err(None) => Err(Closed::Newer),
        Err(Some(e)) => {
            if !path.exists() || set_aside(dir).is_err() {
                return Err(Closed::Passing(e));
            }
            connect(&path)
                .map(|db| (db, true))
                .map_err(|again| again.map_or(Closed::Newer, Closed::Passing))
        }
    }
}

/// `Err(None)` for a database of a newer version.
fn connect(path: &Path) -> Result<Connection, Option<rusqlite::Error>> {
    let db = Connection::open(path)?;
    private(path);
    db.busy_timeout(Duration::from_secs(1))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > VERSION {
        return Err(None);
    }
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    // A last click is on disk before it is made, and what is deleted is gone.
    db.execute_batch(
        "PRAGMA synchronous = FULL; PRAGMA secure_delete = ON; PRAGMA cache_size = -512",
    )?;
    let sound: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if sound != "ok" {
        return Err(Some(rusqlite::Error::InvalidQuery));
    }
    db.execute_batch(SCHEMA)?;
    let all = db.unchecked_transaction()?;
    if version == 1 {
        upgrade(&all)?;
    }
    if version == 1 || version == 2 {
        no_way_after_all(&all)?;
        // Each job's summary now says when it was sent.
        all.execute("INSERT OR IGNORE INTO touched SELECT id FROM job", [])?;
        summarise(&all)?;
    }
    all.pragma_update(None, "user_version", VERSION)?;
    all.commit()?;
    Ok(db)
}

/// Gives what version 1 kept the shape of version 2: each job its summary, from its events, and
/// what the user told it as messages. A row that cannot be read is left as it is.
fn upgrade(db: &Connection) -> rusqlite::Result<()> {
    let ids: Vec<i64> = db
        .prepare("SELECT id FROM job ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let Ok(Some(mut job)) = job(db, id) else {
            continue;
        };
        // Version 1 kept no more than the words of its own sentence about a place.
        if job
            .rule
            .as_deref()
            .is_some_and(|r| r.starts_with("The job is in "))
        {
            job.rule_ours = true;
            save(db, &job)?;
        }
        for text in &job.told {
            let message = Event::Message {
                you: true,
                text: text.clone(),
                asks: None,
                acts: 0,
            };
            add(db, id, job.at, &message)?;
        }
        touch(db, id)?;
    }
    // Its pictures were taken at clicks, once a page was filled.
    db.execute_batch(
        "INSERT OR IGNORE INTO picture_after SELECT job, page, data FROM picture;
         DELETE FROM picture;",
    )?;
    summarise(db)
}

/// Whether a job's line is a sentence of the posting's and nothing else: how the reading of one
/// kept why it was closed. What a session said is its own words, whatever they quote.
fn one_quotation(line: &str) -> bool {
    line.strip_prefix('“')
        .and_then(|rest| rest.strip_suffix('”'))
        .is_some_and(|said| !said.contains(['“', '”']))
}

/// Version 3 knows that a posting may give no way to apply, which version 2 called closed. A job
/// stopped so after a session was at its pages, where no page, not the posting and not its line
/// say it is closed, is one of those. A row that cannot be read is left as it is.
fn no_way_after_all(db: &Connection) -> rusqlite::Result<()> {
    let ids: Vec<i64> = db
        .prepare("SELECT id FROM job ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let Ok(Some(mut job)) = job(db, id) else {
            continue;
        };
        if job.stop != Some(ApplyStop::Closed) {
            continue;
        }
        let Ok(record) = record(db, id, &job.company) else {
            continue;
        };
        let Ok(posting) = description(db, id) else {
            continue;
        };
        let said = one_quotation(&job.why)
            || guard::says_closed(&posting)
            || record
                .pages
                .iter()
                .any(|(_, p)| guard::says_closed(&p.text));
        // With no page of a session's, it was the reading of the posting that found it closed.
        if !said && !record.pages.is_empty() {
            job.stop = Some(ApplyStop::NoWay);
            save(db, &job)?;
        }
    }
    summarise(db)
}

#[cfg(unix)]
fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn private(_path: &Path) {}

fn to_json<T: Serialize>(value: &T) -> rusqlite::Result<String> {
    serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

fn from_json<T: DeserializeOwned>(text: &str) -> rusqlite::Result<T> {
    serde_json::from_str(text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

pub(crate) fn meta(db: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()
}

pub(crate) fn set_meta(db: &Connection, key: &str, value: Option<&str>) -> rusqlite::Result<()> {
    match value {
        Some(value) => db.execute(
            "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
            [key, value],
        ),
        None => db.execute("DELETE FROM meta WHERE key = ?1", [key]),
    }?;
    Ok(())
}

pub(crate) fn number(db: &Connection, key: &str) -> rusqlite::Result<i64> {
    Ok(meta(db, key)?.and_then(|v| v.parse().ok()).unwrap_or(0))
}

pub(crate) fn profile(db: &Connection) -> rusqlite::Result<Profile> {
    meta(db, "profile")?.map_or_else(|| Ok(Profile::default()), |text| from_json(&text))
}

pub(crate) fn save_profile(db: &Connection, profile: &Profile) -> rusqlite::Result<()> {
    set_meta(db, "profile", Some(&to_json(profile)?))
}

/// One application. Moments are seconds since 1970.
#[derive(Debug, Clone, Serialize, Deserialize)]
// Separate things that are each so or not; the states are in `state` and `stop`.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Job {
    /// Also its place in the queue: the older goes first.
    #[serde(skip)]
    pub id: i64,
    /// Tells its place in the browser from that of any other Talaria's or earlier job.
    #[serde(default)]
    pub mark: String,
    pub link: String,
    /// The posting's own address.
    pub address: String,
    #[serde(default)]
    pub number: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub place: String,
    pub state: ApplyState,
    #[serde(default)]
    pub stop: Option<ApplyStop>,
    pub added: i64,
    pub at: i64,
    #[serde(default)]
    pub applied: Option<i64>,
    #[serde(default)]
    pub review: bool,
    /// The user has seen it filled and wants it sent.
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub anyway: bool,
    /// The user picked it among a company's jobs.
    #[serde(default)]
    pub picked: bool,
    #[serde(default)]
    pub removed: bool,
    #[serde(default)]
    pub resume: Option<String>,
    /// The name of the resume the latest attempt was given.
    #[serde(default)]
    pub sent_with: Option<String>,
    /// And its id, while it is kept.
    #[serde(default)]
    pub sent_resume: Option<String>,
    /// Tailor the resume to the posting, when Resume gives one.
    #[serde(default)]
    pub tailor: bool,
    /// The resume Resume made for it.
    #[serde(default)]
    pub made: Option<Made>,
    /// Why Resume could not give one, so an uploaded one went.
    #[serde(default)]
    pub unmade: Option<String>,
    /// No page read so far says what the job does or requires, so there is nothing to tailor
    /// to. Jobs of earlier versions count as described.
    #[serde(default)]
    pub undescribed: bool,
    #[serde(default)]
    pub rule: Option<String>,
    /// The rule is in our own words, so it is not quoted.
    #[serde(default)]
    pub rule_ours: bool,
    /// The user's limit the rule goes past, such as "your limit is 3".
    #[serde(default)]
    pub limit: Option<String>,
    #[serde(default)]
    pub confirmation: Option<String>,
    /// Whether the posting was read.
    #[serde(default)]
    pub read: bool,
    /// The one fresh attempt was given.
    #[serde(default)]
    pub fresh: bool,
    #[serde(default)]
    pub attempt: u32,
    /// How often the browser or AI failed on its turn.
    #[serde(default)]
    pub faults: u32,
    #[serde(default)]
    pub page_open: bool,
    /// The user's own Stop left it waiting: nothing to tell them of.
    #[serde(default)]
    pub by_user: bool,
    /// The order in which jobs stopped.
    #[serde(default)]
    pub stopped: i64,
    /// What the line under a stopped job says, when its kind of stop is not enough.
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub told: Vec<String>,
    #[serde(default)]
    pub before: Vec<String>,
    /// Its place among the ready and the queued; 0 for a job of version 1, which goes by its age.
    #[serde(default)]
    pub order: i64,
    /// Ready because the user stopped it: never started with the rest.
    #[serde(default)]
    pub again: bool,
    /// Every address an attempt got to that can say which posting this is: what another job is
    /// compared with.
    #[serde(default)]
    pub reached: Vec<String>,
    /// The other job this one stopped as being.
    #[serde(default)]
    pub same_as: Option<String>,
    /// The user said to apply although it may be the second application.
    #[serde(default)]
    pub twice: bool,
    /// The user said which company it is, and no reading changes that.
    #[serde(default)]
    pub company_set: bool,
    /// What the posting says of pay and experience, and how much of what it needs is met.
    #[serde(default)]
    pub pay: Option<String>,
    #[serde(default)]
    pub experience: Option<String>,
    #[serde(default)]
    pub fit: Option<ApplyFit>,
    /// What its events come to, as far as a list needs it. Only [`summarise`] writes it.
    #[serde(default)]
    pub sum: Sum,
    /// What its mails come to, worked out as it is read.
    #[serde(skip)]
    pub replies: Standing,
    /// The mail that settled it was sent, by its id here, and when that made it applied.
    #[serde(default)]
    pub settled_by: Option<(i64, Option<i64>)>,
}

/// What the list says of a job, kept on it so that listing reads no events.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Sum {
    /// The questions that wait for an answer, first asked first.
    #[serde(default)]
    pub open: Vec<String>,
    #[serde(default)]
    pub answered: u32,
    #[serde(default)]
    pub attempts: u32,
    /// When the latest attempt began.
    #[serde(default)]
    pub attempt_at: Option<i64>,
    /// Of the attempts that ended.
    #[serde(default)]
    pub seconds: u32,
    #[serde(default)]
    pub usd: Option<f64>,
    /// The page the latest attempt was last on.
    #[serde(default)]
    pub page: Option<String>,
    /// The last thing the latest attempt was doing, and the last that went wrong in it.
    #[serde(default)]
    pub step: Option<String>,
    #[serde(default)]
    pub trouble: Option<String>,
    /// The button of a last click that may have gone through.
    #[serde(default)]
    pub click: Option<String>,
    /// When the application was last sent, as far as a click says.
    #[serde(default)]
    pub clicked_at: Option<i64>,
    /// A second application was made.
    #[serde(default)]
    pub applied_again: bool,
}

impl Job {
    /// Stopped, and waiting for the user.
    pub fn waits(&self) -> bool {
        self.state == ApplyState::Stopped && self.stop.is_some_and(waits)
    }

    /// Where it goes among the ready and the queued.
    pub fn rank(&self) -> i64 {
        if self.order == 0 { self.id } else { self.order }
    }

    pub fn stage(&self) -> ApplyStage {
        match self.state {
            ApplyState::Ready => ApplyStage::Ready,
            ApplyState::Queued | ApplyState::Running => ApplyStage::Queued,
            ApplyState::Applied if self.replies.asking.is_some() => ApplyStage::NeedsYou,
            ApplyState::Applied if self.replies.heard == Some(ApplyHeard::Rejected) => {
                ApplyStage::Over
            }
            ApplyState::Applied if self.replies.probable_asks => ApplyStage::NeedsYou,
            ApplyState::Applied => ApplyStage::Applied,
            ApplyState::Stopped if self.waits() => ApplyStage::NeedsYou,
            ApplyState::Stopped => ApplyStage::Over,
        }
    }

    pub fn key(&self) -> String {
        format!("j{}", self.id)
    }

    /// What it is to Resume: the same for as long as the job is, and no other job's ever.
    pub fn ask_key(&self) -> String {
        format!("{}{}", self.key(), self.mark)
    }

    /// The name of its place in the browser.
    pub fn space(&self) -> String {
        format!("apply-j{}{}", self.id, self.mark)
    }

    /// The company as it is compared: what the posting said, or else what the link says.
    /// The user starts it anew: a general resume that only went because tailoring failed is let go,
    /// so that tailoring is tried again. Not one that was approved, or that a company has.
    pub fn tailor_anew(&mut self) {
        let failed = self.made.as_ref().is_some_and(|m| m.general);
        if self.tailor && failed && !self.approved && self.applied.is_none() {
            self.made = None;
        }
    }

    pub fn company_key(&self) -> String {
        let said = crate::posting::company_key(&self.company);
        if said.is_empty() {
            crate::posting::company_of(&self.link).unwrap_or_default()
        } else {
            said
        }
    }

    /// "Title at Company", or the site while the posting is unread.
    pub fn about(&self) -> String {
        match (self.title.is_empty(), self.company.is_empty()) {
            (false, false) => format!("{} at {}", self.title, self.company),
            (false, true) => self.title.clone(),
            _ => format!("A job on {}", crate::posting::site(&self.link)),
        }
    }
}

/// A few random letters, such as `-3fa9c1`. Without chance to be had, none.
pub(crate) fn mark() -> String {
    let mut bytes = [0_u8; 3];
    match ring::rand::SystemRandom::new().fill(&mut bytes) {
        Ok(()) => format!("-{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2]),
        Err(_) => String::new(),
    }
}

pub(crate) fn waits(stop: ApplyStop) -> bool {
    use ApplyStop as S;
    matches!(
        stop,
        S::Questions
            | S::Review
            | S::Captcha
            | S::Code
            | S::Unclear
            | S::Stuck
            | S::Pick
            | S::Trouble
    )
}

fn row(id: i64, data: &str) -> rusqlite::Result<Job> {
    let mut job: Job = from_json(data)?;
    job.id = id;
    Ok(job)
}

/// Every job, the removed ones too, oldest first. Without descriptions.
pub(crate) fn all_jobs(db: &Connection) -> rusqlite::Result<Vec<Job>> {
    let mut statement = db.prepare("SELECT id, data FROM job ORDER BY id")?;
    let found = statement.query_map([], |r| row(r.get(0)?, &r.get::<_, String>(1)?))?;
    let mut jobs = found.collect::<rusqlite::Result<Vec<Job>>>()?;
    heard::stamp(db, &mut jobs)?;
    Ok(jobs)
}

/// The jobs the user sees.
pub(crate) fn jobs(db: &Connection) -> rusqlite::Result<Vec<Job>> {
    let mut jobs = all_jobs(db)?;
    jobs.retain(|j| !j.removed);
    Ok(jobs)
}

/// A job's row as it is, without what its mails come to: reading that reads every kept mail.
fn kept_row(db: &Connection, id: i64) -> rusqlite::Result<Option<Job>> {
    db.query_row("SELECT data FROM job WHERE id = ?1", [id], |r| {
        row(id, &r.get::<_, String>(0)?)
    })
    .optional()
}

pub(crate) fn job(db: &Connection, id: i64) -> rusqlite::Result<Option<Job>> {
    let mut job = kept_row(db, id)?;
    if let Some(job) = &mut job {
        heard::stamp(db, std::slice::from_mut(job))?;
    }
    Ok(job)
}

pub(crate) fn insert(db: &Connection, job: &mut Job) -> rusqlite::Result<()> {
    db.execute("INSERT INTO job (data) VALUES (?1)", [to_json(job)?])?;
    job.id = db.last_insert_rowid();
    touch(db, job.id)
}

fn write(db: &Connection, job: &Job) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE job SET data = ?2 WHERE id = ?1",
        params![job.id, to_json(job)?],
    )?;
    Ok(())
}

/// Keeps a job. One that ends up elsewhere than it was counts as [`acted`] on, whoever saved it
/// and why: stopped, applied, removed, or put back to wait by the user. Waiting for its turn and
/// taking it are the queue's, and do not count.
pub(crate) fn save(db: &Connection, job: &Job) -> rusqlite::Result<()> {
    let old = kept_row(db, job.id)?;
    write(db, job)?;
    if old.is_some_and(|old| turned(&old, job)) {
        acted(db, job.id)?;
    }
    touch(db, job.id)
}

fn turned(old: &Job, new: &Job) -> bool {
    let in_line = |s| matches!(s, ApplyState::Queued | ApplyState::Running);
    old.removed != new.removed
        || old.applied != new.applied
        || old.stop != new.stop
        || old.state != new.state && !(in_line(old.state) && in_line(new.state))
}

fn acts_of(job: i64) -> String {
    format!("acts-{job}")
}

/// How often the job was acted on by the user or settled. A question the agent asked, and a
/// message the user wrote, hold only while this stands as it did.
pub(crate) fn acts(db: &Connection, job: i64) -> rusqlite::Result<u32> {
    Ok(u32::try_from(number(db, &acts_of(job))?).unwrap_or(u32::MAX))
}

/// For an act on a job that leaves it where it was.
pub(crate) fn acted(db: &Connection, job: i64) -> rusqlite::Result<()> {
    let next = number(db, &acts_of(job))? + 1;
    set_meta(db, &acts_of(job), Some(&next.to_string()))
}

fn touch(db: &Connection, job: i64) -> rusqlite::Result<()> {
    db.execute("INSERT OR IGNORE INTO touched VALUES (?1)", [job])?;
    Ok(())
}

/// Works out again the summary of every job saved or written about since the last time. Called
/// before a transaction ends, so that a summary never lags behind the events, whoever saved a
/// copy of the job that was read earlier.
pub(crate) fn summarise(db: &Connection) -> rusqlite::Result<()> {
    let ids: Vec<i64> = db
        .prepare_cached("SELECT job FROM touched")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        // A row that cannot be read keeps the summary it had: one is no reason to lose the rest.
        let Ok(Some(mut job)) = job(db, id) else {
            continue;
        };
        let Ok(record) = record(db, id, &job.company) else {
            continue;
        };
        job.sum = record.sum();
        write(db, &job)?;
    }
    db.execute("DELETE FROM touched", [])?;
    Ok(())
}

/// The next place at the end of the ready and the queued, behind every job there is.
pub(crate) fn next_order(db: &Connection) -> rusqlite::Result<i64> {
    let newest: i64 = db.query_row("SELECT COALESCE(MAX(id), 0) FROM job", [], |r| r.get(0))?;
    let next = number(db, "order")?.max(newest) + 1;
    set_meta(db, "order", Some(&next.to_string()))?;
    Ok(next)
}

pub(crate) fn description(db: &Connection, id: i64) -> rusqlite::Result<String> {
    let found = db
        .query_row("SELECT description FROM job WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(found.unwrap_or_default())
}

pub(crate) fn set_description(db: &Connection, id: i64, text: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE job SET description = ?2 WHERE id = ?1",
        params![id, text],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Page {
    pub number: u32,
    pub title: String,
    pub address: String,
    pub text: String,
    pub picture: bool,
    #[serde(default)]
    pub fields: usize,
    #[serde(default)]
    pub buttons: Vec<String>,
    /// What is answered on it only signs in. Pages of earlier versions say nothing of it.
    #[serde(default)]
    pub sign_in: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Answer {
    pub page: u32,
    pub question: String,
    pub value: String,
    pub basis: ApplyBasis,
    pub reason: Option<String>,
    pub consent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Asked {
    pub page: u32,
    pub question: String,
    pub options: Vec<String>,
    pub many: bool,
    pub suggested: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum Event {
    /// A new session begins.
    Attempt,
    Page(Page),
    /// A page as the session got to it. The [`Page`] written down on it takes its number.
    Arrived {
        number: u32,
        title: String,
        address: String,
    },
    Answer(Answer),
    /// A required question that has no answer yet.
    Asked(Asked),
    /// The profile answers it now.
    Settled(String),
    /// The user starts it over: nothing is open and no earlier click counts.
    Cleared,
    /// A last click, written down before it is made.
    Click(String),
    /// The page itself showed that the last click sent nothing, in these words.
    NotSent(String),
    Step {
        text: String,
        trouble: bool,
    },
    /// An action of the session, or the agent's own words, already scrubbed.
    Doing {
        kind: ApplyDoingKind,
        text: String,
        given: Vec<ApplyGave>,
    },
    /// How the latest attempt ended.
    Ended(Ended),
    /// What AI cost for the latest attempt, in dollars, as written before it said what on.
    Spent(f64),
    /// What AI cost for the latest attempt, in dollars, and what on.
    Cost {
        on: ApplyCostOn,
        usd: f64,
    },
    /// What the user told the job, or was told by it.
    Message {
        you: bool,
        text: String,
        /// What the agent's question asks leave for.
        #[serde(default)]
        asks: Option<ApplyAsks>,
        /// The job's [`acts`] as the question was asked.
        #[serde(default)]
        acts: u32,
    },
    /// The user asked for a second application of a job that stood like this.
    Again {
        stop: Option<ApplyStop>,
        why: String,
        same_as: Option<String>,
    },
    /// It was taken back before its last click: the job stands as it did.
    TakenBack,
}

/// How a job stood when a second application was asked for.
#[derive(Debug, Clone)]
pub(crate) struct Stood {
    pub stop: Option<ApplyStop>,
    pub why: String,
    pub same_as: Option<String>,
    click: Option<Clicked>,
}

impl Stood {
    /// Whether a last click counted then.
    pub fn clicked(&self) -> bool {
        self.click.is_some()
    }
}

/// What starting over forgets of a last click.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_field_names)] // `clicked` is named as the record's own is.
struct Clicked {
    clicked: bool,
    before: usize,
    attempt: u32,
    answered_page: Option<u32>,
    before_again: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Ended {
    pub state: ApplyState,
    pub stop: Option<ApplyStop>,
    pub line: String,
    /// The user stopped it.
    pub by_user: bool,
    pub seconds: u32,
}

pub(crate) fn add(db: &Connection, job: i64, at: i64, event: &Event) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO event (job, at, data) VALUES (?1, ?2, ?3)",
        params![job, at, to_json(event)?],
    )?;
    let id = db.last_insert_rowid();
    touch(db, job)?;
    Ok(id)
}

/// What earlier versions wrote for every button but the last: it says nothing.
pub(crate) const MOVED: &str = "Moved on.";

/// Pages as written down, each with when.
type Pages<'a> = &'a [(i64, Page)];

/// What a job's events come to.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // Facts of one job, each its own.
pub(crate) struct Record {
    /// The questions, by meaning, answered on a page of an application.
    applying: HashSet<String>,
    /// The latest answer to each question, in the order first given. Consents too.
    pub answers: Vec<(i64, String, Answer)>,
    /// What waits for an answer, with the number of the event that first asked.
    pub open: Vec<(i64, String, Asked)>,
    pub pages: Vec<(i64, Page)>,
    /// Every address a page was at, got to or written down, in order.
    pub visited: Vec<String>,
    /// The highest number a page of the job has.
    pub newest: u32,
    /// The page got to and not yet written down: its number and address.
    pub arrived: Option<(u32, String)>,
    /// The numbers of the pages that were got to.
    pub arrivals: HashSet<u32>,
    /// `(when, what, whether it was trouble)`.
    pub steps: Vec<(i64, String, bool)>,
    /// A last click may have gone through.
    pub clicked: bool,
    /// The attempt that made it, counted as `attempts`.
    pub click_attempt: u32,
    /// How many pages were written down before that click.
    before_click: usize,
    /// How many there were when the user asked for a second application.
    before_again: usize,
    /// The last page that got an answer.
    answered_page: Option<u32>,
    /// This attempt has given an answer.
    pub attempt_answered: bool,
    pub attempts: u32,
    /// When the latest attempt began, and when the latest event was.
    pub attempt_at: Option<i64>,
    pub last_at: i64,
    /// The latest attempt has no end written down yet.
    pub unended: bool,
    /// How many pages there were before the latest attempt.
    pub attempt_pages: usize,
    seconds: u32,
    usd: Option<f64>,
    click: Option<String>,
    step: Option<String>,
    trouble: Option<String>,
    /// When the latest click was made that was not shown to have sent nothing, and the one
    /// before it. Starting over does not forget that it was made.
    clicked_at: Option<i64>,
    clicked_before: Option<i64>,
    /// The user asked for a second application.
    applied_again: bool,
    /// `applied_again` as it was before the latest one asked for, while that one has made no
    /// click.
    again_before: Option<bool>,
    /// The latest attempt was taken back before its click, and how many times one was.
    pub taken_back: bool,
    pub takes: u32,
    /// The click the latest starting over forgot.
    cleared: Option<Clicked>,
    /// How the job stood before the second application that has made no click.
    pub stood: Option<Stood>,
    /// `stood` and `again_before` as the latest click found them: a click shown to have sent
    /// nothing gives them back.
    behind: Option<(Option<Stood>, Option<bool>)>,
}

impl Record {
    /// The pages before the last click and those since.
    pub fn at_the_click(&self) -> (Pages<'_>, Pages<'_>) {
        let (earlier, since) = self.pages.split_at(self.before_click.min(self.pages.len()));
        (&earlier[self.compared_from().min(earlier.len())..], since)
    }

    /// The first page a sentence after the last click is compared with. A second application's
    /// confirmation may be word for word the first one's, so once it is clicked what was seen
    /// before the user asked for it does not count. Without a click everything does.
    fn compared_from(&self) -> usize {
        if self.clicked { self.before_again } else { 0 }
    }

    /// The sentences that say the application went through and were not there before, as
    /// written: on any page since the last click, or, with none, on the last page after the
    /// last that got answers.
    pub fn new_confirmations_written(&self) -> Vec<&str> {
        let before = if self.clicked {
            self.before_click
        } else if let Some(answered) = self.answered_page {
            self.pages
                .iter()
                .filter(|(_, p)| p.number <= answered)
                .count()
        } else {
            return Vec::new();
        };
        let after = self.pages.get(before..).unwrap_or_default();
        let after = if self.clicked {
            after
        } else {
            &after[after.len().saturating_sub(1)..]
        };
        let earlier: Vec<String> = self.pages[self.compared_from().min(before)..before]
            .iter()
            .map(|(_, p)| squash(&p.text))
            .collect();
        after
            .iter()
            .flat_map(|(_, p)| guard::confirmations(&p.text))
            .filter(|s| {
                let said = squash(s);
                !earlier.iter().any(|page| page.contains(&said))
            })
            .collect()
    }

    /// As [`Self::new_confirmations_written`], as they are compared.
    pub fn new_confirmations(&self) -> Vec<String> {
        let written = self.new_confirmations_written();
        written.into_iter().map(squash).collect()
    }

    /// No page was written down since the last click.
    pub fn unread_since_click(&self) -> bool {
        self.pages.len() == self.before_click
    }

    /// What a list needs of all this.
    pub fn sum(&self) -> Sum {
        let pages = &self.pages[self.attempt_pages..];
        Sum {
            open: self
                .open
                .iter()
                .map(|(_, _, a)| a.question.clone())
                .collect(),
            answered: u32::try_from(self.answered()).unwrap_or(u32::MAX),
            attempts: self.attempts,
            attempt_at: self.attempt_at,
            seconds: self.seconds,
            usd: self.usd,
            page: pages.last().map(|(_, p)| p.title.clone()),
            step: self.step.clone(),
            trouble: self.trouble.clone(),
            click: self.click.clone().filter(|_| self.clicked),
            clicked_at: self.clicked_at,
            applied_again: self.applied_again,
        }
    }

    /// Takes one more event in.
    #[allow(clippy::too_many_lines)] // One event after another.
    pub fn take(&mut self, id: i64, at: i64, event: Event, company: &str) {
        self.last_at = at;
        match event {
            Event::Attempt => {
                self.taken_back = false;
                self.attempt_answered = false;
                self.attempts += 1;
                self.attempt_at = Some(at);
                self.unended = true;
                self.attempt_pages = self.pages.len();
                self.step = None;
                self.trouble = None;
                self.arrived = None;
            }
            Event::Page(page) => {
                self.newest = self.newest.max(page.number);
                self.visited.push(page.address.clone());
                self.arrived = None;
                self.pages.push((at, page));
            }
            Event::Arrived {
                number, address, ..
            } => {
                self.newest = self.newest.max(number);
                self.arrivals.insert(number);
                self.visited.push(address.clone());
                self.arrived = Some((number, address));
            }
            Event::Answer(answer) => {
                let meaning = profile::key(&answer.question, company);
                // An email typed to sign in answers nothing the application asks.
                let sign_in = self
                    .pages
                    .iter()
                    .rev()
                    .find(|(_, p)| p.number == answer.page)
                    .is_some_and(|(_, p)| p.sign_in);
                if !answer.consent && !sign_in {
                    self.attempt_answered = true;
                    self.answered_page = self.answered_page.max(Some(answer.page));
                    self.applying.insert(meaning.clone());
                }
                self.open.retain(|(_, k, _)| *k != meaning);
                match self.answers.iter_mut().find(|(_, k, _)| *k == meaning) {
                    Some(old) => old.2 = answer,
                    None => self.answers.push((id, meaning, answer)),
                }
            }
            Event::Asked(asked) => {
                let meaning = profile::key(&asked.question, company);
                self.answers.retain(|(_, k, _)| *k != meaning);
                match self.open.iter_mut().find(|(_, k, _)| *k == meaning) {
                    Some(old) => old.2 = asked,
                    None => self.open.push((id, meaning, asked)),
                }
            }
            Event::Settled(question) => {
                let meaning = profile::key(&question, company);
                self.open.retain(|(_, k, _)| *k != meaning);
            }
            Event::Cleared => {
                self.open.clear();
                self.cleared = self.clicked.then_some(Clicked {
                    clicked: true,
                    before: self.before_click,
                    attempt: self.click_attempt,
                    answered_page: self.answered_page,
                    before_again: self.before_again,
                });
                self.clicked = false;
            }
            Event::Click(label) => {
                self.arrived = None;
                self.click = Some(label);
                self.clicked = true;
                self.before_click = self.pages.len();
                self.click_attempt = self.attempts;
                self.clicked_before = self.clicked_at.replace(at);
                self.behind = Some((self.stood.take(), self.again_before.take()));
            }
            Event::NotSent(_) => {
                self.clicked = false;
                self.clicked_at = self.clicked_before;
                if let Some((stood, again_before)) = self.behind.take() {
                    self.stood = stood;
                    self.again_before = again_before;
                }
            }
            Event::Step { text, .. } if text == MOVED => {}
            Event::Step { text, trouble } => {
                if trouble {
                    self.trouble = Some(text.clone());
                }
                self.step = Some(text.clone());
                self.steps.push((at, text, trouble));
            }
            // Neither the agent's words nor a message says where a job stands.
            Event::Doing {
                kind: ApplyDoingKind::Words,
                ..
            }
            | Event::Message { .. } => {}
            // Nothing of the first application says anything of this one: no page it was
            // confirmed on, no click and no answer.
            Event::Again { stop, why, same_as } => {
                // Asked for once more before any click: how it stood at first is still what
                // taking it back gives, a click that may have gone through with it.
                let click = self.cleared.take();
                if self.stood.is_none() {
                    self.stood = Some(Stood {
                        stop,
                        why,
                        same_as,
                        click,
                    });
                    self.again_before = Some(self.applied_again);
                }
                self.before_again = self.pages.len();
                self.before_click = self.pages.len();
                self.answered_page = None;
                self.attempt_answered = false;
                self.applied_again = true;
            }
            // Nothing was sent a second time, so no mail is to be doubted for it.
            Event::TakenBack => {
                self.taken_back = true;
                self.takes += 1;
                if let Some(click) = self.stood.take().and_then(|stood| stood.click) {
                    self.clicked = click.clicked;
                    self.before_click = click.before;
                    self.click_attempt = click.attempt;
                    self.answered_page = click.answered_page;
                    self.before_again = click.before_again;
                }
                if let Some(before) = self.again_before.take() {
                    self.applied_again = before;
                }
            }
            Event::Doing { kind, text, .. } => {
                if kind == ApplyDoingKind::Trouble {
                    self.trouble = Some(text.clone());
                }
                self.step = Some(text);
            }
            Event::Ended(ended) => {
                self.unended = false;
                self.seconds = self.seconds.saturating_add(ended.seconds);
            }
            Event::Spent(usd) | Event::Cost { usd, .. } => {
                self.usd = Some(self.usd.unwrap_or(0.0) + usd);
            }
        }
    }

    /// The answers the application was given: without the boxes that were ticked, and without
    /// what only signed in.
    pub fn applying(&self) -> impl Iterator<Item = &Answer> {
        self.answers
            .iter()
            .filter(|(_, meaning, a)| !a.consent && self.applying.contains(meaning))
            .map(|(_, _, a)| a)
    }

    /// The number of questions of the application answered.
    pub fn answered(&self) -> usize {
        self.applying().count()
    }
}

/// The record of a job. `company` is left out of what its questions mean.
pub(crate) fn record(db: &Connection, job: i64, company: &str) -> rusqlite::Result<Record> {
    let mut record = Record::default();
    for (id, at, event) in events(db, job)? {
        record.take(id, at, event, company);
    }
    Ok(record)
}

/// Every event of a job with the moment of each, oldest first.
pub(crate) fn events(db: &Connection, job: i64) -> rusqlite::Result<Vec<(i64, i64, Event)>> {
    let mut statement =
        db.prepare_cached("SELECT id, at, data FROM event WHERE job = ?1 ORDER BY id")?;
    let rows = statement.query_map([job], |r| {
        Ok((r.get(0)?, r.get(1)?, from_json(&r.get::<_, String>(2)?)?))
    })?;
    rows.collect()
}

pub(crate) fn save_picture(
    db: &Connection,
    job: i64,
    page: u32,
    data: &[u8],
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO picture VALUES (?1, ?2, ?3)",
        params![job, page, data],
    )?;
    Ok(())
}

pub(crate) fn picture(db: &Connection, job: i64, page: u32) -> rusqlite::Result<Option<Vec<u8>>> {
    db.query_row(
        "SELECT data FROM picture WHERE job = ?1 AND page = ?2",
        params![job, page],
        |r| r.get(0),
    )
    .optional()
}

/// The picture of a page after the session had acted on it.
/// Keeps a picture from after, unless there is one of the page already: the one of the whole
/// filled form is not given up for what shows of it later.
pub(crate) fn keep_picture_after(
    db: &Connection,
    job: i64,
    page: u32,
    data: &[u8],
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO picture_after VALUES (?1, ?2, ?3)",
        params![job, page, data],
    )?;
    Ok(())
}

pub(crate) fn save_picture_after(
    db: &Connection,
    job: i64,
    page: u32,
    data: &[u8],
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO picture_after VALUES (?1, ?2, ?3)",
        params![job, page, data],
    )?;
    Ok(())
}

pub(crate) fn picture_after(
    db: &Connection,
    job: i64,
    page: u32,
) -> rusqlite::Result<Option<Vec<u8>>> {
    db.query_row(
        "SELECT data FROM picture_after WHERE job = ?1 AND page = ?2",
        params![job, page],
        |r| r.get(0),
    )
    .optional()
}

/// The pages of a job that have a picture from their arrival.
pub(crate) fn pages_before(db: &Connection, job: i64) -> rusqlite::Result<HashSet<u32>> {
    db.prepare("SELECT page FROM picture WHERE job = ?1")?
        .query_map([job], |r| r.get(0))?
        .collect()
}

/// The pages of a job that have a picture from after.
pub(crate) fn pages_after(db: &Connection, job: i64) -> rusqlite::Result<HashSet<u32>> {
    db.prepare("SELECT page FROM picture_after WHERE job = ?1")?
        .query_map([job], |r| r.get(0))?
        .collect()
}

pub(crate) fn keep_undo<T: Serialize>(db: &Connection, undo: &T) -> rusqlite::Result<i64> {
    db.execute("INSERT INTO undo (data) VALUES (?1)", [to_json(undo)?])?;
    Ok(db.last_insert_rowid())
}

pub(crate) fn take_undo<T: DeserializeOwned>(
    db: &Connection,
    id: i64,
) -> rusqlite::Result<Option<T>> {
    let found: Option<String> = db
        .query_row("SELECT data FROM undo WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    found.map(|text| from_json(&text)).transpose()
}

/// Forgets every way back to an earlier profile.
pub(crate) fn drop_profile_undos(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM undo WHERE data LIKE '{\"Profile\"%'", [])?;
    Ok(())
}

pub(crate) fn drop_undo(db: &Connection, id: i64) -> rusqlite::Result<()> {
    db.execute("DELETE FROM undo WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aside(dir: &Path) -> usize {
        fs::read_dir(dir).map_or(0, |d| {
            d.filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().contains(".damaged"))
                .count()
        })
    }

    #[test]
    fn a_job_kept_before_resumes_is_not_tailored() {
        let held = r#"{"link": "https://a.example/1", "address": "a", "state": "queued",
            "added": 1, "at": 1}"#;
        let job: Job = from_json(held).unwrap_or_else(|e| panic!("{e}"));
        assert!(!job.tailor && job.made.is_none() && job.unmade.is_none());
        assert!(!job.undescribed);
    }

    #[test]
    fn what_version_1_kept_opens_with_its_attempts() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let db = Connection::open(dir.path().join("apply.db"))?;
        db.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE job (id INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL,
                 description TEXT NOT NULL DEFAULT '');
             CREATE TABLE event (id INTEGER PRIMARY KEY AUTOINCREMENT, job INTEGER NOT NULL,
                 at INTEGER NOT NULL, data TEXT NOT NULL);
             PRAGMA user_version = 1",
        )?;
        let asked = r#"{"Asked": {"page": 1, "question": "Can you relocate?", "options": [],
            "many": false, "suggested": null}}"#;
        let states = [
            ("queued", None),
            ("running", None),
            ("applied", None),
            ("stopped", Some("questions")),
            ("stopped", Some("closed")),
        ];
        for (n, (state, stop)) in (1..).zip(states) {
            let data = serde_json::json!({"link": format!("https://a.example/{n}"),
                "address": "a", "state": state, "stop": stop, "added": 1, "at": 9,
                "told": ["Use the other resume"]});
            db.execute("INSERT INTO job (data) VALUES (?1)", [data.to_string()])?;
            for data in [r#""Attempt""#, r#""Attempt""#, asked] {
                db.execute(
                    "INSERT INTO event (job, at, data) VALUES (?1, 5, ?2)",
                    params![n, data],
                )?;
            }
        }
        drop(db);

        let (db, damaged) = open(dir.path()).map_err(|e| e.to_string())?;
        assert!(!damaged);
        let jobs = all_jobs(&db)?;
        assert_eq!(jobs.len(), 5);
        for job in &jobs {
            assert_eq!((job.sum.attempts, job.sum.open.len()), (2, 1));
            assert_eq!(job.rank(), job.id);
            assert!(!job.again && !job.company_set);
            let said = events(&db, job.id)?.into_iter().any(|(_, _, e)| {
                matches!(e, Event::Message { you: true, text, .. } if text == "Use the other resume")
            });
            assert!(said);
        }
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        assert_eq!(version, 3);
        Ok(())
    }

    /// A job stopped as closed in version 2: why it says so, the pages a session wrote down, and
    /// the posting as it was read.
    fn closed_in_version_2(
        db: &Connection,
        why: &str,
        pages: &[&str],
        posting: &str,
    ) -> rusqlite::Result<i64> {
        let data = serde_json::json!({"link": "https://a.example/1", "address": "a",
            "state": "stopped", "stop": "closed", "added": 1, "at": 9, "why": why});
        db.execute(
            "INSERT INTO job (data, description) VALUES (?1, ?2)",
            params![data.to_string(), posting],
        )?;
        let id = db.last_insert_rowid();
        add(db, id, 5, &Event::Attempt)?;
        for (number, text) in (1..).zip(pages) {
            let page = serde_json::json!({"Page": {"number": number, "title": "Form",
                "address": "https://a.example/1", "text": text, "picture": false}});
            db.execute(
                "INSERT INTO event (job, at, data) VALUES (?1, 5, ?2)",
                params![id, page.to_string()],
            )?;
        }
        Ok(id)
    }

    #[test]
    fn a_job_closed_that_nothing_says_is_closed_had_no_way_to_apply()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let (db, _) = open(dir.path()).map_err(|e| e.to_string())?;
        let hiring = "Actively hiring. Apply on our other site";
        let claimed = "Apply leads to a site without this job";
        let no_way = [
            closed_in_version_2(&db, claimed, &[hiring], "We are hiring")?,
            closed_in_version_2(&db, "", &[hiring, "Another site"], "")?,
            // The agent's own words, also when they sound like a page's or quote a button.
            closed_in_version_2(&db, "The job is no longer available", &[hiring], "")?,
            closed_in_version_2(&db, "“Apply” leads to another site", &[hiring], "")?,
            closed_in_version_2(&db, "“Apply” leads to “Jobs”", &[hiring], "")?,
        ];
        let left = [
            closed_in_version_2(&db, claimed, &["This position is closed", hiring], "")?,
            closed_in_version_2(&db, claimed, &[hiring], "Applications are closed.")?,
            // Quoted by the reading of the posting.
            closed_in_version_2(&db, "“We stopped hiring”", &[hiring], "")?,
            // No session was at it: the reading said it.
            closed_in_version_2(&db, "", &[], "")?,
        ];
        db.pragma_update(None, "user_version", 2)?;
        drop(db);

        let (db, damaged) = open(dir.path()).map_err(|e| e.to_string())?;
        assert!(!damaged);
        let stop = |id| job(&db, id).map(|j| j.and_then(|j| j.stop));
        for id in no_way {
            assert_eq!(stop(id)?, Some(ApplyStop::NoWay), "{id}");
        }
        for id in left {
            assert_eq!(stop(id)?, Some(ApplyStop::Closed), "{id}");
        }
        assert_eq!(job(&db, no_way[0])?.map(|j| j.why), Some(claimed.into()));
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        assert_eq!(version, 3);
        Ok(())
    }

    /// One row that cannot be read must not have the whole file taken for damaged: what was sent
    /// is in it.
    #[test]
    fn a_row_that_cannot_be_read_does_not_fail_an_upgrade() -> Result<(), Box<dyn std::error::Error>>
    {
        for version in [1, 2] {
            let dir = tempfile::tempdir()?;
            let (db, _) = open(dir.path()).map_err(|e| e.to_string())?;
            let hiring = "Actively hiring";
            let no_posting = closed_in_version_2(&db, "", &[hiring], "")?;
            db.execute(
                "UPDATE job SET description = X'C328' WHERE id = ?1",
                [no_posting],
            )?;
            let no_event = closed_in_version_2(&db, "", &[hiring], "")?;
            db.execute(
                "INSERT INTO event (job, at, data) VALUES (?1, 5, 'not a record')",
                [no_event],
            )?;
            let sound = closed_in_version_2(&db, "", &[hiring], "")?;
            db.pragma_update(None, "user_version", version)?;
            drop(db);

            let (db, damaged) = open(dir.path()).map_err(|e| e.to_string())?;
            assert!(!damaged, "{version}");
            assert_eq!(aside(dir.path()), 0);
            let stops: Vec<_> = all_jobs(&db)?.iter().map(|j| (j.id, j.stop)).collect();
            assert_eq!(
                stops,
                [
                    (no_posting, Some(ApplyStop::Closed)),
                    (no_event, Some(ApplyStop::Closed)),
                    (sound, Some(ApplyStop::NoWay)),
                ],
                "{version}"
            );
        }
        Ok(())
    }

    #[test]
    fn only_a_damaged_database_is_set_aside() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("apply.db");
        let db = Connection::open(&path)?;
        db.pragma_update(None, "user_version", VERSION + 1)?;
        drop(db);
        assert!(matches!(open(dir.path()), Err(Closed::Newer)));
        assert_eq!(aside(dir.path()), 0);

        fs::remove_file(&path)?;
        let (held, _) = open(dir.path()).map_err(|e| e.to_string())?;
        drop(held);
        let locker = Connection::open(&path)?;
        locker
            .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; CREATE TABLE x(y)")?;
        assert!(matches!(open(dir.path()), Err(Closed::Passing(_))));
        assert_eq!(aside(dir.path()), 0);
        drop(locker);

        for round in 1..3 {
            for suffix in ["-wal", "-shm"] {
                let _ = fs::remove_file(dir.path().join(format!("apply.db{suffix}")));
            }
            fs::write(
                &path,
                "not a database at all, but long enough to be read as one",
            )?;
            assert!(matches!(open(dir.path()), Ok((_, true))));
            assert_eq!(aside(dir.path()), round);
        }
        Ok(())
    }
}
