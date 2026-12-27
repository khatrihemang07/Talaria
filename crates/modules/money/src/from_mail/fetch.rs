//! The thread that asks Mail: for senders, for their statement mails and for one file at a
//! time. No lock is held while Mail is asked, and what is still to do is in the database, so
//! that quitting at any moment loses and doubles nothing.

use std::collections::VecDeque;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, Note};

use super::answers::{self, Handed, Mails, Senders};
use super::{FROM, OFFER};
use crate::intake;
use crate::model::{Looked, Sender, State, Wanted};
use crate::run::{Inner, Run};
use crate::store::Store;
use crate::types::{MoneyBack, MoneyMailBusy, MoneyReaderState, MoneySenderState};

const EVERY: i64 = 6 * 60 * 60;
/// Files from Mail wait for the reader only while fewer than this do.
const FEW: usize = 3;
/// No sender has more statement mails than are fetched in one look.
const MOST_LISTED: usize = 2000;
/// The first pause after a failure, which doubles up to the longest.
const PAUSE: i64 = 30;
const LONGEST_PAUSE: i64 = 60 * 60;
/// After this many tries, a mail whose file cannot be had goes behind the others.
const TRIES: u32 = 3;
/// A first search goes through years of mail.
const SEARCH_LIMIT: Duration = Duration::from_mins(10);
const ASK_LIMIT: Duration = Duration::from_mins(3);
/// How long it sleeps where nothing wakes it: for the six hours, a pause run out, or Mail
/// turned off.
const TICK: Duration = Duration::from_secs(2);
/// A setting is stored just after the module hears of it.
const STORED: Duration = Duration::from_millis(100);
const LOOK_AROUND: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Job {
    /// Look for senders.
    Find,
    /// Look at every sender that is on.
    All,
    /// One sender's mails; `listed` once Mail has named them all.
    Look { address: String, listed: bool },
}

#[derive(Default)]
pub(crate) struct Post {
    pub jobs: VecDeque<Job>,
    /// This start has had its first look.
    begun: bool,
    /// Why Mail could not give now, and why the last ask failed.
    pub unready: Option<String>,
    pub failed: Option<String>,
    failures: u32,
    paused_until: i64,
    pub busy: Option<MoneyMailBusy>,
}

impl Post {
    pub fn add(&mut self, job: Job) {
        let same = |other: &Job| match (&job, other) {
            (Job::Look { address: a, .. }, Job::Look { address: b, .. }) => a == b,
            _ => *other == job,
        };
        self.jobs.retain(|j| !same(j));
        self.jobs.push_back(job);
    }

    /// What the user asks for is done now, whatever failed before, and shows as under way at
    /// once.
    pub fn now(&mut self, doing: MoneyMailBusy) {
        self.busy = Some(doing);
        self.failures = 0;
        self.paused_until = 0;
        self.failed = None;
    }
}

/// The moment, in seconds, from which a sender's mails are wanted.
pub(super) fn since(sender: &Sender, now: i64) -> i64 {
    let months = |n: i64| now - n * 2_630_016;
    match sender.back {
        MoneyBack::New => sender.on_at,
        MoneyBack::Three => months(3),
        MoneyBack::Six => months(6),
        MoneyBack::Twelve => months(12),
        MoneyBack::All => 0,
    }
}

/// What the sender has brought since it was last said.
fn brought(store: &mut Store) -> Result<Vec<Note>, AppError> {
    let senders: Vec<Sender> = store
        .data
        .senders
        .values()
        .filter(|s| s.brought > 0)
        .cloned()
        .collect();
    let mut notes = Vec::new();
    for mut sender in senders {
        let n = sender.brought;
        let who = if sender.name.is_empty() {
            crate::mask::mask(&sender.address, None)
        } else {
            sender.name.clone()
        };
        let what = if n == 1 { "statement" } else { "statements" };
        notes.push(Note {
            kind: "mail".into(),
            title: "Statements from Mail".into(),
            detail: format!("{who}, {n} {what}"),
            item: None,
            failed: false,
        });
        sender.brought = 0;
        store.put_sender(sender)?;
    }
    Ok(notes)
}

