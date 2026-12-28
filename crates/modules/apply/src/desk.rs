//! The rules of one attempt: what may be answered, clicked and sent, and what is written down.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use talaria_core::AppError;

use crate::claims;
use crate::codeline;
use crate::guard::{self, Click};
use crate::messages;
use crate::posting;
use crate::profile::{self, Profile, Sensitive};
use crate::proof;
use crate::reach::{
    Arrival, Brief, Claim, Desk, Doing, Gate, Login, Posting, Proposed, Ruling, Seen,
};
use crate::run::{self, Memory, Run, squash};
use crate::store::{self, Answer, Asked, Event, Job, Page, Record};
use crate::theirs;
use crate::types::{ApplyBasis, ApplyBusyWith, ApplyCostOn, ApplyDoingKind, ApplyGave, ApplyStop};

/// The longest step or reason kept.
const LINE: usize = 300;

#[derive(Default)]
struct Session {
    /// Questions the profile was quoted for once.
    reminded: HashSet<String>,
    /// After a first `stuck`: what was done since. Read again, looked, tried another way.
    stuck: Option<[bool; 3]>,
    /// A picture of the page was looked at.
    looked: bool,
    /// A claim that the posting is closed, which nothing says, was turned back.
    doubted_closed: bool,
    /// The last page that was written down when this session's last click was made.
    clicked: Option<u32>,
    /// Why Mail could not be asked for a code.
    no_code: Option<String>,
    /// What AI has cost so far, to be written down when the attempt's work is over.
    usd: Option<f64>,
    /// It was written down.
    settled: bool,
    /// Values that were not accepted and may still stand in the form, by meaning.
    wrong: Vec<(String, String)>,
}

pub(crate) struct SessionDesk {
    run: Arc<Run>,
    job: i64,
    session: u32,
    resume: String,
    stretched: Vec<String>,
    state: Mutex<Session>,
}

const GONE: &str = "This session is over. Stop.";
pub(crate) const SAID: &str = "Nothing was done: the user has said something about this job. \
                               Read it, then do this again.";
pub(crate) const WRITTEN: &str = "The user has just written. Wait (sleep 5), then run this again.";
const STILL: &str = "Talaria is still reading the company's version of the posting. Wait (sleep \
                     15), then run the same command again.";
/// How long a last click waits for that in one go.
const PATIENCE: Duration = Duration::from_mins(1);
pub(crate) const UNSAFE: &str = "Nothing was typed: a password is only typed on an https page.";

