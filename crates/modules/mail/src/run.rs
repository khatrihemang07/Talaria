//! One start of Mail: the open database, what is under way, and the threads that do it.
//!
//! The database and the memory share one lock. Nothing goes over the network and nothing of the
//! engine is called while it is held. Stopping closes the database, so a thread still waiting for
//! an answer can write nothing afterwards.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use talaria_core::{AppError, ItemRef, ModuleContext, Note};

use crate::ai::Asked;
use crate::fetch::Job;
use crate::service::Service;
use crate::setup::Setup;
use crate::{store, sync};

/// How long stopping waits for a thread. One still waiting on the network is left to end alone.
const PATIENCE: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Memory {
    /// Raised to give up signing in.
    pub connecting: Option<Arc<AtomicBool>>,
    /// Why the last check failed.
    pub behind: Option<String>,
    /// How many conversations the first load has so far.
    pub have: u32,
    pub check_now: bool,
    /// A check is reading the mailbox.
    pub checking: bool,
    /// By conversation.
    pub writing: HashMap<String, Asked>,
    pub jobs: VecDeque<Job>,
    /// Waiting or being done.
    pub busy: HashSet<Job>,
}

struct State {
    db: Option<Connection>,
    memory: Memory,
}

pub(crate) struct Run {
    pub setup: Setup,
    pub ctx: ModuleContext,
    pub service: Arc<dyn Service>,
    state: Mutex<State>,
    rung: Mutex<u64>,
    bell: Condvar,
    stopped: AtomicBool,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Milliseconds since 1970 by the Mac's own clock, for waits that outlast a restart.
pub(crate) fn wall() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

/// Deletes held mail, the outbox, files and secrets from the module's folder.
pub(crate) fn erase(dir: &Path) -> Result<(), AppError> {
    let failed = |e| AppError::io("Mail could not delete what it holds.", e);
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(failed)?,
    };
    for entry in entries {
        let entry = entry.map_err(failed)?;
        // The folder AI works in is the engine's.
        if entry.file_type().map_err(failed)?.is_dir() {
            if entry.file_name() == "files" {
                fs::remove_dir_all(entry.path()).map_err(failed)?;
            }
        } else {
            fs::remove_file(entry.path()).map_err(failed)?;
        }
    }
    Ok(())
}

pub(crate) fn unreadable(e: rusqlite::Error) -> AppError {
    AppError::io("Mail could not read or keep what it holds.", e)
}

impl Run {
    pub fn open(setup: Setup, ctx: ModuleContext) -> Result<Arc<Self>, AppError> {
        let (db, damaged) = store::open(ctx.data_dir()).map_err(unreadable)?;
        // What was being sent when Talaria quit is looked for before it is sent again.
        db.execute(
            "UPDATE outbox SET state = 'queued' WHERE state = 'sending'",
            [],
        )
        .map_err(unreadable)?;
        // Waits after failures are over at a new start; the time to take a send back is not.
        db.execute("UPDATE outbox SET due = 0 WHERE tries > 0", [])
            .map_err(unreadable)?;
        let service = setup.service(ctx.data_dir());
        if store::meta(&db, "loaded").map_err(unreadable)?.is_none() {
            service.reset();
        }
        let run = Arc::new(Self {
            setup,
            service,
            ctx,
            state: Mutex::new(State {
                db: Some(db),
                memory: Memory::default(),
            }),
            rung: Mutex::new(0),
            bell: Condvar::new(),
            stopped: AtomicBool::new(false),
            threads: Mutex::default(),
        });
        if damaged {
            run.note(
                "sync",
                "Mail was loaded again",
                "What was held could not be read.",
                None,
                true,
            );
        }
        Ok(run)
    }

    /// Starts the background work.
    pub fn begin(self: &Arc<Self>) -> Result<(), AppError> {
        // The invented mailbox is at hand, so it is there from the first look. This runs while the
        // module's lock is held, which is only right because a local service uses no network: a
        // remote one is never checked here, only by the worker.
        let checked = self.service.local() && self.connected();
        if checked {
            sync::check_now(self);
        }
        let mut threads = lock(&self.threads);
        threads.push(self.spawn("sync", sync::worker(checked))?);
        threads.push(self.spawn("outbox", crate::outbox::step)?);
        threads.push(self.spawn("fetch", crate::fetch::step)?);
        Ok(())
    }

