//! The thread that asks Mail: for senders, for their statement mails and for one file at a
//! time. No lock is held while Mail is asked, and what is still to do is in the database, so
//! that quitting at any moment loses and doubles nothing.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, Note};

use super::answers::{self, Handed, Mails, Senders};
use super::kept::{had, keep_mails, keep_newcomers, keep_senders, since};
use super::queue::{Job, Look, Post, Round, seconds};
use super::{FROM, OFFER};
use crate::intake;
use crate::model::{Sender, State, Wanted};
use crate::run::{Inner, Run};
use crate::store::Store;
use crate::types::{MoneyMailBusy, MoneyMailLast, MoneyReaderState, MoneySenderState};

const EVERY: i64 = 6 * 60 * 60;
/// A look for new senders starts this long before the last one.
const MARGIN: i64 = 24 * 60 * 60;
/// Where no time of a search is kept, how long before the last look it is taken to have been.
const UNKNOWN: i64 = 30 * MARGIN;
/// When senders were last looked for, in seconds.
const SOUGHT: &str = "mail_searched_at";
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

/// Keeps how far the round of looks has come, and how it went once none is left.
fn tally(run: &Run, inner: &mut Inner) -> Result<(), AppError> {
    let now = (run.setup.clock.now)();
    let waiting: Vec<String> = inner.post.waiting_looks().cloned().collect();
    if !waiting.is_empty() {
        let round = inner
            .post
            .round
            .get_or_insert_with(|| Round::new(run.now()));
        round.senders.extend(waiting);
    } else if !inner.post.jobs.contains(&Job::All)
        && let Some(round) = inner.post.round.take()
        // One of which every look failed says nothing, as `checked` then does not either.
        && round.over
    {
        let last = MoneyMailLast {
            seconds: round.worked(now),
            statements: round.statements,
        };
        log(
            run,
            &format!(
                "checked {} senders in {} s, {} new statements",
                round.senders.len(),
                last.seconds,
                last.statements
            ),
        );
        if let Ok(last) = serde_json::to_string(&last) {
            inner.store.set_meta("mail_last", &last)?;
        }
    }
    Ok(())
}

/// The file of step times in the module's folder, and how large it grows before it starts anew,
/// with the one before kept beside it.
const STEPS: &str = "mail-steps.log";
const STEPS_FULL: u64 = 128 * 1024;

/// How long the steps take, for the log. Durations and counts only: never an address, a subject
/// or a file's name. Kept in a file too: what a Mac app writes to its console is lost.
fn log(run: &Run, line: &str) {
    eprintln!("money mail: {line}");
    let path = run.dir.join(STEPS);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= STEPS_FULL) {
        let _ = fs::rename(&path, path.with_extension("log.1"));
    }
    // A time that cannot be kept stops nothing.
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {line}", run.now());
    }
}