impl SessionDesk {
    pub fn new(run: Arc<Run>, job: i64, session: u32, brief: &Brief) -> Self {
        Self {
            run,
            job,
            session,
            resume: brief.resume_text.clone(),
            stretched: brief.stretched.clone(),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, Session> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn on<T>(
        &self,
        work: impl FnOnce(&Connection, &mut Memory, &mut Job) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, AppError> {
        self.run.on_job(self.job, self.session, work)
    }

    /// Every password that is saved, none of which is ever written down.
    fn passwords(&self) -> Vec<String> {
        self.run
            .sheet()
            .map(|vault| {
                let sheet = vault.sheet;
                sheet
                    .logins
                    .into_iter()
                    .filter_map(|l| l.password)
                    .chain(sheet.sign_up.map(|s| s.password))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Before what may be a last click: waits for the employer's version, which may rule the
    /// job out. `false` when it is still being read after a while.
    fn version_read(&self, label: &str, last: bool) -> Result<bool, AppError> {
        let under_way = |m: &mut Memory| m.readings.iter().any(|(id, _)| *id == self.job);
        let reading = || matches!(self.run.memory(under_way), Ok(true));
        if !reading() {
            return Ok(true);
        }
        let sends = self.on(|db, _, job| {
            let record = store::record(db, job.id, &job.company)?;
            Ok(last || guard::last_label(label, record.attempt_answered, record.answered() > 0))
        })?;
        if sends != Some(true) {
            return Ok(true);
        }
        let from = Instant::now();
        while reading() {
            if from.elapsed() > PATIENCE {
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(50));
        }
        Ok(true)
    }

    fn done(&self, stuck: usize) {
        if let Some(done) = &mut self.state().stuck {
            done[stuck] = true;
        }
    }
}

/// Everything one proposed answer is judged against.
struct Judged<'a> {
    job: &'a Job,
    profile: &'a mut Profile,
    record: &'a Record,
    resume: &'a str,
    stretched: &'a [String],
    description: &'a str,
}

/// What becomes of one proposed answer.
enum Verdict {
    Keep(String, ApplyBasis, Option<String>),
    /// The user's own answer stands; the agent is told to use it.
    Theirs(String),
    /// Not accepted. A required field stays open; the note tells the agent what to do.
    Not {
        note: Option<String>,
        suggested: Option<String>,
    },
}

fn refuse(note: impl Into<String>) -> Verdict {
    Verdict::Not {
        note: Some(note.into()),
        suggested: None,
    }
}

fn offered(value: &str, options: &[String], many: bool) -> bool {
    let is = |v: &str| options.iter().any(|o| squash(o) == squash(v));
    options.is_empty() || is(value) || many && value.lines().all(|v| v.trim().is_empty() || is(v))
}

/// Several choices are kept one per line, however the agent separated them.
fn lined(value: &str, options: &[String], many: bool) -> String {
    let is = |v: &str| options.iter().any(|o| squash(o) == squash(v));
    let apart: Vec<&str> = value
        .split(['\n', ';', ','])
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .collect();
    // An option may itself hold a comma.
    if many && !value.contains('\n') && !is(value) && apart.iter().all(|v| is(v)) {
        apart.join("\n")
    } else {
        value.into()
    }
}

/// A sensitive answer is given only when the profile, or what the user said, settles it. A form may
/// word its question in any way, so facts of the same kind count, not only one with the same name.
fn settles(judged: &Judged, kind: Sensitive, proposed: &Proposed, value: &str) -> bool {
    let said = value.len() > 1
        && judged
            .job
            .told
            .iter()
            .any(|t| squash(t).contains(&squash(value)));
    let from_profile = matches!(
        proposed.basis,
        ApplyBasis::Stated | ApplyBasis::WorkedOut | ApplyBasis::You
    );
    if said || !from_profile {
        return said;
    }
    if judged
        .profile
        .find(&proposed.question, &judged.job.company)
        .is_some()
    {
        return true;
    }
    let ours = posting::company_key(&judged.job.company);
    let facts: Vec<_> = judged
        .profile
        .facts
        .iter()
        .filter(|f| {
            f.company
                .as_deref()
                .is_none_or(|c| posting::company_key(c) == ours)
        })
        .filter(|f| {
            std::iter::once(&f.name)
                .chain(&f.wordings)
                .any(|w| profile::sensitive(w) == Some(kind))
        })
        .collect();
    // Figures and numbers that are said to be stated must be there to read.
    let shown = |digits: &str| {
        facts.iter().any(|f| {
            let held: String = f.value.chars().filter(char::is_ascii_digit).collect();
            held.contains(digits)
        })
    };
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    match (kind, proposed.basis) {
        _ if facts.is_empty() => false,
        (Sensitive::Pay, ApplyBasis::WorkedOut) => true,
        (Sensitive::Pay | Sensitive::Identity, _) => digits.is_empty() || shown(&digits),
        _ => true,
    }
}

/// Whether the profile, or what the user said, states an answer about a stretched skill. The
/// resume does not: it lists skills the user has not used.
fn states_skill(judged: &Judged, skill: &str, proposed: &Proposed, value: &str) -> bool {
    let said = judged
        .job
        .told
        .iter()
        .any(|t| claims::names(t, skill) && squash(t).contains(&squash(value)));
    let from_profile = matches!(
        proposed.basis,
        ApplyBasis::Stated | ApplyBasis::WorkedOut | ApplyBasis::You
    );
    if said || !from_profile {
        return said;
    }
    let company = &judged.job.company;
    let ours = posting::company_key(company);
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    let about_it = judged
        .profile
        .facts
        .iter()
        .filter(|f| {
            f.company
                .as_deref()
                .is_none_or(|c| posting::company_key(c) == ours)
        })
        .filter(|f| claims::names(&f.name, skill) || claims::names(&f.value, skill));
    // A figure must be there to read in the fact that is said to state it.
    judged
        .profile
        .find(&proposed.question, company)
        .into_iter()
        .chain(about_it)
        .any(|f| {
            let held: String = f.value.chars().filter(char::is_ascii_digit).collect();
            digits.is_empty() || held.contains(&digits)
        })
}

/// An answer that claims a stretched skill and rests on nothing that states it is not given.
fn never_used(judged: &Judged, proposed: &Proposed, value: &str) -> Option<Verdict> {
    let question = &proposed.question;
    let skill = claims::claimed(question, value, judged.stretched)
        .into_iter()
        .find(|skill| !states_skill(judged, skill, proposed, value))?;
    let note = if proposed.required {
        format!(
            "\"{question}\": the user has not used {skill}, so only they can answer this; it is \
             asked of them. In a long answer, do not say {skill} was used."
        )
    } else {
        format!("Leave \"{question}\" blank: the user has not used {skill}.")
    };
    Some(Verdict::Not {
        note: Some(note),
        suggested: None,
    })
}

/// What an accepted answer rests on, whatever the agent said, and why.
fn rests_on(
    judged: &Judged,
    proposed: &Proposed,
    value: &str,
    fact: Option<&str>,
) -> (ApplyBasis, Option<String>) {
    let company = &judged.job.company;
    let reason = proposed.reason.clone();
    let from = |name: &str| format!("From \"{name}\" in your profile");
    let held = |text: &str| squash(text).contains(&squash(value));
    match (proposed.basis, fact) {
        (ApplyBasis::Stated | ApplyBasis::You, Some(_)) => (ApplyBasis::Stated, None),
        (ApplyBasis::Stated, None) if held(&judged.profile.lines(company)) => {
            (ApplyBasis::Stated, None)
        }
        (ApplyBasis::Stated, None) if held(judged.resume) => {
            (ApplyBasis::Supported, Some("Your resume says so".into()))
        }
        (ApplyBasis::You, None) if !judged.job.told.is_empty() => (
            ApplyBasis::WorkedOut,
            Some("From what you said about this job".into()),
        ),
        (ApplyBasis::WorkedOut, fact) => (ApplyBasis::WorkedOut, reason.or_else(|| fact.map(from))),
        (_, Some(name)) => (ApplyBasis::WorkedOut, reason.or_else(|| Some(from(name)))),
        (ApplyBasis::Supported, None) => (
            ApplyBasis::Supported,
            reason.or_else(|| Some("Your resume supports it".into())),
        ),
        _ => (
            ApplyBasis::Default,
            reason.or_else(|| Some("A sensible default".into())),
        ),
    }
}

fn judge(judged: &mut Judged, proposed: &Proposed, reminded: &mut HashSet<String>) -> Verdict {
    let question = &proposed.question;
    let company = &judged.job.company;
    let meaning = profile::key(question, company);
    let value = proposed
        .value
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(|v| lined(v, &proposed.options, proposed.many));
    let value = value.as_deref();
    if let Some((_, _, own)) = judged.record.answers.iter().find(|(_, k, a)| {
        *k == meaning
            && a.basis == ApplyBasis::You
            && offered(&a.value, &proposed.options, proposed.many)
    }) {
        return match value {
            Some(v) if squash(v) == squash(&own.value) => {
                Verdict::Keep(own.value.clone(), ApplyBasis::You, None)
            }
            _ => Verdict::Theirs(format!(
                "The user answered \"{question}\": {}. Use exactly that.",
                own.value
            )),
        };
    }
    if let Some(value) = value
        && declines(value)
    {
        let why = Some("Declines to say".into());
        return Verdict::Keep(value.into(), ApplyBasis::Default, why);
    }
    let fact = judged
        .profile
        .find(question, company)
        .map(|f| (f.name.clone(), f.value.clone()));
    // Filled again as before: what it rests on, and why, stay as they were.
    if let Some(value) = value
        && let Some((_, _, before)) = judged
            .record
            .answers
            .iter()
            .find(|(_, k, a)| *k == meaning && !a.consent && squash(&a.value) == squash(value))
        && offered(value, &proposed.options, proposed.many)
    {
        return Verdict::Keep(value.into(), before.basis, before.reason.clone());
    }
    let Some(value) = value else {
        if let Some((name, said)) = &fact
            && reminded.insert(meaning)
        {
            return refuse(format!(
                "The profile says {name}: {said}. Answer \"{question}\" from it."
            ));
        }
        return Verdict::Not {
            note: proposed.required.then(|| {
                format!("\"{question}\" is asked of the user. Go on with the other fields.")
            }),
            suggested: None,
        };
    };
    if let Some(kind) = profile::sensitive(question)
        && !settles(judged, kind, proposed, value)
    {
        return Verdict::Not {
            note: Some(if proposed.required {
                format!("\"{question}\" is never guessed: it is asked of the user.")
            } else {
                format!("Leave \"{question}\" blank: the profile does not settle it.")
            }),
            suggested: Some(value.into()),
        };
    }
    if let Some(refused) = never_used(judged, proposed, value) {
        return refused;
    }
    if !offered(value, &proposed.options, proposed.many) {
        return refuse(format!(
            "\"{question}\" takes one of: {}.",
            proposed.options.join(", ")
        ));
    }
    if proposed.options.is_empty() && value.split_whitespace().count() >= claims::ESSAY_WORDS {
        let sources = format!(
            "{}\n{}\n{}",
            judged.profile.lines(company),
            judged.resume,
            judged.job.told.join("\n")
        );
        let posting = format!("{company}\n{}\n{}", judged.job.title, judged.description);
        let claims = claims::unsupported(value, &sources, &posting);
        if !claims.is_empty() {
            return refuse(format!(
                "\"{question}\": {} is not in the profile, resume or posting. Write it again \
                 without.",
                claims.join(", ")
            ));
        }
    }
    let name = fact.map(|(name, _)| name);
    let (basis, reason) = rests_on(judged, proposed, value, name.as_deref());
    Verdict::Keep(value.into(), basis, reason)
}

/// Whether an answer only says that it will not say: always allowed, whatever it rests on.
fn declines(value: &str) -> bool {
    let value = squash(&value.replace(['’', '\''], "").replace('-', " "));
    // A long answer that holds such words says more than that.
    let short = value.split(' ').count() <= 14;
    short
        && [
            "prefer not to",
            "do not wish to",
            "dont wish to",
            "i dont wish",
            "do not want to answer",
            "dont want to answer",
            "decline to",
            "choose not to",
            "rather not say",
        ]
        .iter()
        .any(|p| value.contains(p))
}

/// Whether two values are one, written another way: case, spacing and punctuation aside, and the
/// order of several choices.
fn same_value(a: &str, b: &str) -> bool {
    let plain = |value: &str| {
        let mut lines: Vec<String> = value
            .lines()
            .map(|line| {
                let chars: Vec<char> = line.to_lowercase().chars().collect();
                let digit = |i: Option<usize>| {
                    i.and_then(|i| chars.get(i))
                        .is_some_and(char::is_ascii_digit)
                };
                chars
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| {
                        c.is_alphanumeric()
                            // A decimal point changes a number.
                            || **c == '.' && digit(i.checked_sub(1)) && digit(Some(i + 1))
                    })
                    .map(|(_, c)| *c)
                    .collect()
            })
            .filter(|line: &String| !line.is_empty())
            .collect();
        lines.sort_unstable();
        lines
    };
    plain(a) == plain(b)
}

/// What is kept out of a line about this job: the passwords and every answer.
fn secrets(record: &Record, passwords: &[String]) -> Vec<String> {
    let answers = record
        .answers
        .iter()
        .filter(|(_, _, a)| !a.consent)
        .flat_map(|(_, _, a)| a.value.lines().map(str::to_string));
    passwords.iter().cloned().chain(answers).collect()
}

/// A box for something that is never shown: a password or a code that proves who the user is.
pub(crate) fn secret_box(question: &str) -> bool {
    let question = squash(question);
    [
        "password",
        "passcode",
        "one-time",
        "one time",
        "verification code",
        "security code",
        "enter code",
        "enter the code",
        "digit code",
        "sign-in code",
        "login code",
    ]
    .iter()
    .any(|word| question.contains(word))
        || question.trim_end_matches([':', '*', ' ']) == "code"
        || question
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "otp")
}

/// Takes what must not be kept out of a line: answers and passwords.
fn scrubbed(text: &str, secrets: &[String]) -> String {
    let mut text = text.replace(['\n', '\r'], " ");
    for secret in secrets.iter().filter(|s| s.chars().count() > 3) {
        text = text.replace(secret.as_str(), "[hidden]");
    }
    text.chars().take(LINE).collect()
}

/// The answers of one call, taken one at a time against one record.
struct Answering<'a> {
    db: &'a Connection,
    job: &'a Job,
    page: u32,
    now: i64,
    resume: &'a str,
    stretched: &'a [String],
    description: &'a str,
    profile: &'a mut Profile,
    record: &'a mut Record,
    reminded: &'a mut HashSet<String>,
    wrong: &'a mut Vec<(String, String)>,
    notes: &'a mut Vec<String>,
}

impl Answering<'_> {
    fn keep(&mut self, event: Event) -> rusqlite::Result<()> {
        let id = store::add(self.db, self.job.id, self.now, &event)?;
        self.record.take(id, self.now, event, &self.job.company);
        Ok(())
    }

    fn answer(&self, question: &str, value: String, basis: ApplyBasis) -> Answer {
        Answer {
            page: self.page,
            question: question.into(),
            value,
            basis,
            reason: None,
            consent: false,
        }
    }

    /// Takes one answer. `true` when it is not what the job had before.
    fn one(&mut self, one: &Proposed) -> rusqlite::Result<bool> {
        let company = self.job.company.clone();
        let meaning = profile::key(&one.question, &company);
        if one.consent {
            if one.required {
                let ticked = Answer {
                    reason: Some("The form requires it".into()),
                    consent: true,
                    ..self.answer(&one.question, "Ticked".into(), ApplyBasis::Default)
                };
                self.keep(Event::Answer(ticked))?;
            } else {
                self.notes
                    .push(format!("Leave \"{}\" unticked.", one.question));
            }
            return Ok(false);
        }
        self.wrong.retain(|(k, _)| *k != meaning);
        let seen = self
            .record
            .answers
            .iter()
            .find(|(_, k, a)| *k == meaning && !a.consent)
            .map(|(_, _, a)| a.value.clone());
        let mut judged = Judged {
            job: self.job,
            profile: &mut *self.profile,
            record: self.record,
            resume: self.resume,
            stretched: self.stretched,
            description: self.description,
        };
        let verdict = judge(&mut judged, one, self.reminded);
        let blank = one.value.as_deref().is_none_or(|v| v.trim().is_empty());
        match verdict {
            Verdict::Keep(value, basis, reason) => {
                let changed = seen.is_none_or(|s| !same_value(&s, &value));
                let kept = Answer {
                    reason,
                    ..self.answer(&one.question, value, basis)
                };
                self.keep(Event::Answer(kept))?;
                Ok(changed)
            }
            Verdict::Theirs(note) => {
                self.wrong.push((meaning, note.clone()));
                self.notes.push(note);
                Ok(false)
            }
            Verdict::Not { note, suggested } => {
                if !blank && let Some(note) = &note {
                    self.wrong.push((meaning.clone(), note.clone()));
                }
                self.notes.extend(note);
                if one.required {
                    let asked = Asked {
                        page: self.page,
                        question: one.question.clone(),
                        options: one.options.clone(),
                        many: one.many,
                        suggested,
                    };
                    self.keep(Event::Asked(asked))?;
                    gap(self.profile, &one.question, &company);
                } else if self.record.open.iter().any(|(_, k, _)| *k == meaning) {
                    self.keep(Event::Settled(one.question.clone()))?;
                }
                Ok(!blank || seen.is_some())
            }
        }
    }
}

/// The end of an attempt, as the desk rules on the claim.
struct Ending<'a> {
    db: &'a Connection,
    /// The agent's words about why, without passwords and answers.
    said: String,
    memory: &'a mut Memory,
    job: &'a mut Job,
    record: Record,
    now: i64,
    local: &'a dyn Fn(i64) -> String,
}