fn checked(store: &mut Store, run: &Run) -> Result<(), AppError> {
    store.set_meta("mail_checked", &run.now())?;
    store.set_meta("mail_checked_at", &(run.setup.clock.now)().to_string())
}

/// What to do next, having seen whether the link is allowed.
fn next(run: &Run, inner: &mut Inner, allowed: bool) -> Result<Option<Job>, AppError> {
    let on = inner.store.meta("mail_on")?.as_deref() == Some("1");
    if !allowed {
        inner.post = Post::default();
        if on {
            inner.store.set_meta("mail_on", "0")?;
        }
        return Ok(None);
    }
    let now = (run.setup.clock.now)();
    let at = inner.store.meta("mail_checked_at")?;
    let at: i64 = at.and_then(|a| a.parse().ok()).unwrap_or_default();
    let found = inner.store.meta("mail_found")?.is_some();
    // Just turned on, or a search never got through: senders are looked for, nothing fetched.
    if !on || (!inner.post.begun && !found) {
        inner.store.set_meta("mail_on", "1")?;
        inner.post.add(Job::Find);
    } else if !inner.post.begun || (inner.post.jobs.is_empty() && now >= at + EVERY) {
        inner.post.add(Job::All);
    }
    inner.post.begun = true;
    if now < inner.post.paused_until {
        return Ok(None);
    }
    Ok(inner.post.jobs.front().cloned())
}

impl Run {
    pub fn fetch_mail(&self) {
        let mut looked_around = None::<Instant>;
        while !self.stopped.load(Ordering::Relaxed) {
            if !self.mail_step(&mut looked_around) {
                self.sleep(TICK);
            }
        }
    }

