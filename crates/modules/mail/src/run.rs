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
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use talaria_core::{AiStop, AppError, ItemRef, ModuleContext, Note};

use crate::ai::Asked;
use crate::fetch::Job;
use crate::service::{Letter, Service};
use crate::setup::Setup;
use crate::talk::{Asking, Preview};
use crate::{icons, marks, read, record, store, sync};

/// How the fetching of headers for mail held without a bulk mark stands.
#[derive(Default, Clone)]
pub(crate) struct Headers {
    pub total: u32,
    pub left: u32,
    /// When Gmail last answered, or since when the wait is.
    pub heard: Option<i64>,
    /// The last try had no answer.
    pub unanswered: bool,
    /// Mails whose words say nothing of a list: only their headers can.
    pub looked: HashSet<String>,
}

impl Headers {
    /// How long reading waits for Gmail before it goes on without the mark.
    const PATIENCE: i64 = 10 * 60;

    pub fn overdue(&self, now: i64) -> bool {
        self.heard.is_some_and(|at| now - at > Self::PATIENCE)
    }
}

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
    /// Files to fetch or save.
    pub jobs: VecDeque<Job>,
    /// Mails whose images are to be fetched.
    pub pictures: VecDeque<Job>,
    /// Waiting or being done.
    pub busy: HashSet<Job>,
    /// The reading request under way.
    pub reading: Option<AiStop>,
    /// Why the last reading failed; none once one succeeds.
    pub failing: Option<String>,
    pub headers: Headers,
    /// Requests answered, the mails in them and the seconds they took.
    pub pace: (u32, u32, f64),
    /// By conversation.
    pub asking: HashMap<String, Asking>,
    pub preview: Option<Preview>,
    /// When to say that a statement came, in seconds since 1970.
    pub statement_due: Option<i64>,
}

/// The mails held, without their bodies, by conversation and oldest first; none of a
/// conversation that is all in the trash.
pub(crate) type Held = HashMap<String, Vec<Letter>>;

/// How long the heads stay after they were last asked for.
const KEPT: Duration = Duration::from_secs(10);

/// One load of the heads, shared by what one refresh of the interface asks for.
struct Heads {
    /// What had been written when they were read.
    at: u64,
    used: Instant,
    held: Arc<Held>,
}

/// Drops the heads once nothing has asked for them for a while.
fn let_go(heads: &Mutex<Option<Heads>>) {
    loop {
        let left = {
            let mut heads = lock(heads);
            let Some(used) = heads.as_ref().map(|h| h.used) else {
                return;
            };
            let left = KEPT.saturating_sub(used.elapsed());
            if left.is_zero() {
                *heads = None;
                return;
            }
            left
        };
        thread::sleep(left);
    }
}

struct State {
    db: Option<Connection>,
    memory: Memory,
}

/// The longest a worker sleeps with nothing to wait for: a safety net for what rings nothing,
/// such as time passing or AI becoming ready. Shortened with `pace.minute`.
const NAP: Duration = Duration::from_mins(1);
/// How long after a setting was accepted it may still not be stored, and how soon a worker that
/// looked within that time looks again.
const SETTLING: Duration = Duration::from_secs(1);
const SOON: Duration = Duration::from_millis(100);

/// What of the memory is work for a worker.
#[derive(Clone, Copy)]
struct Work {
    jobs: usize,
    pictures: usize,
    check: bool,
    statement: Option<i64>,
}

impl Work {
    fn of(memory: &Memory) -> Self {
        Self {
            jobs: memory.jobs.len(),
            pictures: memory.pictures.len(),
            check: memory.check_now,
            statement: memory.statement_due,
        }
    }

    /// Whether there is work that was not there before.
    fn more_than(self, before: Self) -> bool {
        self.jobs > before.jobs
            || self.pictures > before.pictures
            || self.check && !before.check
            || self.statement.is_some() && self.statement != before.statement
    }
}

pub(crate) struct Run {
    pub setup: Setup,
    pub ctx: ModuleContext,
    pub service: Arc<dyn Service>,
    state: Mutex<State>,
    /// Taken only while `state` is held, or by the thread that drops them.
    heads: Arc<Mutex<Option<Heads>>>,
    /// Until when a setting that was just accepted may not be stored yet.
    settling: Mutex<Option<Instant>>,
    rung: Mutex<u64>,
    bell: Condvar,
    stopped: AtomicBool,
    /// Asks of Transactions' for mails or a file that are at work.
    checks: AtomicUsize,
}