impl Ending<'_> {
    fn stop(&mut self, kind: ApplyStop) -> rusqlite::Result<Ruling> {
        run::stopped_by_itself(self.db, self.memory, self.job, kind, self.now)?;
        Ok(Ruling::Over)
    }

    /// Says on the job's row what the agent said, or where it was, unless a stop of another
    /// kind came of it.
    fn saying(&mut self, kind: ApplyStop, line: String) -> rusqlite::Result<()> {
        if self.job.stop == Some(kind) && self.job.why.is_empty() {
            self.job.why = line;
            store::save(self.db, self.job)?;
        }
        Ok(())
    }

    /// Stops for a check only the user can do, saying what it asks and where.
    fn check(&mut self) -> rusqlite::Result<Ruling> {
        let ruling = self.stop(ApplyStop::Captcha)?;
        if !self.said.trim().is_empty() {
            let at = self.record.pages.last();
            let at = at.map_or("the posting", |(_, p)| &p.title);
            let line = format!("A check at “{at}”: {}", self.said);
            self.saying(ApplyStop::Captcha, line)?;
        }
        Ok(ruling)
    }

    fn page(&self) -> &str {
        self.record.pages.last().map_or("", |(_, p)| &p.text)
    }

    /// Stops, with the session's reason as the job's line.
    fn gave_up(&mut self, kind: ApplyStop) -> rusqlite::Result<Ruling> {
        let ruling = self.stop(kind)?;
        if !self.said.trim().is_empty() {
            let line = self.said.clone();
            self.saying(kind, line)?;
        }
        Ok(ruling)
    }

    /// Keeps why the session held it to be closed, among what was tried. Only of a claim that
    /// was accepted.
    fn tried(&mut self, why: &str) -> rusqlite::Result<()> {
        let text = scrubbed(why, &[]);
        if !text.trim().is_empty() {
            let step = Event::Step {
                text,
                trouble: false,
            };
            self.memory.live.showed();
            store::add(self.db, self.job.id, self.now, &step)?;
        }
        Ok(())
    }

    /// A claim that the posting is closed. It stands when a page of this attempt, or the posting
    /// as read, says so. One that nothing says is turned back once, then kept as what it is.
    fn closed(
        &mut self,
        why: &str,
        posting: &str,
        session: &mut Session,
    ) -> rusqlite::Result<Ruling> {
        // Once a last click counts it is the page it led to that says why, or nothing does.
        if self.record.clicked {
            self.tried(why)?;
            return self.gave_up(ApplyStop::Closed);
        }
        let pages = self.record.pages[self.record.attempt_pages..].iter().rev();
        let sentence = pages
            .map(|(_, p)| p.text.as_str())
            .chain([posting])
            .find_map(guard::closed_sentence)
            .map(|s| format!("“{s}”"));
        let Some(sentence) = sentence else {
            if std::mem::replace(&mut session.doubted_closed, true) {
                self.tried(why)?;
                return self.gave_up(ApplyStop::NoWay);
            }
            return Ok(Ruling::NotYet(
                "No page of this attempt and nothing in the posting says it is closed. If a \
                 sentence does, look at that page and call stop closed again; else call stop \
                 no_way \"<what is missing>\"."
                    .into(),
            ));
        };
        self.tried(why)?;
        let ruling = self.stop(ApplyStop::Closed)?;
        self.job.why = sentence;
        store::save(self.db, self.job)?;
        Ok(ruling)
    }

    /// Ends the attempt as applied, with these words.
    fn sent(&mut self, words: &str) -> rusqlite::Result<Ruling> {
        run::applied(self.db, self.memory, self.job, words.trim(), self.now)?;
        Ok(Ruling::Over)
    }

    fn applied(&mut self, words: &str) -> rusqlite::Result<Ruling> {
        let said = squash(words);
        let said = said.trim_end_matches(['.', '!']);
        let new = self.record.new_confirmations();
        if let Some(sentence) = proof::after_the_click(self.job, &self.record) {
            // The session's words, if they are those of a page; else the page's own.
            let theirs = !said.is_empty()
                && new
                    .iter()
                    .any(|s| s.contains(said) || said.contains(s.as_str()));
            return self.sent(if theirs { words } else { &sentence });
        }
        let quoted = !said.is_empty()
            && squash(self.page()).contains(said)
            && guard::confirmed(words)
            && new
                .iter()
                .any(|s| s.contains(said) || said.contains(s.as_str()));
        if !quoted {
            return Ok(Ruling::NotYet(
                "Read the page again and quote, word for word, a sentence on it that says the \
                 application went through and was not there before it was sent."
                    .into(),
            ));
        }
        self.sent(words)
    }

    fn unclear(&mut self) -> rusqlite::Result<Ruling> {
        if let Some(sentence) = proof::after_the_click(self.job, &self.record) {
            return self.sent(&sentence);
        }
        if !self.record.new_confirmations().is_empty() {
            return Ok(Ruling::NotYet(
                "The page says it went through: call done applied with those words.".into(),
            ));
        }
        // Whatever sent it, it is not sent again.
        if !self.record.clicked {
            let event = Event::Click("unclear".into());
            store::add(self.db, self.job.id, self.now, &event)?;
        }
        self.stop(ApplyStop::Unclear)
    }

    fn claim(
        &mut self,
        kind: ApplyStop,
        why: &str,
        description: &str,
        session: &mut Session,
    ) -> rusqlite::Result<Ruling> {
        use ApplyStop as S;
        let not_yet = |text: &str| Ok(Ruling::NotYet(text.into()));
        // Whatever the session would stop for, the site has already taken it.
        if let Some(sentence) = proof::after_the_click(self.job, &self.record) {
            return self.sent(&sentence);
        }
        match kind {
            S::Unclear => self.unclear(),
            S::Questions | S::Review if self.record.clicked => not_yet(
                "A last click was made. If it sent nothing, say so first with talaria-apply \
                 not-sent \"<the error or the next step, as the page words it>\", then stop; else \
                 say how it ended.",
            ),
            S::Questions if self.record.open.is_empty() => {
                not_yet("Nothing is open for the user. Go on.")
            }
            S::Review if !self.job.review || self.job.approved => {
                not_yet("The user does not want to see this first. Send it.")
            }
            S::Review if !self.record.open.is_empty() => {
                not_yet("Questions are open: call stop questions.")
            }
            S::Review if self.record.answered() == 0 => {
                not_yet("No question was answered: fill the form first.")
            }
            S::Pick | S::NotApplying => not_yet("Only the user decides that. Go on."),
            S::CompanyLimit => {
                run::company_limit(self.db, self.memory, self.job, self.now)?;
                Ok(Ruling::Over)
            }
            S::NotEligible => {
                let said = squash(why);
                let quoted = !said.is_empty()
                    && (squash(self.page()).contains(&said) || squash(description).contains(&said));
                if self.job.anyway {
                    not_yet("The user wants to apply anyway. Go on.")
                } else if quoted {
                    self.job.rule = Some(why.trim().into());
                    self.job.rule_ours = false;
                    self.job.limit = None;
                    self.stop(kind)
                } else {
                    not_yet("Quote, word for word, the sentence on the page that rules it out.")
                }
            }
            S::Stuck => {
                if session.stuck != Some([true; 3]) {
                    session.stuck.get_or_insert([false; 3]);
                    return not_yet(
                        "Not yet. Read the page again, look at a picture of it, and try another \
                         way. Then call stop stuck.",
                    );
                }
                run::stuck(self.db, self.memory, self.job, &self.said, self.now)?;
                Ok(Ruling::Over)
            }
            S::Captcha if !session.looked => {
                not_yet("Look at a picture first: only a challenge that is on the screen counts.")
            }
            S::Code => {
                let ruling = self.stop(kind)?;
                // What to do about Mail comes before who the code went to.
                let line = session.no_code.clone().or_else(|| {
                    let (at, page) = self.record.pages.last()?;
                    let local = (self.local)(*at);
                    codeline::line(&page.text, local.get(11..16).unwrap_or_default())
                });
                if let Some(line) = line {
                    self.saying(kind, line)?;
                }
                Ok(ruling)
            }
            S::Trouble => {
                let why = if self.said.trim().is_empty() {
                    "Something outside the job got in the way".into()
                } else {
                    self.said.clone()
                };
                run::fault(self.db, self.memory, self.job, &why, self.now)?;
                Ok(Ruling::Over)
            }
            S::Closed => self.closed(why, description, session),
            S::Captcha => self.check(),
            S::NoWay if !session.looked => {
                not_yet("Look at a picture first: only what is on the screen counts.")
            }
            S::NoWay => self.gave_up(kind),
            S::Questions | S::Review | S::AlreadyApplied => self.stop(kind),
        }
    }
}

