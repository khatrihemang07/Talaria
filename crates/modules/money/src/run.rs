//! One start of Transactions: the open database, and the thread that reads what was added.
//!
//! The database has one lock. Nothing slow happens while it is held: the reader is set up and
//! run on the queue's thread with no lock. Stopping closes the database, so work still under
//! way can write nothing afterwards, exactly as after a crash.

use std::collections::HashMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use talaria_core::{AppError, Asker, ModuleContext, Note};

use crate::book::Book;
use crate::count;
use crate::derive::Readings;
use crate::from_mail::{Kind, Post};
use crate::ids::Id;
use crate::intake::Halves;
use crate::mask::mask;
use crate::model::{Category, Pending, State, Statement};
use crate::passwords::{self, Password};
use crate::reader::{self, Outcome};
use crate::setup::Setup;
use crate::statements::move_on;
use crate::store::Store;
use crate::text::{days, period};
use crate::types::{MoneyColour, MoneyIcon, MoneyReader, MoneyReaderState};
use crate::undo::Step;

pub(crate) struct Inner {
    pub store: Store,
    book: Option<Arc<Book>>,
    /// What the printed rows were read as, for the next time the book is made.
    readings: Readings,
    pub reader: MoneyReader,
    /// The statement being read.
    pub reading: Option<u64>,
    /// Files read since the queue was last empty.
    pub done: u32,
    /// Passwords typed for one file, until it was tried. Gone with a restart, when it asks
    /// again.
    pub typed: HashMap<u64, Typed>,
    /// Files whose outcome could not be kept, and why. Tried again at the next start.
    pub stuck: HashMap<u64, String>,
    /// What is being asked of Mail.
    pub post: Post,
}

impl Inner {
    /// What is worked out, made again after a change.
    pub fn book(&mut self) -> Arc<Book> {
        if self.store.changed {
            self.book = None;
            self.store.changed = false;
        }
        self.book
            .get_or_insert_with(|| Arc::new(Book::new(&self.store.data, &mut self.readings)))
            .clone()
    }

    pub fn waiting(&self) -> impl Iterator<Item = &Statement> {
        self.store
            .data
            .statements
            .values()
            .filter(|s| s.state == State::Waiting && !self.stuck.contains_key(&s.id))
    }
}

/// A password typed for one file.
#[derive(Clone)]
pub(crate) struct Typed {
    pub secret: String,
    /// The number to keep it under, once it has opened the file.
    pub keep: Option<u64>,
    /// The undo token of typing it, by which its entry is found.
    pub token: String,
}

