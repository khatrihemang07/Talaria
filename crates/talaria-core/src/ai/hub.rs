//! The runs in progress and how each connection last did. None of that is saved; every request is
//! written to the record.
//!
//! Locking: the runs lock is taken after a module's lock and before the state lock, never the other
//! way round. It is not held while calling the runner, a `done` or the change listener.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, thread};

use super::record::{Asked, Ended, Record};
use super::runner::{AiAccess, AiAnswer, AiReport, AiRequest, AiRunner, AiStop};
use super::types::{AiStatus, AiTarget};
use crate::settings::Store;
use crate::slot::Listener;
use crate::{AppError, ErrorCode};

/// Runs at once over the whole engine, of those that may only answer and of those with full
/// access; the rest wait their turn. A long piece of work so holds up no quick answer.
const fn at_once(access: AiAccess) -> usize {
    match access {
        AiAccess::Answer => 2,
        AiAccess::Full => 1,
    }
}
/// How often a waiting run looks whether it was stopped.
const LOOK: Duration = Duration::from_millis(20);
/// How long quitting, or removing a module's data, waits for runs to end.
const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct Hub {
    pub(crate) runner: Arc<dyn AiRunner>,
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) record: Record,
    listener: Arc<Listener>,
    pub(crate) runs: Mutex<Runs>,
    moved: Condvar,
    /// One change to the connections at a time, so a key and its settings stay together. The only
    /// lock held while the runner is called, and no run takes it.
    pub(crate) edits: Mutex<()>,
}

#[derive(Default)]
pub(crate) struct Runs {
    /// Numbers runs, module sessions and status generations, so none is ever seen twice.
    last: u64,
    /// In the order asked, each with what it may do.
    waiting: VecDeque<(u64, AiAccess)>,
    running: Vec<AiAccess>,
    live: BTreeMap<u64, Live>,
    /// The modules that are running now.
    sessions: HashMap<&'static str, u64>,
    status: HashMap<String, Status>,
    /// Connections whose address and key are changing.
    held: HashSet<String>,
    pub(crate) closed: bool,
}

struct Live {
    /// Absent for a connection's test.
    module: Option<&'static str>,
    connection: String,
    stop: AiStop,
    /// The runner has let go; only `done` may still be running.
    returned: bool,
}

struct Status {
    generation: u64,
    testing: bool,
    last: AiStatus,
}

/// One thing to ask one connection.
pub(crate) struct Job {
    pub(crate) module: Option<&'static str>,
    pub(crate) connection: String,
    /// The connection's name now, for the record.
    pub(crate) name: String,
    pub(crate) target: AiTarget,
    pub(crate) request: AiRequest,
    /// The engine's local date and time.
    pub(crate) asked: String,
}

impl Runs {
    fn number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// Whether it is this one's turn: a place of its kind is free, and it is the first of its
    /// kind in line.
    fn has_turn(&self, ticket: u64, access: AiAccess) -> bool {
        self.running.iter().filter(|a| **a == access).count() < at_once(access)
            && self.waiting.iter().find(|(_, a)| *a == access) == Some(&(ticket, access))
    }

    pub(crate) fn runs_module(&self, module: &str, session: u64) -> bool {
        self.sessions.get(module) == Some(&session)
    }

    fn entry(&mut self, connection: &str) -> &mut Status {
        let generation = self.number();
        self.status
            .entry(connection.into())
            .or_insert_with(|| Status {
                generation,
                testing: false,
                last: AiStatus::Untested,
            })
    }

    /// Which version of a connection a result belongs to.
    pub(crate) fn generation(&mut self, connection: &str) -> u64 {
        self.entry(connection).generation
    }

    /// Refuses while a connection's address and key are changing, so that neither address is ever
    /// asked with the other's key.
    pub(crate) fn settled(&self, connection: &str) -> Result<(), AppError> {
        if self.held.contains(connection) {
            return Err(AppError::validation(
                "This connection is being changed. Try again in a moment.",
            ));
        }
        Ok(())
    }

    pub(crate) fn status(&self, connection: &str) -> AiStatus {
        match self.status.get(connection) {
            Some(s) if s.testing => AiStatus::Testing,
            Some(s) => s.last.clone(),
            None => AiStatus::Untested,
        }
    }

    pub(crate) fn testing(&mut self, connection: &str) -> &mut bool {
        &mut self.entry(connection).testing
    }

    fn stop_where(&self, which: impl Fn(&Live) -> bool) {
        for live in self.live.values().filter(|l| which(l)) {
            live.stop.stop();
        }
    }
}