impl Desk for SessionDesk {
    fn arrived(&self, page: Arrival) -> Result<Gate, AppError> {
        let now = self.run.moment(self.job);
        let gate = self.on(|db, memory, job| {
            let record = store::record(db, job.id, &job.company)?;
            // The same page, looked at again, keeps its first picture.
            let last = record.pages[record.attempt_pages..].last().map(|(_, p)| p);
            let again = !page.moved
                && (record
                    .arrived
                    .as_ref()
                    .is_some_and(|(_, a)| *a == page.address)
                    || record.arrived.is_none()
                        && last
                            .is_some_and(|p| p.address == page.address && p.title == page.title));
            if !page.picture.is_empty() {
                memory.live.show(&page.picture);
            }
            if again {
                return Ok(Gate::Go);
            }
            memory.live.showed();
            let number = record.newest + 1;
            let title: String = page.title.chars().take(LINE).collect();
            if let Some((left, after)) = memory.live.turn_to(number) {
                store::keep_picture_after(db, job.id, left, &after)?;
            }
            if !page.picture.is_empty() {
                store::save_picture(db, job.id, number, &page.picture)?;
            }
            let event = Event::Arrived {
                number,
                title,
                address: page.address.clone(),
            };
            store::add(db, job.id, now, &event)?;
            // After a last click there is nothing left to hold back.
            if !record.clicked
                && let Some(why) = theirs::reached(db, memory, job, &page.address, now)?
            {
                return Ok(Gate::Refused(why));
            }
            Ok(Gate::Go)
        })?;
        self.run.changed();
        Ok(gate.unwrap_or_else(|| Gate::Refused(GONE.into())))
    }