pub(crate) struct Run {
    pub setup: Setup,
    pub ctx: ModuleContext,
    pub dir: PathBuf,
    inner: Mutex<Option<Inner>>,
    bell: Condvar,
    pub stopped: AtomicBool,
    /// Set, and the bell rung, to end the sleep of a thread that asks Mail: one for each, as
    /// its kind is numbered.
    pub posted: Mutex<[bool; 2]>,
    /// How often the link to Mail was turned on or off.
    pub turned: AtomicU64,
    pub post_bell: Condvar,
    pub halves: Halves,
    /// Ends when the queue's thread has.
    gone: Mutex<Option<mpsc::Receiver<()>>>,
    /// The same of the thread that asks Mail.
    fetched: Mutex<Option<mpsc::Receiver<()>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn off() -> AppError {
    AppError::validation("Transactions is turned off.")
}

/// The categories there are at first.
pub(crate) fn first_categories() -> Vec<Category> {
    use MoneyColour as C;
    use MoneyIcon as I;
    [
        ("family", "Family", C::Orange, I::Heart, true),
        ("home", "Home and bills", C::Blue, I::House, true),
        ("groceries", "Groceries", C::Green, I::Basket, true),
        ("eating_out", "Eating out", C::Gold, I::Fork, true),
        ("travel", "Travel and transport", C::Teal, I::Train, true),
        ("shopping", "Shopping", C::Pink, I::Bag, true),
        ("friends", "Friends and others", C::Violet, I::People, true),
        ("loans", "Loans", C::Red, I::Bank, true),
        ("investments", "Investments", C::Indigo, I::Rising, true),
        ("other", "Other", C::Grey, I::Dots, true),
    ]
    .into_iter()
    .zip(0..)
    .map(|((id, name, colour, icon, counts), order)| Category {
        id: id.into(),
        name: name.into(),
        colour,
        icon,
        counts,
        order,
    })
    .collect()
}

/// What Activity says of a statement: the bank and the period, never a number. Where no account
/// is known yet, the bank it prints, and where it prints none, the file.
pub(crate) fn about(store: &Store, statement: &Statement) -> String {
    if statement.payments() {
        let (from, to) = statement.period();
        let mut said = "PhonePe payments".to_string();
        let period = period(from.as_deref(), to.as_deref());
        if !period.is_empty() {
            said = format!("{said}, {period}");
        }
        return said;
    }
    let mut names: Vec<String> = statement
        .accounts
        .iter()
        .flatten()
        .filter_map(|a| store.data.accounts.get(a))
        .map(|a| mask(store.data.account_name(a), None))
        .collect();
    if names.is_empty() {
        let sections = statement.answer.iter().flat_map(|a| &a.statements);
        let banks = sections.filter_map(|s| s.account.issuer.as_deref());
        names = banks.map(|bank| mask(bank, None)).collect();
    }
    names.dedup();
    if names.is_empty() {
        names.push(mask(&statement.file, None));
    }
    let (from, to) = statement.period();
    let period = period(from.as_deref(), to.as_deref());
    if !period.is_empty() {
        names.push(period);
    }
    names.join(", ")
}

/// An entry for something the queue or an action did by itself.
pub(crate) enum Notice {
    Said(Note, Option<Asker>),
    /// Of a change made by itself that is kept until Activity has it.
    Kept(Pending),
}

/// The entry for a statement that has just counted, kept until it is written.
pub(crate) fn counted(store: &mut Store, id: u64) -> Result<Notice, AppError> {
    let n = store.keep_undo(&Step::Counted { statement: id })?;
    let detail = store
        .data
        .statements
        .get(&id)
        .map(|s| about(store, s))
        .unwrap_or_default();
    let pending = Pending {
        n,
        detail,
        token: store.token(n)?,
        asker: store.data.statements.get(&id).and_then(|s| s.asker.clone()),
        wrong: false,
    };
    store.put_pending(pending.clone())?;
    Ok(Notice::Kept(pending))
}

/// An entry of something that did not work. Activity counts a repeated one on the entry before
/// it where kind and title agree, so each file's is of a kind of its own.
fn failure(title: &str, detail: &str, file: Option<u64>) -> Note {
    Note {
        kind: file.map_or_else(
            || "statement".into(),
            |id| format!("statement {}", Id::Statement(id)),
        ),
        title: title.into(),
        detail: detail.into(),
        item: None,
        failed: true,
    }
}

/// What one reading was started with.
struct Job {
    id: u64,
    file: PathBuf,
    name: String,
    unlocked: PathBuf,
    passwords: Vec<String>,
    /// The saved password at each place, where it is one.
    saved: Vec<Option<u64>>,
    /// The first of the passwords, where it was typed for this file.
    typed: Option<Typed>,
}

impl Run {
    pub fn open(setup: Setup, ctx: ModuleContext) -> Result<Arc<Self>, AppError> {
        let dir = ctx.data_dir().to_path_buf();
        let (mut store, aside) = Store::open(&dir)?;
        if !store.begun()? {
            store.atomic(|store| {
                for c in first_categories() {
                    let id = c.id.clone();
                    store.set_category(&id, Some(c))?;
                }
                store.set_meta("begun", "1")
            })?;
        }
        let now = (setup.clock.local)((setup.clock.now)());
        store.atomic(|store| count::count_payments_already_here(store, &now))?;
        read_if_new(&mut store, &setup.reader.made_of())?;
        if passwords::tidy(&dir)? {
            let _ = ctx.record(failure(
                "Saved passwords set aside",
                "They could not be read",
                None,
            ));
        }
        if aside {
            let _ = ctx.record(failure(
                "Transactions started afresh",
                "What it held could not be read and was set aside",
                None,
            ));
        }
        let inner = Inner {
            store,
            book: None,
            readings: Readings::default(),
            reader: MoneyReader {
                state: MoneyReaderState::SettingUp,
                reason: None,
            },
            reading: None,
            done: 0,
            typed: HashMap::new(),
            stuck: HashMap::new(),
            post: Post::default(),
        };
        // What was counted as Talaria quit, taken before the queue can count more.
        let pending: Vec<Notice> = inner
            .store
            .data
            .pending
            .values()
            .cloned()
            .map(Notice::Kept)
            .collect();
        let (alive, gone) = mpsc::channel::<()>();
        let run = Arc::new(Self {
            setup,
            ctx,
            dir,
            inner: Mutex::new(Some(inner)),
            bell: Condvar::new(),
            stopped: AtomicBool::new(false),
            posted: Mutex::new([false; 2]),
            turned: AtomicU64::new(0),
            post_bell: Condvar::new(),
            halves: Halves::default(),
            gone: Mutex::new(Some(gone)),
            fetched: Mutex::new(None),
        });
        let queue = run.clone();
        thread::Builder::new()
            .name("talaria-money".into())
            .spawn(move || {
                let _alive = alive;
                queue.work();
            })
            .map_err(|e| AppError::io("Transactions could not start reading.", e))?;
        // Both hold a sender: `stop` hears once both are gone.
        let (fetching, fetched) = mpsc::channel::<()>();
        for (name, kind) in [
            ("talaria-money-mail", Kind::Checks),
            ("talaria-money-search", Kind::Searches),
        ] {
            let mail = run.clone();
            let alive = fetching.clone();
            thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let _alive = alive;
                    // A fault with one mail must not end the fetching.
                    while catch_unwind(AssertUnwindSafe(|| mail.fetch_mail(kind))).is_err()
                        && !mail.stopped.load(Ordering::Relaxed)
                    {
                        thread::sleep(Duration::from_secs(5));
                    }
                })
                .map_err(|e| AppError::io("Transactions could not start fetching.", e))?;
        }
        drop(fetching);
        *lock(&run.fetched) = Some(fetched);
        run.record(pending);
        Ok(run)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        *lock(&self.inner) = None;
        self.bell.notify_all();
        self.post_wake();
        // The queue ends what it runs; give it a moment, so that nothing outlives Talaria.
        for gone in [&self.gone, &self.fetched] {
            if let Some(gone) = lock(gone).take() {
                let _ = gone.recv_timeout(Duration::from_secs(2));
            }
        }
    }

    /// Does `work` with what is held. It must not wait for anything.
    pub fn with<T>(
        &self,
        work: impl FnOnce(&mut Inner) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        lock(&self.inner).as_mut().ok_or_else(off).and_then(work)
    }

    pub fn post_wake(&self) {
        *lock(&self.posted) = [true; 2];
        self.post_bell.notify_all();
    }

    /// Wakes one of the two threads that ask Mail.
    pub fn post_wake_one(&self, kind: Kind) {
        lock(&self.posted)[kind as usize] = true;
        self.post_bell.notify_all();
    }

    /// Wakes the queue.
    pub fn wake(&self) {
        self.bell.notify_all();
    }

    /// Writes entries to Activity. One that cannot be written now is tried again at the next
    /// start.
    pub fn record(&self, notices: Vec<Notice>) {
        for notice in notices {
            // Without Activity there is nothing to say it in.
            match notice {
                Notice::Said(note, None) => drop(self.ctx.record(note)),
                Notice::Said(note, Some(asker)) => {
                    drop(self.ctx.record_for(&asker, note, None));
                }
                Notice::Kept(pending) => {
                    if self.write(&pending) {
                        let _ = self.with(|inner| inner.store.written(pending.n));
                    }
                }
            }
        }
    }

    fn write(&self, pending: &Pending) -> bool {
        if pending.wrong {
            let title = Some("Password did not open it");
            return matches!(self.ctx.amend(&pending.token, title, false), Ok(true));
        }
        let note = Note {
            kind: "statement".into(),
            title: "Statement counted".into(),
            detail: pending.detail.clone(),
            item: None,
            failed: false,
        };
        let token = pending.token.as_str();
        match &pending.asker {
            Some(asker) => self.ctx.record_for(asker, note, Some(token)).is_ok(),
            None => self.ctx.record_undoable(note, token).is_ok(),
        }
    }

    /// The entry of the action that typed a password is there only once that action has
    /// returned, and a file can be tried sooner than that. Waits for it, on the queue's thread.
    fn await_entry(&self, notices: &[Notice]) {
        for notice in notices {
            let Notice::Kept(pending) = notice else {
                continue;
            };
            for _ in 0..200 {
                if !pending.wrong || self.stopped.load(Ordering::Relaxed) || self.write(pending) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }

    pub fn file(&self, statement: &Statement) -> PathBuf {
        self.dir.join("files").join(&statement.kept)
    }

    fn work(&self) {
        loop {
            // A fault with one file must not end the queue.
            match catch_unwind(AssertUnwindSafe(|| self.turn())) {
                Ok(true) => {}
                Ok(false) => return,
                Err(_) => {
                    let _ = self.with(|inner| {
                        if let Some(id) = inner.reading.take() {
                            inner
                                .stuck
                                .insert(id, "Something went wrong while reading it.".into());
                        }
                        Ok(())
                    });
                    self.ctx.changed();
                }
            }
        }
    }

    /// One piece of the queue's work. `false` when the module has stopped.
    fn turn(&self) -> bool {
        let mut guard = lock(&self.inner);
        let Some(inner) = guard.as_mut() else {
            return false;
        };
        match inner.reader.state {
            MoneyReaderState::SettingUp => {
                drop(guard);
                self.set_up();
                return true;
            }
            MoneyReaderState::Ready => {
                if let Some(job) = self.job(inner) {
                    drop(guard);
                    self.ctx.changed();
                    self.read(job);
                    return true;
                }
            }
            MoneyReaderState::Failed => {}
        }
        drop(
            self.bell
                .wait_timeout(guard, Duration::from_secs(5))
                .unwrap_or_else(PoisonError::into_inner),
        );
        true
    }

    fn set_up(&self) {
        let done = self.setup.reader.set_up(&self.dir, &self.stopped);
        let failed = self
            .with(|inner| {
                inner.reader = MoneyReader {
                    state: if done.is_ok() {
                        MoneyReaderState::Ready
                    } else {
                        MoneyReaderState::Failed
                    },
                    reason: done.clone().err(),
                };
                Ok(done.err())
            })
            .ok()
            .flatten();
        if let Some(reason) = failed {
            let _ = self.ctx.record(failure(
                "The statement reader was not set up",
                &reason,
                None,
            ));
        }
        self.ctx.changed();
    }

    fn job(&self, inner: &mut Inner) -> Option<Job> {
        let next = inner.waiting().next()?.clone();
        inner.reading = Some(next.id);
        let typed = inner.typed.get(&next.id).cloned();
        let mut saved: Vec<Option<u64>> = Vec::new();
        let mut words = Vec::new();
        let kept: Vec<Password> = passwords::all(&self.dir)
            .into_iter()
            .filter(|p| !p.removed)
            .collect();
        if let Some(typed) = &typed {
            words.push(typed.secret.clone());
            let same = kept.iter().find(|p| p.secret == typed.secret);
            saved.push(same.map(|p| p.id));
        }
        for p in kept {
            words.push(p.secret);
            saved.push(Some(p.id));
        }
        Some(Job {
            id: next.id,
            file: self.file(&next),
            name: next.file.clone(),
            unlocked: self
                .dir
                .join("files")
                .join(format!("{}.unlocked", next.kept)),
            passwords: words,
            saved,
            typed,
        })
    }

    fn read(&self, job: Job) {
        let _ = fs::remove_file(&job.unlocked);
        let answer = self
            .setup
            .reader
            .read(
                &self.dir,
                &reader::Ask {
                    file: &job.file,
                    name: &job.name,
                    passwords: &job.passwords,
                    unlocked: &job.unlocked,
                },
                &self.stopped,
            )
            .and_then(|bytes| {
                let today = days(self.now().get(..10).unwrap_or_default());
                reader::answer(&bytes, today.unwrap_or_default())
            });
        let now = self.now();
        let notices = self.with(|inner| {
            // Named as being read until it is kept, so that a fault here is this file's.
            let kept = inner
                .store
                .atomic(|store| settle(store, &job, answer, &now, &self.dir));
            inner.reading = None;
            inner.typed.remove(&job.id);
            // The passwords are written only once what goes with them is kept.
            let kept = kept.and_then(|(notices, words)| {
                if let Some(words) = words {
                    passwords::keep(&self.dir, &words)?;
                }
                Ok(notices)
            });
            if let Ok(notices) = kept {
                inner.done += 1;
                return Ok(notices);
            }
            let why = "Talaria could not keep what it read. Free up some space, then turn \
                       Transactions off and on."
                .to_string();
            inner.stuck.insert(job.id, why.clone());
            let detail = format!("{}: {why}", mask(&job.name, None));
            let said = failure("A file was not kept", &detail, Some(job.id));
            let asker = inner.store.data.statements.get(&job.id);
            Ok(vec![Notice::Said(
                said,
                asker.and_then(|s| s.asker.clone()),
            )])
        });
        let _ = fs::remove_file(&job.unlocked);
        if let Ok(notices) = notices {
            self.await_entry(&notices);
            self.record(notices);
        }
        self.ctx.changed();
        // Room for another file from Mail.
        self.post_wake();
    }

    /// The local date and time, `2026-12-26T10:20`.
    pub fn now(&self) -> String {
        (self.setup.clock.local)((self.setup.clock.now)())
    }
}

/// Keeps what the reader said of one file.
fn settle(
    store: &mut Store,
    job: &Job,
    answer: Result<reader::Answer, String>,
    now: &str,
    dir: &std::path::Path,
) -> Result<(Vec<Notice>, Option<Vec<Password>>), AppError> {
    let none = (Vec::new(), None);
    let Some(mut statement) = store.data.statements.get(&job.id).cloned() else {
        return Ok(none);
    };
    // Left out while it was being read.
    if statement.state != State::Waiting {
        return Ok(none);
    }
    let opened_by = answer.as_ref().ok().and_then(|a| a.unlocked_with);
    let words = opened_by.and_then(|at| words_after(dir, job, at, &statement.file));
    // One tried with a password and still locked has waited since before.
    if !statement.trying {
        statement.since = now.into();
    }
    statement.wrong = false;
    statement.trying = false;
    let failed = match answer {
        Err(reason) => Some(reason),
        Ok(answer) => match answer.outcome {
            Outcome::Locked => {
                statement.state = State::Password;
                statement.wrong = job.typed.is_some();
                None
            }
            Outcome::Unsupported | Outcome::NoTable => Some(answer.why_not().into()),
            Outcome::Read => {
                if job.unlocked.exists() {
                    let file = dir.join("files").join(&statement.kept);
                    fs::rename(&job.unlocked, &file).map_err(crate::store::failed)?;
                    crate::store::private(&file);
                }
                statement.answer = Some(answer);
                statement.accounts.clear();
                None
            }
        },
    };
    if let Some(reason) = failed {
        let asker = statement.asker.clone();
        statement.state = State::Failed;
        statement.reason.clone_from(&reason);
        store.put_statement(statement)?;
        let detail = format!("{}: {reason}", mask(&job.name, None));
        let said = failure("A file was not read", &detail, Some(job.id));
        return Ok((vec![Notice::Said(said, asker)], words));
    }
    let read = statement.state == State::Waiting;
    // The one typed did not open it: its entry says so, and there is nothing to take back.
    let mut wrong = None;
    if statement.wrong
        && let Some(typed) = &job.typed
        && let Some((n, _)) = store.undo_step(&typed.token)?
    {
        statement.acts.retain(|act| *act != n);
        store.forget_undo(n)?;
        let pending = Pending {
            n,
            detail: String::new(),
            token: typed.token.clone(),
            asker: None,
            wrong: true,
        };
        store.put_pending(pending.clone())?;
        wrong = Some(Notice::Kept(pending));
    }
    store.put_statement(statement)?;
    // A password just kept is tried on every other file waiting for one.
    if job.typed.as_ref().is_some_and(|t| t.keep.is_some()) && words.is_some() {
        try_again(store)?;
    }
    if read && count::advance(store, job.id, now)? {
        let mut notices = vec![counted(store, job.id)?];
        notices.extend(move_on(store, now)?);
        return Ok((notices, words));
    }
    Ok((wrong.into_iter().collect(), words))
}

/// The passwords file as it is to be once the password at `at` has opened a file: a typed one
/// to be kept is added, and the saved one notes which file it last opened.
fn words_after(dir: &std::path::Path, job: &Job, at: usize, file: &str) -> Option<Vec<Password>> {
    let mut all = passwords::load(dir).ok()?;
    let opened = Some(mask(file, None));
    let kept = job.typed.as_ref().filter(|_| at == 0);
    let saved = job.saved.get(at).copied().flatten();
    if let Some(saved) = saved {
        all.iter_mut().find(|p| p.id == saved)?.opened = opened;
    } else {
        let typed = kept?;
        all.push(Password {
            id: typed.keep?,
            name: format!("For {}", mask(file, None)),
            secret: typed.secret.clone(),
            removed: false,
            opened,
        });
    }
    Some(all)
}

fn read_if_new(store: &mut Store, reader: &str) -> Result<(), AppError> {
    if reader.is_empty() || store.meta("read_by")?.as_deref() == Some(reader) {
        return Ok(());
    }
    store.atomic(|store| {
        read_again(store)?;
        store.set_meta("read_by", reader)
    })
}

/// What the last reader could not add up or make out waits for this one. Nothing of it was counted.
fn read_again(store: &mut Store) -> Result<(), AppError> {
    let stuck: Vec<Statement> = store
        .data
        .statements
        .values()
        .filter(|s| matches!(s.state, State::Figures | State::Failed))
        .cloned()
        .collect();
    for mut statement in stuck {
        statement.state = State::Waiting;
        statement.reason = String::new();
        store.put_statement(statement)?;
    }
    Ok(())
}

/// Every file that waits for a password waits to be read again.
pub(crate) fn try_again(store: &mut Store) -> Result<(), AppError> {
    let waiting: Vec<Statement> = store
        .data
        .statements
        .values()
        .filter(|s| s.state == State::Password)
        .cloned()
        .collect();
    for mut statement in waiting {
        statement.state = State::Waiting;
        statement.wrong = false;
        statement.trying = true;
        store.put_statement(statement)?;
    }
    Ok(())
}