/// One such ask, counted until dropped.
pub(crate) struct Checking(Arc<Run>);

impl Drop for Checking {
    fn drop(&mut self) {
        self.0.checks.fetch_sub(1, Ordering::SeqCst);
    }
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

/// A pause that doubles with each try, up to `most`.
pub(crate) fn backoff(first: Duration, tries: u32, most: Duration) -> Duration {
    first
        .saturating_mul(2_u32.saturating_pow(tries.min(16)))
        .min(most)
}

/// Deletes held mail, the outbox, files and secrets from the module's folder; the records too
/// unless `keep_records`.
pub(crate) fn erase(dir: &Path, keep_records: bool) -> Result<(), AppError> {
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
        } else if !(keep_records
            && entry
                .file_name()
                .to_string_lossy()
                .starts_with(record::FILE))
        {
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
        let records_damaged = record::attach(&db, ctx.data_dir())?;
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
            settling: Mutex::new(None),
            rung: Mutex::new(0),
            heads: Arc::default(),
            bell: Condvar::new(),
            stopped: AtomicBool::new(false),
            checks: AtomicUsize::new(0),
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
        if records_damaged {
            run.note(
                "sync",
                "Mail's records could not be read",
                "They were set aside, and mail is sorted afresh.",
                None,
                true,
            );
        }
        Ok(run)
    }

    /// Starts the background work; `seed` records the invented mail first.
    pub fn begin(self: &Arc<Self>, seed: bool) -> Result<(), AppError> {
        // The invented mailbox is at hand, so it is there from the first look. This runs while the
        // module's lock is held, which is only right because a local service uses no network: a
        // remote one is never checked here, only by the worker.
        let checked = self.service.local() && self.connected();
        if checked {
            sync::check_now(self);
        }
        #[cfg(feature = "invented")]
        if seed {
            // Before any thread reads what is not yet recorded.
            crate::invented::records::place_all(self)?;
        }
        #[cfg(not(feature = "invented"))]
        let _ = seed;
        self.spawn("sync", false, sync::worker(checked))?;
        self.spawn("outbox", false, crate::outbox::step)?;
        self.spawn("images", false, crate::fetch::images_step)?;
        self.spawn("files", false, crate::fetch::files_step)?;
        self.spawn("reading", true, read::worker())?;
        self.spawn("headers", true, sync::headers_worker())?;
        self.spawn("icons", true, icons::worker())
    }

