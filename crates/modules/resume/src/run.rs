//! One start of Resume: the open database and the work that goes on beside it.
//!
//! The database has one lock. Nothing slow and nothing of the AI happens while it is held: work
//! runs on a thread of its own, which may wait. Stopping closes the database, so work still under
//! way can write nothing afterwards, exactly as after a crash.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::Value;
use talaria_core::{
    AiAnswer, AiRequest, AiStop, AppError, ErrorCode, ItemRef, ModuleContext, Note, Progress, Tell,
};

use crate::model::{Content, Entry, Kind, Page, Telling};
use crate::setup::Setup;
use crate::store::Db;
use crate::types::{ResumePageState, ResumeTellingState};

/// Said of work that was under way when Talaria quit or Resume was turned off.
pub(crate) const INTERRUPTED: &str = "Talaria closed before this was done. Try again.";

pub(crate) struct Run {
    pub setup: Setup,
    pub ctx: ModuleContext,
    db: Mutex<Option<Db>>,
    /// Rings when a page is done, and when Resume stops.
    bell: Condvar,
    /// The AI requests under way, by the item they are for: a page has two readings at once.
    stops: Mutex<HashMap<String, Vec<(u64, AiStop)>>>,
    asked: AtomicU64,
    /// Of pages being fixed, the page as reviewed and which try it is of.
    reviewed: Mutex<HashMap<String, (u32, Content)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn off() -> AppError {
    AppError::validation("Resume is turned off.")
}

/// The kinds of role there are at first.
const KINDS: [&str; 2] = ["Software Engineer", "AI/ML Engineer"];

/// What was left half done becomes failed, with the words kept. Returns the Activity entries
/// that still say a resume is being made.
fn recover(db: &Db) -> Result<Vec<String>, AppError> {
    let mut left = Vec::new();
    for mut telling in db.all::<Telling>()? {
        if telling.state == ResumeTellingState::Working {
            telling.state = ResumeTellingState::Failed;
            telling.answer = INTERRUPTED.into();
            db.put(&telling)?;
        }
    }
    for mut page in db.all::<Page>()? {
        let mut changed = false;
        if page.state == ResumePageState::Making {
            page.state = if page.content.is_some() {
                ResumePageState::Ready
            } else {
                ResumePageState::Failed
            };
            page.note = INTERRUPTED.into();
            left.extend(page.undo.take());
            changed = true;
        }
        if let Some(change) = page.change.as_mut().filter(|c| c.working) {
            change.working = false;
            change.failed = Some(INTERRUPTED.into());
            changed = true;
        }
        if changed {
            db.put(&page)?;
        }
    }
    Ok(left)
}

impl Run {
    pub fn open(setup: Setup, ctx: ModuleContext) -> Result<Arc<Self>, AppError> {
        let (db, aside) = Db::open(ctx.data_dir())?;
        for token in recover(&db)? {
            // Without Activity there is nothing to reword.
            let _ = ctx.amend(&token, Some("Resume not made"), false);
        }
        if db.meta("begun")?.is_none() {
            for name in KINDS {
                let id = db.new_id('k')?;
                db.put(&Kind {
                    id,
                    name: name.into(),
                    about: String::new(),
                })?;
            }
            db.set_meta("begun", "1")?;
        }
        if aside {
            let _ = ctx.record(Note {
                kind: "resume".into(),
                title: "Resume started afresh".into(),
                detail: "What it held could not be read and was set aside".into(),
                item: None,
                failed: true,
            });
        }
        Ok(Arc::new(Self {
            setup,
            ctx,
            db: Mutex::new(Some(db)),
            bell: Condvar::new(),
            stops: Mutex::default(),
            asked: AtomicU64::new(0),
            reviewed: Mutex::default(),
        }))
    }

    /// Keeps the reviewed page while it is fixed.
    pub fn hold(&self, item: &str, attempt: u32, content: Content) {
        lock(&self.reviewed).insert(item.into(), (attempt, content));
    }

    /// Takes what [`Self::hold`] kept.
    pub fn held(&self, item: &str) -> Option<(u32, Content)> {
        lock(&self.reviewed).remove(item)
    }

    pub fn stop(&self) {
        *lock(&self.db) = None;
        for (_, stop) in lock(&self.stops).values().flatten() {
            stop.stop();
        }
        self.bell.notify_all();
    }

    /// Does `work` with the database. It must not wait for anything.
    pub fn db<T>(&self, work: impl FnOnce(&Db) -> Result<T, AppError>) -> Result<T, AppError> {
        lock(&self.db).as_ref().ok_or_else(off).and_then(work)
    }