fn status_of(result: &Result<AiAnswer, AppError>) -> AiStatus {
    match result {
        Ok(_) => AiStatus::Working,
        Err(e) => AiStatus::Failed {
            reason: e.message.clone(),
        },
    }
}

fn stopped() -> AppError {
    AppError::new(ErrorCode::Ai, "The request was stopped.")
}

impl Hub {
    pub(crate) fn new(
        runner: Arc<dyn AiRunner>,
        store: Arc<Mutex<Store>>,
        record: Record,
        listener: Arc<Listener>,
    ) -> Self {
        Self {
            runner,
            store,
            record,
            listener,
            runs: Mutex::default(),
            moved: Condvar::new(),
            edits: Mutex::new(()),
        }
    }

    pub(crate) fn runs(&self) -> MutexGuard<'_, Runs> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn signal(&self) {
        if let Some(listener) = self.listener.get() {
            listener();
        }
    }

    /// Puts a job in line and returns at once. `done` is called exactly once, on the job's own
    /// thread, unless this returns an error.
    pub(crate) fn submit(
        self: &Arc<Self>,
        runs: &mut Runs,
        job: Job,
        done: impl FnOnce(Result<AiAnswer, AppError>, &AiStop) + Send + 'static,
    ) -> Result<AiStop, AppError> {
        if runs.closed {
            return Err(AppError::validation("Talaria is closing."));
        }
        if let Some(folder) = &job.request.folder {
            fs::create_dir_all(folder)
                .map_err(|e| AppError::io("The folder for AI could not be created.", e))?;
        }
        // Stored before anything is asked: what cannot be recorded does not run.
        let record = self.record.asked(&Asked {
            module: job.module,
            request: &job.request,
            connection_id: &job.connection,
            connection: &job.name,
            target: &job.target,
            local: &job.asked,
        })?;
        let ticket = runs.number();
        let access = job.request.access;
        let stop = AiStop::default();
        let (hub, flag) = (self.clone(), stop.clone());
        let connection = job.connection.clone();
        let module = job.module;
        // The thread waits for the runs lock, which the caller holds until the job is listed.
        thread::Builder::new()
            .name("talaria-ai".into())
            .spawn(move || {
                let result = hub.answer(ticket, record, &job, &flag);
                // A panic in `done` must not leave the job counted for ever.
                let _ = catch_unwind(AssertUnwindSafe(|| done(result, &flag)));
                hub.runs().live.remove(&ticket);
                hub.moved.notify_all();
            })
            .map_err(|e| {
                self.record.ended(
                    record,
                    &Ended {
                        outcome: "crashed",
                        started: None,
                        report: &AiReport::default(),
                    },
                );
                AppError {
                    details: Some(e.to_string()),
                    ..AppError::new(ErrorCode::Internal, "The request could not be started.")
                }
            })?;
        runs.waiting.push_back((ticket, access));
        runs.live.insert(
            ticket,
            Live {
                module,
                connection,
                stop: stop.clone(),
                returned: false,
            },
        );
        Ok(stop)
    }

    /// Waits for a turn, runs, gives the turn up and completes the record.
    fn answer(
        &self,
        ticket: u64,
        record: i64,
        job: &Job,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        let mut report = AiReport::default();
        let ended = |outcome, started, report: &AiReport| {
            self.record.ended(
                record,
                &Ended {
                    outcome,
                    started,
                    report,
                },
            );
        };
        let mut runs = self.runs();
        loop {
            if stop.stopped() {
                runs.waiting.retain(|(t, _)| *t != ticket);
                ended("stopped", None, &report);
                Self::returned(&mut runs, ticket);
                drop(runs);
                self.moved.notify_all();
                return Err(stopped());
            }
            if runs.has_turn(ticket, job.request.access) {
                break;
            }
            runs = self
                .moved
                .wait_timeout(runs, LOOK)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        runs.waiting.retain(|(t, _)| *t != ticket);
        runs.running.push(job.request.access);
        drop(runs);
        self.moved.notify_all();
        let started = SystemTime::now();
        let mut panicked = false;
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.runner.run_reporting(
                &job.connection,
                &job.target,
                &job.request,
                stop,
                &mut report,
            )
        }))
        .unwrap_or_else(|_| {
            panicked = true;
            Err(AppError::new(
                ErrorCode::Ai,
                "AI stopped unexpectedly. Try again.",
            ))
        });
        if let Ok(answer) = &result
            && answer.usage.is_some()
        {
            report.usage.clone_from(&answer.usage);
        }
        let outcome = match &result {
            _ if stop.stopped() => "stopped",
            Ok(_) => "done",
            Err(_) if panicked => "crashed",
            Err(e) => report.failure.unwrap_or(match e.code {
                ErrorCode::Prerequisite => "prerequisite",
                _ => "failed",
            }),
        };
        // Before the run counts as over, so that removing a module's data comes after it.
        ended(outcome, Some(started), &report);
        let mut runs = self.runs();
        if let Some(at) = runs.running.iter().position(|a| *a == job.request.access) {
            runs.running.swap_remove(at);
        }
        Self::returned(&mut runs, ticket);
        drop(runs);
        self.moved.notify_all();
        match result {
            // Whoever stopped it no longer wants it.
            Ok(_) if stop.stopped() => Err(stopped()),
            Ok(answer) => Ok(AiAnswer {
                record: Some(record),
                ..answer
            }),
            other => other,
        }
    }

    fn returned(runs: &mut Runs, ticket: u64) {
        if let Some(live) = runs.live.get_mut(&ticket) {
            live.returned = true;
        }
    }

    /// How a module's request went says how the connection is doing, unless it was stopped or the
    /// connection has changed since.
    pub(crate) fn report(
        &self,
        connection: &str,
        generation: u64,
        result: &Result<AiAnswer, AppError>,
        stop: &AiStop,
    ) {
        if stop.stopped() {
            return;
        }
        let next = status_of(result);
        let changed = match self.runs().status.get_mut(connection) {
            Some(s) if s.generation == generation && s.last != next => {
                s.last = next;
                true
            }
            _ => false,
        };
        if changed {
            self.signal();
        }
    }

    /// Keeps a test's result, if the connection is still the one that was tested.
    pub(crate) fn tested(
        &self,
        connection: &str,
        generation: u64,
        result: &Result<AiAnswer, AppError>,
        stop: &AiStop,
    ) {
        let kept = match self.runs().status.get_mut(connection) {
            Some(s) if s.generation == generation => {
                s.testing = false;
                if !stop.stopped() {
                    s.last = status_of(result);
                }
                true
            }
            _ => false,
        };
        if kept {
            self.signal();
        }
    }

    /// A module has started: the number its requests are made under.
    pub(crate) fn begin_session(&self, module: &'static str) -> u64 {
        self.end_session(module);
        let mut runs = self.runs();
        let session = runs.number();
        runs.sessions.insert(module, session);
        session
    }

    /// A module has stopped: its runs are told to stop, and it can ask for no more.
    pub(crate) fn end_session(&self, module: &str) {
        let mut runs = self.runs();
        runs.sessions.remove(module);
        runs.stop_where(|l| l.module == Some(module));
    }

    /// The connection is gone or edited: how it did no longer counts, nor does a test of it.
    pub(crate) fn forget(&self, connection: &str) {
        let mut runs = self.runs();
        runs.status.remove(connection);
        runs.stop_where(|l| l.module.is_none() && l.connection == connection);
    }

    /// Stops a module's runs; it may ask again.
    pub(crate) fn stop_module(&self, module: &str) {
        self.runs().stop_where(|l| l.module == Some(module));
    }

    /// Stops a connection's runs and lets none start during `change`. A run that already has its
    /// address reads the key later, and looks whether it was stopped after that.
    pub(crate) fn holding<T>(&self, connection: &str, change: impl FnOnce() -> T) -> T {
        {
            let mut runs = self.runs();
            runs.held.insert(connection.into());
            runs.stop_where(|l| l.connection == connection);
        }
        let result = change();
        self.runs().held.remove(connection);
        result
    }

    pub(crate) fn stop_connection(&self, connection: &str) {
        self.runs().stop_where(|l| l.connection == connection);
    }

    /// Stops everything, at quit, and takes no more.
    pub(crate) fn close(&self) {
        let mut runs = self.runs();
        runs.closed = true;
        runs.stop_where(|_| true);
    }

    /// Waits a little for the runner to let go of a module's runs, so that nothing is still
    /// writing into its folder.
    pub(crate) fn drain(&self, module: &str) {
        self.wait(|runs| {
            runs.live
                .values()
                .all(|l| l.module != Some(module) || l.returned)
        });
    }

    /// Waits a little for every run and its `done` to end.
    pub(crate) fn finish(&self) {
        self.wait(|runs| runs.live.is_empty());
    }

    fn wait(&self, over: impl Fn(&Runs) -> bool) {
        let end = Instant::now() + PATIENCE;
        let mut runs = self.runs();
        while !over(&runs) && Instant::now() < end {
            runs = self
                .moved
                .wait_timeout(runs, LOOK)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The folder a test works in.
    pub(crate) fn test_folder(data_dir: &std::path::Path) -> PathBuf {
        data_dir.join("ai").join("work")
    }
}