    fn wants_version(&self, address: &str) -> bool {
        let wanted = self.on(|db, memory, job| {
            let under_way = memory.readings.iter().any(|(id, _)| *id == job.id);
            let wanted = !under_way && theirs::wanted(db, job, address)?;
            if wanted {
                memory.readings.insert((job.id, self.session));
            }
            Ok(wanted)
        });
        matches!(wanted, Ok(Some(true)))
    }

    fn no_version(&self) {
        let _ = self
            .run
            .memory(|m| m.readings.remove(&(self.job, self.session)));
    }

    fn version_failed(&self) {
        let _ = self.run.with(|db, memory| {
            memory.readings.remove(&(self.job, self.session));
            theirs::asked(db, self.job)
        });
    }

    fn version(&self, posting: Posting) {
        let now = self.run.moment(self.job);
        // Also once the attempt is over: only a job that is gone or tried anew has no use for it.
        let _ = self.run.with(|db, memory| {
            // Under the lock that keeps what it says, so that no click slips between.
            memory.readings.remove(&(self.job, self.session));
            // Of this attempt or an earlier one, it says the same of the job.
            let job = store::job(db, self.job)?;
            match job.filter(|j| !j.removed) {
                Some(mut job) => theirs::keep(db, memory, &mut job, &posting, now),
                None => Ok(()),
            }
        });
        self.run.flush();
        self.run.changed();
    }

