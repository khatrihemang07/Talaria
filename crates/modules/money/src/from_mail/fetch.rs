//! The thread that asks Mail: for senders, for their statement mails and for one file at a
//! time. No lock is held while Mail is asked, and what is still to do is in the database, so
//! that quitting at any moment loses and doubles nothing.

use std::collections::{BTreeMap, VecDeque};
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
/// Tries at one mail's file in one look. It is wanted still at the next.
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
    /// Look for senders, and then at those already on where `then_fetch`.
    Find {
        then_fetch: bool,
    },
    /// Look at every sender that is on.
    All,
    Look(Look),
}

/// One look at a sender's mails.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Look {
    pub address: String,
    /// Mail has named them all.
    listed: bool,
    /// Which asking for this look it is: one asked anew takes the place of the one before.
    nth: u64,
    /// How often each mail's file could not be had in this look.
    tried: BTreeMap<String, u32>,
}

impl Job {
    fn about_the_same(&self, other: &Job) -> bool {
        match (self, other) {
            (Job::Find { .. }, Job::Find { .. }) | (Job::All, Job::All) => true,
            (Job::Look(a), Job::Look(b)) => a.address == b.address,
            _ => false,
        }
    }
}

#[derive(Default)]
pub(crate) struct Post {
    jobs: VecDeque<Job>,
    looks: u64,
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
    pub fn add(&mut self, mut job: Job) {
        if let Job::Find { then_fetch } = &mut job {
            *then_fetch |= self.jobs.contains(&Job::Find { then_fetch: true });
        }
        self.jobs.retain(|j| !j.about_the_same(&job));
        self.jobs.push_back(job);
    }

    /// Looks at one sender anew.
    pub fn look(&mut self, address: String) {
        self.looks += 1;
        self.add(Job::Look(Look {
            address,
            nth: self.looks,
            ..Look::default()
        }));
    }

    fn looking(&self, address: &str) -> bool {
        self.jobs
            .iter()
            .any(|j| matches!(j, Job::Look(l) if l.address == address))
    }

    fn finding(&self) -> bool {
        self.jobs.iter().any(|j| matches!(j, Job::Find { .. }))
    }

    /// Where this very job stands, if nothing has taken its place.
    fn place(&self, job: &Job) -> Option<usize> {
        self.jobs.iter().position(|j| match (j, job) {
            (Job::Look(a), Job::Look(b)) => a.nth == b.nth,
            _ => j.about_the_same(job),
        })
    }

    fn done(&mut self, job: &Job) {
        if let Some(at) = self.place(job) {
            self.jobs.remove(at);
        }
    }

    /// Behind the others: one that failed holds none of them up.
    fn behind(&mut self, job: &Job) {
        if let Some(job) = self.place(job).and_then(|at| self.jobs.remove(at)) {
            self.jobs.push_back(job);
        }
    }