    /// Runs `step` again and again, after the wait it asks for or when something rings.
    fn spawn(
        self: &Arc<Self>,
        name: &str,
        mut step: impl FnMut(&Arc<Run>) -> Duration + Send + 'static,
    ) -> Result<JoinHandle<()>, AppError> {
        let run = self.clone();
        thread::Builder::new()
            .name(format!("talaria-mail-{name}"))
            .spawn(move || {
                while !run.stopped() {
                    let heard = *lock(&run.rung);
                    // A fault must not leave Mail silently dead.
                    let wait = catch_unwind(AssertUnwindSafe(|| step(&run))).unwrap_or_else(|_| {
                        run.broke();
                        run.setup.pace.retry
                    });
                    run.sleep(heard, wait);
                }
            })
            .map_err(|e| AppError::io("Mail could not start.", e))
    }

    fn broke(&self) {
        if self.stopped() {
            return;
        }
        let reason = "Something went wrong inside Mail.";
        let _ = self.memory(|m| m.behind = Some(reason.into()));
        self.note("sync", "Mail could not be checked", reason, None, true);
        self.changed();
    }

    fn sleep(&self, heard: u64, wait: Duration) {
        let end = Instant::now() + wait;
        let mut rung = lock(&self.rung);
        while *rung == heard && !self.stopped() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            rung = self
                .bell
                .wait_timeout(rung, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Wakes the threads: there is something to do.
    pub fn ring(&self) {
        *lock(&self.rung) += 1;
        self.bell.notify_all();
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.ring();
        {
            let mut state = lock(&self.state);
            if let Some(cancel) = state.memory.connecting.take() {
                cancel.store(true, Ordering::SeqCst);
            }
            state.db = None;
            state.memory = Memory::default();
        }
        let threads = std::mem::take(&mut *lock(&self.threads));
        let end = Instant::now() + PATIENCE;
        for handle in threads {
            while !handle.is_finished() && Instant::now() < end {
                thread::sleep(Duration::from_millis(5));
            }
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
    }

    /// Does `work` on the database and the memory, unless Mail has stopped.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&Connection, &mut Memory) -> rusqlite::Result<T>,
    ) -> Result<T, AppError> {
        let mut state = lock(&self.state);
        let State { db, memory } = &mut *state;
        let Some(db) = db else {
            return Err(AppError::validation("Mail is turned off."));
        };
        work(db, memory).map_err(unreadable)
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

    pub fn meta(&self, key: &str) -> Result<Option<String>, AppError> {
        self.db(|db| store::meta(db, key))
    }

    pub fn set_meta(&self, key: &str, value: Option<&str>) -> Result<(), AppError> {
        self.db(|db| store::set_meta(db, key, value))
    }

    /// The conversation an id stands for: a new mail's changes once Gmail has it.
    pub fn resolve(&self, id: &str) -> Result<String, AppError> {
        self.db(|db| store::resolve(db, id))
    }

    /// The account whose mail is held or signed in.
    pub fn known_address(&self) -> Option<String> {
        self.service
            .address()
            .or_else(|| self.meta("address").ok().flatten())
    }

    /// The engine's local date and time at `seconds`.
    pub fn local(&self, seconds: i64) -> String {
        (self.setup.clock.local)(seconds)
    }

    pub fn now(&self) -> i64 {
        (self.setup.clock.now)()
    }

    pub fn changed(&self) {
        if !self.stopped() {
            self.ctx.changed();
        }
    }

    /// Keeps in Activity something Mail did by itself. Never call it holding the lock.
    pub fn note(&self, kind: &str, title: &str, detail: &str, thread: Option<&str>, failed: bool) {
        if self.stopped() {
            return;
        }
        // Without Activity there is nowhere to say so.
        let _ = self.ctx.record(Note {
            kind: kind.into(),
            title: title.into(),
            detail: detail.into(),
            item: thread.map(|id| ItemRef::new("mail", id)),
            failed,
        });
    }

    /// Google no longer accepts the sign-in: nothing is sent until the user connects again.
    pub fn signed_out(&self) {
        let reason = crate::service::Fault::SignedOut.reason();
        if self.meta("signed_out").ok().flatten().is_none() {
            let _ = self.set_meta("signed_out", Some(reason));
            self.note("sync", "Mail could not be checked", reason, None, true);
            self.changed();
        }
    }

    /// Whether there is a mailbox to talk to.
    pub fn connected(&self) -> bool {
        self.service.address().is_some() && matches!(self.meta("signed_out"), Ok(None))
    }
}