    /// Says that something changed, to the interface and to whoever waits for a page.
    pub fn changed(&self) {
        self.bell.notify_all();
        self.ctx.changed();
    }

    /// Waits, for at most `limit`, until `done` has something to say.
    pub fn wait<T>(
        &self,
        limit: Duration,
        mut done: impl FnMut(&Db) -> Result<Option<T>, AppError>,
    ) -> Result<T, AppError> {
        let end = Instant::now() + limit;
        let mut db = lock(&self.db);
        loop {
            if let Some(value) = done(db.as_ref().ok_or_else(off)?)? {
                return Ok(value);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(AppError::new(
                    ErrorCode::Ai,
                    "Making the resume took too long.",
                ));
            }
            db = self
                .bell
                .wait_timeout(db, left.min(Duration::from_millis(200)))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Runs `work` on a thread of its own.
    pub fn spawn(
        self: &Arc<Self>,
        work: impl FnOnce(&Arc<Self>) + Send + 'static,
    ) -> Result<(), AppError> {
        let run = self.clone();
        thread::Builder::new()
            .name("talaria-resume".into())
            // A fault in one piece of work must not take anything else with it.
            .spawn(move || drop(catch_unwind(AssertUnwindSafe(|| work(&run)))))
            .map(drop)
            .map_err(|e| AppError::io("That could not be started.", e))
    }

    /// Asks AI about `item` and waits for the answer, which must be of the shape of `T`. Only from
    /// a thread of [`Self::spawn`] or an offer's work.
    pub fn ask<T: DeserializeOwned>(
        &self,
        item: &str,
        request: AiRequest,
    ) -> Result<(T, Option<i64>), AppError> {
        self.ask_told(item, request, &Tell::default())
    }

    /// [`Self::ask`], and `tell` hears what the answer cost, whether or not it can be read.
    pub fn ask_told<T: DeserializeOwned>(
        &self,
        item: &str,
        mut request: AiRequest,
        tell: &Tell,
    ) -> Result<(T, Option<i64>), AppError> {
        request.item = Some(ItemRef::new("resume", item));
        request.job = Some(item.into());
        let (sent, answered) = mpsc::channel::<Result<AiAnswer, AppError>>();
        let stop = self.ctx.ai().ask(request, move |answer| {
            let _ = sent.send(answer);
        })?;
        let number = self.asked.fetch_add(1, Ordering::Relaxed);
        let under_way = (number, stop);
        lock(&self.stops)
            .entry(item.into())
            .or_default()
            .push(under_way);
        let answer = answered.recv();
        if let Some(stops) = lock(&self.stops).get_mut(item) {
            stops.retain(|s| s.0 != number);
        }
        let answer = answer.map_err(|_| off())??;
        if let Some(usd) = answer.usage.as_ref().and_then(|u| u.usd) {
            tell.say(Progress::Spent(usd));
        }
        let value = answer
            .value
            .or_else(|| serde_json::from_str::<Value>(answer.text.trim()).ok());
        let parsed = value.and_then(|v| serde_json::from_value(v).ok());
        parsed.map(|p| (p, answer.record)).ok_or_else(|| {
            AppError::new(
                ErrorCode::Ai,
                "AI did not answer in the form asked for. Try again.",
            )
        })
    }

    /// Rewords the Activity entry of an action whose outcome is only now known, and offers its
    /// undo or withdraws it. Not to be called with the database held.
    pub fn reword(&self, token: &str, title: &str, undoable: bool) {
        // The action that started the work may not have been stored yet.
        for _ in 0..40 {
            if !matches!(self.ctx.amend(token, Some(title), undoable), Ok(false)) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.changed();
    }

    /// Stops what is being asked for `item`.
    pub fn cancel(&self, item: &str) {
        for (_, stop) in lock(&self.stops).get(item).into_iter().flatten() {
            stop.stop();
        }
    }

    pub fn now(&self) -> i64 {
        (self.setup.clock.now)()
    }

    /// The local time of a moment, `2026-12-26T09:42`.
    pub fn local(&self, at: i64) -> String {
        (self.setup.clock.local)(at)
    }
}

/// The entry's name, for Activity and messages.
pub(crate) fn entry_name(db: &Db, id: &str) -> String {
    db.find::<Entry>(id)
        .ok()
        .flatten()
        .map_or_else(String::new, |e| e.name)
}