    fn seen(&self, page: Seen) -> Result<u32, AppError> {
        let now = self.run.moment(self.job);
        let number = self.on(|db, memory, job| {
            let record = store::record(db, job.id, &job.company)?;
            // The same page again is the one written down, unless a click came between or the
            // session got to it anew. An attempt writes its own pages down.
            let here = record.pages[record.attempt_pages..].last().map(|(_, p)| p);
            let got_to = record
                .arrived
                .as_ref()
                .filter(|(_, address)| *address == page.address)
                .map(|(number, _)| *number);
            let same = here.filter(|p| {
                got_to.is_none()
                    && p.text == page.text
                    && p.address == page.address
                    && p.sign_in == page.sign_in
                    && !(record.clicked && record.unread_since_click())
                    && (p.picture || page.picture.is_empty())
            });
            let number = got_to
                .or_else(|| same.map(|p| p.number))
                .unwrap_or(record.newest + 1);
            if let Some((left, after)) = memory.live.turn_to(number) {
                store::keep_picture_after(db, job.id, left, &after)?;
            }
            let picture = !page.picture.is_empty();
            if picture {
                // A page that was pictured before, also under an earlier number, has been
                // filled since.
                let filled = record.arrivals.contains(&number)
                    || same.is_none()
                        && here.is_some_and(|p| p.address == page.address && p.title == page.title);
                if filled {
                    store::save_picture_after(db, job.id, number, &page.picture)?;
                    memory.live.filled();
                } else {
                    store::save_picture(db, job.id, number, &page.picture)?;
                }
                memory.live.show(&page.picture);
            }
            if same.is_none() {
                let event = Event::Page(Page {
                    number,
                    title: page.title,
                    address: page.address,
                    text: page.text,
                    picture,
                    fields: page.fields,
                    buttons: page.buttons,
                    sign_in: page.sign_in,
                });
                store::add(db, job.id, now, &event)?;
            }
            Ok(number)
        })?;
        self.done(0);
        self.run.changed();
        number.ok_or_else(|| AppError::validation(GONE))
    }

    fn answer(&self, page: u32, proposed: Vec<Proposed>) -> Result<Vec<String>, AppError> {
        let now = self.run.moment(self.job);
        let mut session = self.state();
        let Session {
            reminded, wrong, ..
        } = &mut *session;
        let notes = self.on(|db, memory, job| {
            let mut profile = store::profile(db)?;
            let description = store::description(db, job.id)?;
            let mut record = store::record(db, job.id, &job.company)?;
            let mut notes = Vec::new();
            let mut changed = false;
            let mut answering = Answering {
                db,
                job,
                page,
                now,
                resume: &self.resume,
                stretched: &self.stretched,
                description: &description,
                profile: &mut profile,
                record: &mut record,
                reminded,
                wrong,
                notes: &mut notes,
            };
            for one in &proposed {
                changed |= answering.one(one)?;
            }
            store::save_profile(db, &profile)?;
            // What was approved is what was seen: anything else is looked at again.
            if job.approved && changed {
                job.approved = false;
                let kind = if record.open.is_empty() {
                    ApplyStop::Review
                } else {
                    ApplyStop::Questions
                };
                run::stopped_by_itself(db, memory, job, kind, now)?;
                notes.push(
                    "These are not the answers the user approved, so nothing is sent: the job \
                     waits to be looked at again. End the session."
                        .into(),
                );
            }
            Ok(notes)
        })?;
        drop(session);
        self.done(2);
        self.run.changed();
        notes.ok_or_else(|| AppError::validation(GONE))
    }