    /// Runs `step` again and again, after the wait it asks for or when something rings. One that
    /// `scans` what is held hears no ring for a moment after it, so that a run of writes, as in
    /// the first load, does not have it scan without a pause.
    fn spawn(
        self: &Arc<Self>,
        name: &str,
        scans: bool,
        mut step: impl FnMut(&Arc<Run>) -> Duration + Send + 'static,
    ) -> Result<(), AppError> {
        let run = self.clone();
        thread::Builder::new()
            .name(format!("talaria-mail-{name}"))
            .spawn(move || {
                while !run.stopped() {
                    let heard = *lock(&run.rung);
                    let began = Instant::now();
                    // A fault must not leave Mail silently dead.
                    let wait = catch_unwind(AssertUnwindSafe(|| step(&run))).unwrap_or_else(|_| {
                        run.broke();
                        // No ring cuts this short: the step may have rung before it failed.
                        run.sleep(None, run.setup.pace.retry);
                        Duration::ZERO
                    });
                    // Counted from when the look began: however long it and the rest after
                    // it take, one that may have read the old setting is followed by another.
                    let wait = if run.unsettled(began) {
                        wait.min(SOON)
                    } else {
                        wait
                    };
                    let rest = if scans && wait >= run.tick() {
                        run.tick()
                    } else {
                        Duration::ZERO
                    };
                    run.sleep(None, rest);
                    run.sleep(Some(heard), wait.saturating_sub(rest));
                }
            })
            .map(drop)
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

    /// Waits, but not past a ring after the one numbered `heard`, when one is given.
    fn sleep(&self, heard: Option<u64>, wait: Duration) {
        let end = Instant::now() + wait;
        let mut rung = lock(&self.rung);
        while heard.is_none_or(|heard| *rung == heard) && !self.stopped() {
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

    /// Whether a look that began then may have been too early for what `look_again` told of.
    fn unsettled(&self, began: Instant) -> bool {
        lock(&self.settling).is_some_and(|until| began < until)
    }

    /// The longest a worker sleeps.
    pub fn nap(&self) -> Duration {
        NAP.min(self.setup.pace.minute)
    }

    /// The shortest pause between two looks of a worker that has nothing to do.
    pub fn tick(&self) -> Duration {
        Duration::from_secs(1).min(self.setup.pace.retry)
    }

    /// The workers look now, and again soon: what they are to see may not be there yet.
    pub fn look_again(&self) {
        *lock(&self.settling) = Some(Instant::now() + SETTLING);
        self.ring();
    }

    /// Wakes the threads: there is something to do.
    fn ring(&self) {
        *lock(&self.rung) += 1;
        self.bell.notify_all();
    }

    pub fn check(self: &Arc<Self>) -> Checking {
        self.checks.fetch_add(1, Ordering::SeqCst);
        Checking(self.clone())
    }

    pub fn checking(&self) -> bool {
        self.checks.load(Ordering::SeqCst) > 0
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Ends the threads without waiting for them: one may be waiting on the network, and the
    /// caller holds the module's lock. With the database closed, under the same lock as every
    /// write, none of them can keep anything afterwards.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        {
            let mut state = lock(&self.state);
            if let Some(cancel) = state.memory.connecting.take() {
                cancel.store(true, Ordering::SeqCst);
            }
            state.db = None;
            *lock(&self.heads) = None;
            let memory = &mut state.memory;
            let asked = memory.asking.values_mut().filter_map(|a| a.stop.take());
            let preview = memory.preview.take().and_then(|p| p.stop);
            for stop in asked.chain(memory.reading.take()).chain(preview) {
                stop.stop();
            }
            state.memory = Memory::default();
        }
        self.ring();
    }

    /// Does `work` on the database and the memory, unless Mail has stopped. The workers are woken
    /// when it wrote something or left them work.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&Connection, &mut Memory) -> rusqlite::Result<T>,
    ) -> Result<T, AppError> {
        let (done, ring) = {
            let mut state = lock(&self.state);
            let State { db, memory } = &mut *state;
            let Some(db) = db else {
                return Err(AppError::validation("Mail is turned off."));
            };
            let before = (db.total_changes(), Work::of(memory));
            let done = work(db, memory);
            let wrote = db.total_changes() != before.0;
            (done, wrote || Work::of(memory).more_than(before.1))
        };
        // With the lock let go, so that who wakes does not wait for it.
        if ring {
            self.ring();
        }
        done.map_err(unreadable)
    }

    /// How many rows were written since Mail opened: the same while nothing changed.
    pub fn changes(&self) -> Result<u64, AppError> {
        self.db(|db| Ok(db.total_changes()))
    }

    /// The heads of the mails held, as they are now: read again only when something was written.
    pub fn heads(&self) -> Result<Arc<Held>, AppError> {
        self.db(|db| {
            let at = db.total_changes();
            let mut heads = lock(&self.heads);
            if let Some(kept) = heads.as_mut().filter(|kept| kept.at == at) {
                kept.used = Instant::now();
                return Ok(kept.held.clone());
            }
            let mut held = Held::new();
            for letter in store::heads(db)? {
                held.entry(letter.thread.clone()).or_default().push(letter);
            }
            held.retain(|_, letters| !letters.iter().all(|l| l.has(marks::TRASH)));
            let held = Arc::new(held);
            // Kept only where something will drop them again.
            let dropped = heads.is_some() || {
                let heads = self.heads.clone();
                thread::Builder::new()
                    .name("talaria-mail-heads".into())
                    .spawn(move || let_go(&heads))
                    .is_ok()
            };
            if dropped {
                *heads = Some(Heads {
                    at,
                    used: Instant::now(),
                    held: held.clone(),
                });
            }
            Ok(held)
        })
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

    /// A step of a send is reached. A test may act here.
    #[cfg_attr(not(feature = "steps"), allow(clippy::unused_self))]
    pub fn at(&self, step: &str) {
        #[cfg(feature = "steps")]
        if let Some(steps) = &self.setup.steps {
            steps(step);
        }
        #[cfg(not(feature = "steps"))]
        let _ = step;
    }

    /// The number of the load whose mail is held.
    pub fn load_number(&self) -> i64 {
        let load = self.meta("load").ok().flatten();
        load.and_then(|n| n.parse().ok()).unwrap_or(0)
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