    /// Sleeps until woken by an action, a setting, the reader or stopping, at most `time`.
    fn sleep(&self, time: Duration) {
        let posted = self.posted.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut posted, _) = self
            .post_bell
            .wait_timeout_while(posted, time, |woken| {
                !*woken && !self.stopped.load(Ordering::Relaxed)
            })
            .unwrap_or_else(PoisonError::into_inner);
        let woken = std::mem::take(&mut *posted);
        drop(posted);
        if woken && !self.stopped.load(Ordering::Relaxed) {
            std::thread::sleep(STORED);
        }
    }

    /// One step, which asks Mail once at most. `false` when there is nothing to do for now.
    fn mail_step(&self, looked_around: &mut Option<Instant>) -> bool {
        let offers = self.ctx.offers();
        let allowed = offers.allowed(FROM, OFFER);
        let Ok((job, notes)) = self.with(|inner| {
            let job = next(self, inner, allowed)?;
            // What a look brought is said once it is over, however it ended.
            let notes = if inner.post.jobs.is_empty() {
                inner.store.atomic(brought)?
            } else {
                Vec::new()
            };
            Ok((job, notes))
        }) else {
            return false;
        };
        for note in notes {
            let _ = self.ctx.record(note);
            self.ctx.changed();
        }
        if !allowed {
            return false;
        }
        // Takes Mail's own lock: not too often where there is nothing to ask.
        if job.is_some() || looked_around.is_none_or(|at| at.elapsed() >= LOOK_AROUND) {
            *looked_around = Some(Instant::now());
            let unready = offers.unavailable(FROM, OFFER);
            let (ready, changed) = self
                .with(|inner| {
                    let changed = inner.post.unready != unready;
                    inner.post.unready.clone_from(&unready);
                    if unready.is_some() {
                        inner.post.busy = None;
                    }
                    Ok((unready.is_none(), changed))
                })
                .unwrap_or_default();
            if changed {
                self.ctx.changed();
            }
            if !ready {
                return false;
            }
        }
        match job {
            None => false,
            Some(Job::Find) => self.find(),
            Some(Job::All) => self.all(),
            Some(Job::Look { address, listed }) => self.look(&address, listed),
        }
    }

    fn all(&self) -> bool {
        let done = self.with(|inner| {
            inner.post.jobs.pop_front();
            let on: Vec<String> = inner
                .store
                .data
                .senders
                .values()
                .filter(|s| s.state == MoneySenderState::On)
                .map(|s| s.address.clone())
                .collect();
            if on.is_empty() {
                inner.store.atomic(|store| checked(store, self))?;
                if inner.post.jobs.is_empty() {
                    inner.post.busy = None;
                }
            }
            for address in on {
                inner.post.add(Job::Look {
                    address,
                    listed: false,
                });
            }
            Ok(())
        });
        done.is_ok()
    }

    /// Asks Mail and waits, with no lock held. `None` where what it was for is off meanwhile:
    /// its answer is then nobody's.
    fn ask(
        &self,
        input: Value,
        limit: Duration,
        wanted: impl Fn(&Inner) -> bool,
    ) -> Option<Result<Value, AppError>> {
        let (sent, answered) = mpsc::channel();
        let asked = self
            .ctx
            .offers()
            .ask(FROM, OFFER, input, limit, move |answer| {
                let _ = sent.send(answer);
            });
        if let Err(e) = asked {
            return Some(Err(e));
        }
        loop {
            match answered.recv_timeout(Duration::from_millis(100)) {
                Ok(answer) => return Some(answer),
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => {
                    let still = !self.stopped.load(Ordering::Relaxed)
                        && self.ctx.offers().allowed(FROM, OFFER)
                        && self.with(|inner| Ok(wanted(inner))).unwrap_or_default();
                    if !still {
                        return None;
                    }
                }
            }
        }
    }

    /// The answer as what it should be. A failure pauses, longer each time.
    fn understood<T: serde::de::DeserializeOwned>(
        &self,
        answer: Result<Value, AppError>,
    ) -> Option<T> {
        let read = answer.and_then(|value| {
            serde_json::from_value(value).map_err(|_| {
                AppError::new(ErrorCode::Internal, "Mail's answer was not understood.")
            })
        });
        let now = (self.setup.clock.now)();
        let (value, failed) = match read {
            Ok(value) => (Some(value), None),
            Err(e) => (None, Some(e.message)),
        };
        let _ = self.with(|inner| {
            if let Some(why) = &failed {
                let post = &mut inner.post;
                post.failures = post.failures.saturating_add(1);
                let pause = PAUSE << post.failures.saturating_sub(1).min(12);
                post.paused_until = now + pause.min(LONGEST_PAUSE);
                post.failed = Some(why.clone());
                post.busy = None;
            } else {
                inner.post.failures = 0;
                inner.post.failed = None;
            }
            Ok(())
        });
        if failed.is_some() {
            self.ctx.changed();
        }
        value
    }

    fn reading_goes_on(&self) -> bool {
        self.with(|inner| Ok(inner.reader.state != MoneyReaderState::Failed))
            .unwrap_or_default()
    }

    fn busy(&self, busy: MoneyMailBusy) {
        let changed = self.with(|inner| Ok(inner.post.busy.replace(busy) != Some(busy)));
        if changed.unwrap_or_default() {
            self.ctx.changed();
        }
    }

    /// Takes the job off once it is done.
    fn over(&self, inner: &mut Inner, job: &Job) -> Result<(), AppError> {
        inner.post.jobs.retain(|j| j != job);
        if inner.post.jobs.is_empty() {
            inner.post.busy = None;
        }
        inner.store.atomic(|store| checked(store, self))
    }

    fn find(&self) -> bool {
        self.busy(MoneyMailBusy::Finding);
        let wanted = |inner: &Inner| inner.post.jobs.contains(&Job::Find);
        let Some(answer) = self.ask(json!({"ask": "senders"}), SEARCH_LIMIT, wanted) else {
            return true;
        };
        let Some(found) = self.understood::<Senders>(answer) else {
            return false;
        };
        let found = answers::senders(found);
        let _ = self.with(|inner| {
            inner.store.atomic(|store| {
                keep_senders(store, found)?;
                store.set_meta("mail_found", "1")
            })?;
            self.over(inner, &Job::Find)
        });
        self.ctx.changed();
        true
    }

    fn look(&self, address: &str, listed: bool) -> bool {
        let job = Job::Look {
            address: address.into(),
            listed,
        };
        let now = (self.setup.clock.now)();
        let next = self.with(|inner| {
            let data = &inner.store.data;
            let sender = data.senders.get(address);
            let Some(sender) = sender.filter(|s| s.state == MoneySenderState::On) else {
                self.over(inner, &job)?;
                return Ok(Next::Done);
            };
            // All of the mails are listed first, so that the whole count is known.
            if !listed && data.wanted.values().filter(|w| w.sender == address).count() < MOST_LISTED
            {
                let looked = data.looked.iter().filter(|l| l.1.sender == address);
                let wanted = data.wanted.values().filter(|w| w.sender == address);
                let mut skip: Vec<&String> =
                    looked.map(|l| l.0).chain(wanted.map(|w| &w.id)).collect();
                skip.sort();
                return Ok(Next::List(json!({"ask": "mails", "senders": [address],
                    "since": since(sender, now), "skip": skip})));
            }
            let mail = data
                .wanted
                .values()
                .filter(|w| w.sender == address)
                .min_by_key(|w| (w.tries / TRIES, w.at, &w.id));
            let Some(mail) = mail else {
                self.over(inner, &job)?;
                return Ok(Next::Done);
            };
            // Nothing is being taken from the queue: it does not say that it goes on.
            if inner.reader.state == MoneyReaderState::Failed {
                inner.post.busy = None;
            }
            let waiting = data
                .statements
                .values()
                .filter(|s| s.state == State::Waiting && !inner.stuck.contains_key(&s.id))
                .count();
            Ok(if waiting < FEW {
                Next::File(mail.clone())
            } else {
                Next::Wait
            })
        });
        // Still wanted while the sender is on and looked at, also if the look was asked for
        // anew meanwhile.
        let on = |inner: &Inner| {
            let sender = inner.store.data.senders.get(address);
            sender.is_some_and(|s| s.state == MoneySenderState::On)
                && inner
                    .post
                    .jobs
                    .iter()
                    .any(|j| matches!(j, Job::Look { address: a, .. } if a == address))
        };
        match next {
            // The reader has enough, or what is held cannot be read.
            Err(_) | Ok(Next::Wait) => false,
            Ok(Next::Done) => {
                self.ctx.changed();
                true
            }
            Ok(Next::List(input)) => {
                self.busy(MoneyMailBusy::Fetching);
                let Some(answer) = self.ask(input, ASK_LIMIT, on) else {
                    return true;
                };
                let Some(mails) = self.understood::<Mails>(answer) else {
                    return false;
                };
                let (mails, more) = answers::mails(mails, address);
                let kept = self.with(|inner| {
                    let new = inner
                        .store
                        .atomic(|store| keep_mails(store, address, mails))?;
                    // Nothing new, or nothing more: what is wanted now is all there is.
                    if !more || new == 0 {
                        for j in inner.post.jobs.iter_mut().filter(|j| **j == job) {
                            *j = Job::Look {
                                address: address.into(),
                                listed: true,
                            };
                        }
                    }
                    Ok(())
                });
                self.ctx.changed();
                kept.is_ok()
            }
            Ok(Next::File(mail)) => {
                if self.reading_goes_on() {
                    self.busy(MoneyMailBusy::Fetching);
                }
                self.fetch_file(address, mail, &on)
            }
        }
    }

    /// Fetches the first file still wanted of one mail, and keeps it.
    fn fetch_file(&self, address: &str, mail: Wanted, on: &dyn Fn(&Inner) -> bool) -> bool {
        let Some(file) = mail.files.first().cloned() else {
            return false;
        };
        let input = json!({"ask": "file", "id": mail.id, "part": file.part, "senders": [address]});
        let Some(answer) = self.ask(input, ASK_LIMIT, on) else {
            return true;
        };
        let Some(handed) = self.understood::<Handed>(answer) else {
            let _ = self.with(|inner| {
                let Some(mut wanted) = inner.store.data.wanted.get(&mail.id).cloned() else {
                    return Ok(());
                };
                wanted.tries = wanted.tries.saturating_add(1);
                inner.store.put_wanted(wanted)
            });
            return false;
        };
        // What cannot be a statement's file is as good as gone.
        let bytes = (!handed.gone && handed.data.len() <= answers::MOST_DATA)
            .then(|| STANDARD.decode(handed.data.as_bytes()).ok())
            .flatten()
            .filter(|b| !b.is_empty() && b.len() <= intake::LARGEST);
        // Written with no lock held.
        let staged = match bytes {
            Some(bytes) => match intake::stage(&self.dir, &bytes) {
                Ok(whole) => Some(whole),
                Err(e) => {
                    let _ = self.understood::<Value>(Err(e));
                    return false;
                }
            },
            None => None,
        };
        let name = if handed.name.is_empty() {
            file.name.as_str()
        } else {
            handed.name.as_str()
        };
        let kept = self.with(|inner| {
            // Not where the sender went off, or a shorter time dropped the mail meanwhile.
            if !on(inner) || !inner.store.data.wanted.contains_key(&mail.id) {
                return Ok(());
            }
            if inner.waiting().next().is_none() && inner.reading.is_none() {
                inner.done = 0;
            }
            inner.store.atomic(|store| {
                let new = match &staged {
                    Some(whole) => intake::keep_fetched(self, store, name, whole)?,
                    None => false,
                };
                had(store, address, &mail.id, new)
            })
        });
        self.wake();
        self.ctx.changed();
        if let Err(e) = kept {
            let _ = self.understood::<Value>(Err(e));
            return false;
        }
        true
    }
}