    fn click(&self, page: u32, label: &str, last: bool) -> Result<Gate, AppError> {
        if !self.version_read(label, last)? {
            return Ok(Gate::Refused(STILL.into()));
        }
        let now = self.run.moment(self.job);
        let wrong: Vec<String> = self.state().wrong.iter().map(|(_, n)| n.clone()).collect();
        let gate = self.on(|db, memory, job| {
            let record = store::record(db, job.id, &job.company)?;
            let last =
                last || guard::last_label(label, record.attempt_answered, record.answered() > 0);
            let decision = guard::decide(Click {
                open: !record.open.is_empty(),
                last,
                clicked: record.clicked,
                answered: record.answered(),
                review: job.review,
                approved: job.approved,
            });
            if let Err(refusal) = decision {
                return Ok((Gate::Refused(refusal.text().into()), false));
            }
            if !wrong.is_empty() {
                let why = format!(
                    "The form may hold values that were not accepted:\n- {}\nPut each right in the \
                     form, or clear it, and give the answer again (null for one left blank).",
                    wrong.join("\n- ")
                );
                return Ok((Gate::Refused(why), false));
            }
            // Once more, under the lock: another job may have been sent since this one got
            // where it is.
            if last && let Some(other) = theirs::twin(db, job)? {
                let why = theirs::stop_as(db, memory, job, &other, now)?;
                return Ok((Gate::Refused(why), false));
            }
            // Nothing is sent over words of the user's that the session has not had.
            // Nor over a message that is not read yet: it may say not to.
            if last && messages::reading(db, job.id)? {
                return Ok((Gate::Refused(WRITTEN.into()), false));
            }
            if last && messages::pending(db, job.id, job.attempt)? {
                return Ok((Gate::Refused(SAID.into()), false));
            }
            // Written down, and on disk, before the click is made.
            if last {
                memory.live.showed();
                store::add(db, job.id, now, &Event::Click(label.into()))?;
            }
            Ok((Gate::Go, last))
        })?;
        if last_made(gate.as_ref()) {
            self.state().clicked = Some(page);
        }
        self.done(2);
        Ok(gate.map_or_else(|| Gate::Refused(GONE.into()), |(gate, _)| gate))
    }

    fn not_sent(&self, words: &str) -> Result<Gate, AppError> {
        let Some(clicked) = self.state().clicked else {
            return Ok(Gate::Refused("No last click was made.".into()));
        };
        let now = self.run.moment(self.job);
        let gate = self.on(|db, memory, job| {
            let record = store::record(db, job.id, &job.company)?;
            let said = squash(words);
            let shows = |(_, p): &(i64, Page)| {
                p.number > clicked
                    && said.split_whitespace().count() > 1
                    && squash(&p.text).contains(&said)
                    // Something must say that nothing was sent, or be left to send.
                    && (guard::error_near(&p.text, words)
                        || p.fields > 0 && p.buttons.iter().any(|b| guard::goes_on(b))
                        || guard::last_look(&p.buttons))
            };
            if proof::after_the_click(job, &record).is_some()
                || !record.new_confirmations().is_empty()
                || !record.pages.last().is_some_and(shows)
            {
                return Ok(Gate::Refused(
                    "The page does not show that. Read it, and quote word for word the error or \
                     the next step it asks for. If it shows neither, call done unclear."
                        .into(),
                ));
            }
            let words = words.trim().chars().take(LINE).collect();
            memory.live.showed();
            store::add(db, job.id, now, &Event::NotSent(words))?;
            Ok(Gate::Go)
        })?;
        if gate == Some(Gate::Go) {
            self.state().clicked = None;
        }
        Ok(gate.unwrap_or_else(|| Gate::Refused(GONE.into())))
    }

    fn unmade(&self) -> Result<(), AppError> {
        if self.state().clicked.is_none() {
            return Ok(());
        }
        let now = self.run.moment(self.job);
        self.on(|db, memory, job| {
            memory.live.showed();
            let event = Event::NotSent("The button did not click".into());
            store::add(db, job.id, now, &event).map(drop)
        })?;
        self.state().clicked = None;
        Ok(())
    }

    fn confirmed(&self) -> Option<String> {
        let found = self.on(|db, _, job| {
            let record = store::record(db, job.id, &job.company)?;
            Ok(proof::after_the_click(job, &record))
        });
        found.ok().flatten().flatten()
    }

    fn end(&self, claim: Claim) -> Result<Ruling, AppError> {
        let now = self.run.moment(self.job);
        let passwords = self.passwords();
        let mut session = self.state();
        let ruling = self.on(|db, memory, job| {
            let description = store::description(db, job.id)?;
            let record = store::record(db, job.id, &job.company)?;
            let said = match &claim {
                Claim::Stopped(_, why) if !why.trim().is_empty() => {
                    scrubbed(why, &secrets(&record, &passwords))
                }
                _ => String::new(),
            };
            let mut ending = Ending {
                db,
                said,
                memory,
                job,
                record,
                now,
                local: &|at| self.run.local(at),
            };
            match &claim {
                Claim::Applied(words) => ending.applied(words),
                Claim::Unclear(_) => ending.unclear(),
                Claim::Stopped(kind, why) => ending.claim(*kind, why, &description, &mut session),
            }
        })?;
        drop(session);
        self.run.changed();
        Ok(ruling.unwrap_or(Ruling::Over))
    }

    fn no_code(&self, line: Option<&str>) {
        self.state().no_code = line.map(str::to_owned);
    }

    fn looked(&self) {
        self.state().looked = true;
        self.done(1);
    }