/// Looks at the senders that are on and then, where all have been searched for once, for new
/// ones.
pub(super) fn look_for_news(inner: &mut Inner) -> Result<(), AppError> {
    inner.post.add(Job::All);
    if !inner.post.finding() && inner.store.meta("mail_found")?.is_some() {
        // Data from before new senders were looked for, or whose searches were all partial.
        if inner.store.meta(SOUGHT)?.is_none()
            && let Some(at) = inner.store.meta("mail_checked_at")?
            && let Ok(at) = at.parse::<i64>()
        {
            inner.store.set_meta(SOUGHT, &(at - UNKNOWN).to_string())?;
        }
        inner.post.add(Job::Newcomers);
    }
    Ok(())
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
        look_for_news(inner)?;
    }
    inner.post.begun = true;
    tally(run, inner)?;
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
            let now = (self.setup.clock.now)();
            let (ready, changed) = self
                .with(|inner| {
                    let changed = inner.post.unready != unready;
                    inner.post.unready.clone_from(&unready);
                    if unready.is_some() {
                        inner.post.busy = None;
                        inner.post.stall(now);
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
            Some(Job::Newcomers) => self.newcomers(),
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
                inner.post.look_again(address);
            }
            tally(self, inner)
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
        let step = match input["ask"].as_str() {
            Some("senders") if input["since"].is_null() => "finding senders",
            Some("senders") => "searching for new senders",
            Some("mails") => "listing a sender's mails",
            _ => "fetching a file",
        };
        let began = Instant::now();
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
                Ok(answer) => {
                    let how = match &answer {
                        Err(_) => ", failed".into(),
                        Ok(value) => ["senders", "mails"]
                            .iter()
                            .find_map(|k| Some(format!(", {} {k}", value[k].as_array()?.len())))
                            .unwrap_or_default(),
                    };
                    log(
                        self,
                        &format!("{step} took {} ms{how}", began.elapsed().as_millis()),
                    );
                    return Some(answer);
                }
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

    /// Asks for senders, and keeps since when, to say how long it has gone on.
    fn search(
        &self,
        input: Value,
        wanted: impl Fn(&Inner) -> bool,
    ) -> Option<Result<Value, AppError>> {
        let began = (self.now(), (self.setup.clock.now)());
        let _ = self.with(|inner| {
            inner.post.search = Some(began);
            Ok(())
        });
        let answer = self.ask(input, SEARCH_LIMIT, wanted);
        let _ = self.with(|inner| {
            inner.post.search = None;
            Ok(())
        });
        answer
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
            post.stall(now);
            // A list that cannot be had at all is left for the next look, and so is the search
            // for new senders, which would else keep that look from coming.
            if *job == Job::Newcomers || (its_own && mail.is_none()) {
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
        if let Job::Look(look) = job
            && let Some(began) = look.began
        {
            let sender = inner.store.data.senders.get(&look.address);
            log(
                self,
                &format!(
                    "a sender's look took {} s, {} new statements",
                    seconds(began, (self.setup.clock.now)()),
                    sender.map_or(0, |s| s.brought)
                ),
            );
        }
        if let Some(round) = &mut inner.post.round {
            round.over = true;
        }
        inner.post.done(job);
        tally(self, inner)?;
        if inner.post.jobs.is_empty() {
            inner.post.busy = None;
        }
        inner.store.atomic(|store| checked(store, self))
    }

    fn find(&self, job: &Job) -> bool {
        self.busy(MoneyMailBusy::Finding);
        let wanted = |inner: &Inner| inner.post.finding();
        let Some(answer) = self.search(json!({"ask": "senders"}), wanted) else {
            return true;
        };
        let Some(found) = self.understood::<Senders>(answer, job, None) else {
            return false;
        };
        let partial = found.partial;
        let found = answers::senders(found);
        let now = (self.setup.clock.now)();
        let _ = self.with(|inner| {
            inner.store.atomic(|store| {
                keep_senders(store, found)?;
                if !partial {
                    store.set_meta(SOUGHT, &now.to_string())?;
                }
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

    /// Looks for senders among the latest mails only.
    fn newcomers(&self) -> bool {
        self.busy(MoneyMailBusy::Newcomers);
        let job = Job::Newcomers;
        let now = (self.setup.clock.now)();
        let since = self.with(|inner| {
            let at: Option<i64> = inner.store.meta(SOUGHT)?.and_then(|a| a.parse().ok());
            Ok(at.map_or(0, |at| (at - MARGIN).max(0)))
        });
        let Ok(since) = since else {
            return false;
        };
        let wanted = |inner: &Inner| inner.post.waits_for_newcomers();
        let input = json!({"ask": "senders", "since": since});
        let Some(answer) = self.search(input, wanted) else {
            let _ = self.with(|inner| {
                inner.post.gave_way();
                Ok(())
            });
            return true;
        };
        let Some(found) = self.understood::<Senders>(answer, &job, None) else {
            return false;
        };
        let partial = found.partial;
        let found = answers::senders(found);
        let kept = self.with(|inner| {
            inner.store.atomic(|store| {
                keep_newcomers(store, found)?;
                if partial {
                    return Ok(());
                }
                store.set_meta(SOUGHT, &now.to_string())
            })?;
            inner.post.done(&job);
            if inner.post.jobs.is_empty() {
                inner.post.busy = None;
            }
            Ok(())
        });
        self.ctx.changed();
        kept.is_ok()
    }

    fn look(&self, look: Look) -> bool {
        let job = Job::Look(look.clone());
        let address = look.address.as_str();
        let now = (self.setup.clock.now)();
        let next = self.with(|inner| {
            inner.post.change(&job, |look| {
                look.began.get_or_insert(now);
            });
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
                inner.post.work(now);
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
            let failed = inner.reader.state == MoneyReaderState::Failed;
            if failed {
                inner.post.busy = None;
            }
            let waiting = data
                .statements
                .values()
                .filter(|s| s.state == State::Waiting && !inner.stuck.contains_key(&s.id))
                .count();
            if failed && waiting >= FEW {
                inner.post.stall(now);
            } else {
                inner.post.work(now);
            }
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
            inner
                .store
                .atomic(|store| {
                    let new = match &staged {
                        Some(whole) => intake::keep_fetched(self, store, name, whole)?,
                        None => false,
                    };
                    let day = staged.as_ref().and_then(|_| {
                        (self.setup.clock.local)(mail.at)
                            .get(..10)
                            .map(String::from)
                    });
                    had(store, address, &mail.id, new, day)?;
                    Ok(new)
                })
                .map(|new| {
                    if let Some(round) = inner.post.round.as_mut().filter(|_| new) {
                        round.statements = round.statements.saturating_add(1);
                    }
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