enum Next {
    Done,
    /// The reader has enough for now.
    Wait,
    List(Value),
    File(Wanted),
}

/// One file of a mail has been kept, or is of no use. With its last, the mail is looked at.
fn had(store: &mut Store, address: &str, id: &str, new: bool) -> Result<(), AppError> {
    let Some(mut mail) = store.data.wanted.get(id).cloned() else {
        return Ok(());
    };
    if !mail.files.is_empty() {
        mail.files.remove(0);
    }
    if mail.files.is_empty() {
        store.remove_wanted(id)?;
        store.put_looked(Looked {
            id: id.into(),
            sender: address.into(),
        })?;
    } else {
        store.put_wanted(mail)?;
    }
    if new && let Some(mut sender) = store.data.senders.get(address).cloned() {
        sender.fetched = sender.fetched.saturating_add(1);
        sender.brought = sender.brought.saturating_add(1);
        store.put_sender(sender)?;
    }
    Ok(())
}

/// Keeps what Mail listed; how many of them were not known before.
fn keep_mails(
    store: &mut Store,
    address: &str,
    mails: Vec<answers::Mail>,
) -> Result<usize, AppError> {
    let mut new = 0;
    for mail in mails {
        if store.data.looked.contains_key(&mail.id) || store.data.wanted.contains_key(&mail.id) {
            continue;
        }
        new += 1;
        if mail.files.is_empty() {
            store.put_looked(Looked {
                id: mail.id,
                sender: address.into(),
            })?;
        } else {
            store.put_wanted(Wanted {
                id: mail.id,
                sender: address.into(),
                at: mail.at,
                files: mail.files,
                tries: 0,
            })?;
        }
    }
    Ok(new)
}

/// What a search found, beside what was decided before.
fn keep_senders(store: &mut Store, found: Vec<answers::Sender>) -> Result<(), AppError> {
    let undecided: Vec<String> = store
        .data
        .senders
        .values()
        .filter(|s| s.state == MoneySenderState::New)
        .filter(|s| !found.iter().any(|f| f.address == s.address))
        .map(|s| s.address.clone())
        .collect();
    for address in undecided {
        store.remove_sender(&address)?;
    }
    for f in found {
        let mut sender = store
            .data
            .senders
            .get(&f.address)
            .cloned()
            .unwrap_or_else(|| Sender {
                address: f.address.clone(),
                name: String::new(),
                mails: 0,
                without_file: 0,
                from: None,
                to: None,
                subject: String::new(),
                state: MoneySenderState::New,
                back: MoneyBack::Twelve,
                on_at: 0,
                fetched: 0,
                brought: 0,
            });
        sender.name = f.name;
        sender.mails = f.mails;
        sender.without_file = f.without_file;
        sender.from = f.from;
        sender.to = f.to;
        sender.subject = f.subject;
        store.put_sender(sender)?;
    }
    Ok(())
}