    fn step(&self, text: &str, trouble: bool) {
        let now = self.run.moment(self.job);
        let passwords = self.passwords();
        let _ = self.on(|db, memory, job| {
            let record = store::record(db, job.id, &job.company)?;
            let text = scrubbed(text, &secrets(&record, &passwords));
            // The list leaves these two out.
            if text != store::MOVED && text != "Made the last click." {
                memory.live.showed();
            }
            store::add(db, job.id, now, &Event::Step { text, trouble }).map(drop)
        });
        self.run.changed();
    }

    fn doing(&self, what: Doing) {
        let now = self.run.moment(self.job);
        let passwords = self.passwords();
        // A picture of a page that shows a password is not held on to.
        let holds = |text: &str| {
            passwords
                .iter()
                .any(|p| p.chars().count() > 3 && text.contains(p.as_str()))
        };
        let shows = holds(&what.text)
            || what
                .given
                .iter()
                .any(|g| holds(&g.question) || holds(&g.value));
        let _ = self.on(|db, memory, job| {
            if let Some(picture) = what.picture.as_ref().filter(|p| !shows && !p.is_empty()) {
                memory.live.acted(picture.clone());
            }
            // Answers stay: what was put in is what this is about.
            let text = scrubbed(&what.text, &passwords);
            if text.is_empty() {
                return Ok(());
            }
            memory.live.showed();
            let given = what
                .given
                .iter()
                .filter(|g| !secret_box(&g.question))
                .map(|g| ApplyGave {
                    question: scrubbed(&g.question, &passwords),
                    value: scrubbed(&g.value, &passwords),
                })
                .collect();
            if what.kind == ApplyDoingKind::Words {
                memory.live.words = Some(text.clone());
            }
            let event = Event::Doing {
                kind: what.kind,
                text,
                given,
            };
            store::add(db, job.id, now, &event).map(drop)
        });
        self.run.changed();
    }

    fn words(&self) -> Vec<String> {
        let given = self.on(|db, _, job| messages::deliver(db, job));
        given.ok().flatten().unwrap_or_default()
    }

    fn reply(&self, text: &str) {
        let now = self.run.moment(self.job);
        let passwords = self.passwords();
        let text = scrubbed(text, &passwords);
        let _ = self.on(|db, _, job| messages::answer(db, job.id, now, &text, None));
        self.run.changed();
    }

    fn spending(&self, usd: Option<f64>) {
        {
            // Held until the view has it too, in the order `end` takes the two locks: a settle
            // in between would leave the figure written down and still shown beside it.
            let mut session = self.state();
            if session.settled {
                return;
            }
            session.usd = usd;
            let _ = self.run.memory(|m| {
                if m.live.is_of(self.job, self.session) {
                    m.live.usd = usd;
                }
            });
        }
        self.run.changed();
    }

    /// However the attempt ended: also when the user stopped it or the job was stopped meanwhile.
    fn settle(&self) {
        let usd = {
            let mut session = self.state();
            session.settled = true;
            session.usd.take()
        };
        let Some(usd) = usd else {
            return;
        };
        let now = self.run.moment(self.job);
        let _ = self.run.with(|db, memory| {
            let job = store::job(db, self.job)?;
            if job.is_some_and(|j| j.attempt == self.session) {
                let on = ApplyCostOn::Filling;
                store::add(db, self.job, now, &Event::Cost { on, usd })?;
                // Written and no longer running: the live view must not count it twice.
                if memory.live.is_of(self.job, self.session) {
                    memory.live.usd = None;
                }
            }
            Ok(())
        });
        self.run.changed();
    }

    fn busy(&self, what: ApplyBusyWith) {
        let changed = self.run.memory(|m| {
            m.live.is_of(self.job, self.session)
                && std::mem::replace(&mut m.live.busy, what) != what
        });
        if matches!(changed, Ok(true)) {
            self.run.changed();
        }
    }

    fn login(&self, address: &str) -> Option<Login> {
        if !posting::secure(address) {
            return None;
        }
        let company = self.on(|_, _, job| Ok(job.company.clone())).ok()??;
        let host = posting::account_site(address);
        let vault = self.run.sheet().ok()?;
        vault.find(&host, &company).map(|l| Login {
            username: l.username.clone(),
            password: (!l.google).then(|| l.password.clone()).flatten(),
        })
    }

    fn signed_in_google(&self, address: &str) -> Result<(), AppError> {
        let host = posting::account_site(address);
        if !posting::secure(address) || posting::google(address) {
            return Err(AppError::validation(
                "That is no site to save a sign-in for.",
            ));
        }
        let company = self
            .on(|_, _, job| Ok(job.company.clone()))?
            .ok_or_else(|| AppError::validation(GONE))?;
        self.run.vault(|vault| {
            vault.google_login(&host, &company);
            Ok(())
        })
    }

    fn new_login(&self, address: &str, length: usize, google: bool) -> Result<Login, AppError> {
        if !posting::secure(address) {
            return Err(AppError::validation(UNSAFE));
        }
        let company = self
            .on(|_, _, job| Ok(job.company.clone()))?
            .ok_or_else(|| AppError::validation(GONE))?;
        let host = posting::account_site(address);
        // Kept before it is used.
        self.run.vault(|vault| {
            let login = vault
                .new_login(&host, &company, length, google)
                .map_err(AppError::validation)?;
            Ok(Login {
                username: login.username,
                password: (!login.google).then_some(login.password).flatten(),
            })
        })
    }
}

/// A last click was allowed, and so made.
fn last_made(gate: Option<&(Gate, bool)>) -> bool {
    matches!(gate, Some((Gate::Go, true)))
}

/// Notes what a real form asks for and the profile does not say.
fn gap(profile: &mut Profile, question: &str, company: &str) {
    let meaning = profile::key(question, company);
    let known = profile.find(question, company).is_some()
        || profile
            .gaps
            .iter()
            .any(|g| profile::key(g, company) == meaning);
    if !known && profile::scope(question, company) == crate::types::ApplyScope::Profile {
        profile.gaps.push(question.into());
    }
}