    fn change(&mut self, job: &Job, change: impl FnOnce(&mut Look)) {
        if let Some(at) = self.place(job)
            && let Some(Job::Look(look)) = self.jobs.get_mut(at)
        {
            change(look);
        }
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

/// What each sender whose look is over has brought since it was last said.
fn brought(store: &mut Store, post: &Post) -> Result<Vec<Note>, AppError> {
    if post.jobs.contains(&Job::All) {
        return Ok(Vec::new());
    }
    let senders: Vec<Sender> = store
        .data
        .senders
        .values()
        .filter(|s| s.brought > 0 && !post.looking(&s.address))
        .cloned()
        .collect();
    let mut notes = Vec::new();
    for mut sender in senders {
        let n = sender.brought;
        let who = sender.called();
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
        inner.post.add(Job::Find { then_fetch: true });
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
            let said = inner.store.data.senders.values().any(|s| s.brought > 0);
            let notes = if said {
                let post = &inner.post;
                inner.store.atomic(|store| brought(store, post))?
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
            Some(job @ Job::Find { .. }) => self.find(&job),
            Some(Job::All) => self.all(),
            Some(Job::Look(look)) => self.look(look),
        }
    }

    fn all(&self) -> bool {
        let done = self.with(|inner| {
            inner.post.done(&Job::All);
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
                inner.post.look(address);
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

    /// The answer as what it should be. A fault of Mail as a whole pauses, longer each time;
    /// one of the single thing asked for does not. Either way the job goes behind the others,
    /// and where it was for a file of `mail`, that counts as a try.
    fn understood<T: serde::de::DeserializeOwned>(
        &self,
        answer: Result<Value, AppError>,
        job: &Job,
        mail: Option<&str>,
    ) -> Option<T> {
        let read = answer.and_then(|value| {
            serde_json::from_value(value).map_err(|_| {
                AppError::new(ErrorCode::Internal, "Mail's answer was not understood.")
            })
        });
        match read {
            Ok(value) => {
                let _ = self.with(|inner| {
                    inner.post.failures = 0;
                    inner.post.failed = None;
                    Ok(())
                });
                Some(value)
            }
            Err(e) => {
                self.fail(&e, job, mail);
                None
            }
        }
    }

    fn fail(&self, error: &AppError, job: &Job, mail: Option<&str>) {
        let now = (self.setup.clock.now)();
        let _ = self.with(|inner| {
            let post = &mut inner.post;
            if let Some(id) = mail
                && matches!(error.code, ErrorCode::Io | ErrorCode::NotFound)
            {
                post.change(job, |look| {
                    let tried = look.tried.entry(id.into()).or_default();
                    *tried = tried.saturating_add(1);
                });
            }
            // There is no such thing to give: waiting does not help.
            let its_own = error.code == ErrorCode::NotFound;
            if !its_own {
                post.failures = post.failures.saturating_add(1);
                let pause = PAUSE << post.failures.saturating_sub(1).min(12);
                post.paused_until = now + pause.min(LONGEST_PAUSE);
            }
            post.failed = Some(error.message.clone());
            post.busy = None;
            // A list that cannot be had at all is left for the next look.
            if its_own && mail.is_none() {
                post.done(job);
            } else {
                post.behind(job);
            }
            Ok(())
        });
        self.ctx.changed();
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
        inner.post.done(job);
        if inner.post.jobs.is_empty() {
            inner.post.busy = None;
        }
        inner.store.atomic(|store| checked(store, self))
    }

    fn find(&self, job: &Job) -> bool {
        self.busy(MoneyMailBusy::Finding);
        let wanted = |inner: &Inner| inner.post.finding();
        let Some(answer) = self.ask(json!({"ask": "senders"}), SEARCH_LIMIT, wanted) else {
            return true;
        };
        let Some(found) = self.understood::<Senders>(answer, job, None) else {
            return false;
        };
        let found = answers::senders(found);
        let _ = self.with(|inner| {
            inner.store.atomic(|store| {
                keep_senders(store, found)?;
                store.set_meta("mail_found", "1")
            })?;
            let then_fetch = inner.post.jobs.contains(&Job::Find { then_fetch: true });
            if then_fetch {
                inner.post.add(Job::All);
            }
            self.over(inner, job)
        });
        self.ctx.changed();
        true
    }

    fn look(&self, look: Look) -> bool {
        let job = Job::Look(look.clone());
        let address = look.address.as_str();
        let now = (self.setup.clock.now)();
        let next = self.with(|inner| {
            let data = &inner.store.data;
            let sender = data.senders.get(address);
            let Some(sender) = sender.filter(|s| s.state == MoneySenderState::On) else {
                self.over(inner, &job)?;
                return Ok(Next::Done);
            };
            // All of the mails are listed first, so that the whole count is known.
            if !look.listed
                && data.wanted.values().filter(|w| w.sender == address).count() < MOST_LISTED
            {
                let looked = data.looked.iter().filter(|l| l.1.sender == address);
                let wanted = data.wanted.values().filter(|w| w.sender == address);
                let mut skip: Vec<&String> =
                    looked.map(|l| l.0).chain(wanted.map(|w| &w.id)).collect();
                skip.sort();
                return Ok(Next::List(json!({"ask": "mails", "senders": [address],
                    "since": since(sender, now), "skip": skip})));
            }
            // One whose file failed goes behind those not tried, and after a few tries is
            // left for the next look.
            let tried = |id: &str| look.tried.get(id).copied().unwrap_or_default();
            let mail = data
                .wanted
                .values()
                .filter(|w| w.sender == address && tried(&w.id) < TRIES)
                .min_by_key(|w| (tried(&w.id), w.at, &w.id));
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
            sender.is_some_and(|s| s.state == MoneySenderState::On) && inner.post.looking(address)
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
                let Some(mails) = self.understood::<Mails>(answer, &job, None) else {
                    return false;
                };
                let (mails, passed, more) = answers::mails(mails, address);
                let now = (self.setup.clock.now)();
                let kept = self.with(|inner| {
                    let new = inner
                        .store
                        .atomic(|store| keep_mails(store, address, mails, passed, now))?;
                    // Nothing new, or nothing more: what is wanted now is all there is.
                    if !more || new == 0 {
                        inner.post.change(&job, |look| look.listed = true);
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
                self.fetch_file(&job, address, mail, &on)
            }
        }
    }

    /// Fetches the first file still wanted of one mail, and keeps it.
    fn fetch_file(
        &self,
        job: &Job,
        address: &str,
        mail: Wanted,
        on: &dyn Fn(&Inner) -> bool,
    ) -> bool {
        let Some(file) = mail.files.first().cloned() else {
            return false;
        };
        let input = json!({"ask": "file", "id": mail.id, "part": file.part, "senders": [address]});
        let Some(answer) = self.ask(input, ASK_LIMIT, on) else {
            return true;
        };
        let Some(handed) = self.understood::<Handed>(answer, job, Some(&mail.id)) else {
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
                    self.fail(&e, job, None);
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
        let now = (self.setup.clock.now)();
        let kept = self.with(|inner| {
            // Not where the sender went off, or a shorter time wants the mail no more.
            let data = &inner.store.data;
            let from = data.senders.get(address).map(|s| since(s, now));
            let still = data.wanted.get(&mail.id);
            if !on(inner) || still.zip(from).is_none_or(|(w, from)| w.at < from) {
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
            self.fail(&e, job, None);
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

/// Keeps what Mail listed; how many of them were not known before. A shorter time chosen
/// while they were listed leaves the older ones out.
fn keep_mails(
    store: &mut Store,
    address: &str,
    mails: Vec<answers::Mail>,
    passed: Vec<String>,
    now: i64,
) -> Result<usize, AppError> {
    let sender = store.data.senders.get(address);
    let Some(from) = sender.map(|s| since(s, now)) else {
        return Ok(0);
    };
    let known = |store: &Store, id: &str| {
        store.data.looked.contains_key(id) || store.data.wanted.contains_key(id)
    };
    let mut new = 0;
    for mail in mails {
        if known(store, &mail.id) || mail.at < from {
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
            })?;
        }
    }
    // Those that can never be offered are not read again.
    for id in passed {
        if !known(store, &id) {
            new += 1;
            store.put_looked(Looked {
                id,
                sender: address.into(),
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
