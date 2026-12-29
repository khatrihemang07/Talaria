//! One job in full, and the one that runs: their attempts, page by page, from their events.

use std::collections::{BTreeMap, HashSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use talaria_core::AppError;

use crate::heard;
use crate::line::{self, Lines};
use crate::list;
use crate::messages;
use crate::posting;
use crate::profile::{self, Sensitive};
use crate::reading::{self, Reading};
use crate::resumes::{self, Made};
use crate::run::{Going, Run, going, squash};
use crate::store::{self, Ended, Event, Job, Page, Record};
use crate::twice;
use crate::types::{
    ApplyAnswer, ApplyAsks, ApplyAttempt, ApplyBusy, ApplyCost, ApplyCostOn, ApplyCosts,
    ApplyCostsInput, ApplyCostsPeriod, ApplyDoing, ApplyDoingKind, ApplyGave, ApplyHop, ApplyJob,
    ApplyLive, ApplyLivePicture, ApplyMessage, ApplyMoment, ApplyNoted, ApplyPage, ApplyPicture,
    ApplyPictureInput, ApplyPlace, ApplyPosting, ApplyResumeDrawing, ApplyState, ApplyStop,
};
use crate::views;

/// One event as something that happened, when it is one. `seconds` since the attempt began.
fn doing(run: &Run, at: i64, began: i64, event: &Event) -> Option<ApplyDoing> {
    let (kind, text, given) = match event {
        Event::Doing { kind, text, given } => (*kind, text.clone(), given.clone()),
        // A last click is told of once, by the click itself.
        Event::Step { text, .. } if text == store::MOVED || text == "Made the last click." => {
            return None;
        }
        Event::Step { text, trouble } => {
            let kind = if *trouble {
                ApplyDoingKind::Trouble
            } else {
                ApplyDoingKind::Read
            };
            (kind, text.clone(), Vec::new())
        }
        // The desk's own word for a click the session only reported is no button.
        Event::Click(label) if label != "unclear" => {
            let text = format!("Pressed “{}”", line::button(label));
            (ApplyDoingKind::Sent, text, Vec::new())
        }
        Event::NotSent(words) => {
            let text = format!("Nothing was sent: {words}");
            (ApplyDoingKind::Trouble, text, Vec::new())
        }
        _ => return None,
    };
    Some(ApplyDoing {
        at: run.local(at),
        seconds: u32::try_from((at - began).max(0)).unwrap_or(u32::MAX),
        text,
        kind,
        given,
    })
}

struct Shown {
    page: Page,
    at: i64,
    doing: Vec<ApplyDoing>,
    /// By what each question means.
    answers: Vec<(String, ApplyAnswer)>,
}

struct Attempt {
    at: i64,
    last: i64,
    ended: Option<Ended>,
    usd: Option<f64>,
    pages: Vec<Shown>,
    /// What happened before the first page was written down.
    early: Vec<ApplyDoing>,
}

impl Attempt {
    fn new(at: i64) -> Self {
        Self {
            at,
            last: at,
            ended: None,
            usd: None,
            pages: Vec::new(),
            early: Vec::new(),
        }
    }
}

/// A page of which only its arrival is known.
fn unread(number: u32, title: String, address: String) -> Page {
    Page {
        number,
        title,
        address,
        text: String::new(),
        picture: false,
        fields: 0,
        buttons: Vec::new(),
        sign_in: false,
    }
}

/// What a job's events tell, in the shape the job's page shows.
#[derive(Default)]
struct Story {
    attempts: Vec<Attempt>,
    timeline: Vec<ApplyMoment>,
    messages: Vec<ApplyMessage>,
}

impl Story {
    fn moment(&mut self, run: &Run, at: i64, text: impl Into<String>) {
        self.timeline.push(ApplyMoment {
            at: run.local(at),
            text: text.into(),
        });
    }

    /// A page of the latest attempt: a new one, or what was written down on one got to.
    fn page(&mut self, at: i64, page: Page) {
        let Some(last) = self.attempts.last_mut() else {
            return;
        };
        if let Some(shown) = last.pages.iter_mut().find(|p| p.page.number == page.number) {
            shown.page = page;
        } else {
            let early = std::mem::take(&mut last.early);
            last.pages.push(Shown {
                page,
                at,
                doing: early,
                answers: Vec::new(),
            });
        }
    }

    /// Puts an answer on the page that asked for it.
    fn answer(&mut self, meaning: String, answer: ApplyAnswer) {
        let number = answer.page;
        let found = self.attempts.iter().enumerate().rev().find_map(|(a, one)| {
            let page = one.pages.iter().rposition(|p| p.page.number == number)?;
            Some((a, page))
        });
        let Some((attempt, page)) = found else {
            return;
        };
        let answers = &mut self.attempts[attempt].pages[page].answers;
        match answers.iter_mut().find(|(k, _)| *k == meaning) {
            Some(old) => old.1 = answer,
            None => answers.push((meaning, answer)),
        }
    }

    fn of(run: &Run, job: &Job, events: Vec<(i64, i64, Event)>) -> Self {
        let mut story = Self::default();
        story.moment(run, job.added, "Added");
        let mut asked: Vec<String> = Vec::new();
        for (id, at, event) in events {
            if let Event::Attempt = event {
                let text = if story.attempts.is_empty() {
                    "Started"
                } else {
                    "Started again"
                };
                story.moment(run, at, text);
                story.attempts.push(Attempt::new(at));
                continue;
            }
            if let Event::Again { .. } = event {
                story.moment(run, at, "You asked to apply a second time");
                continue;
            }
            if let Event::Message { you, text, .. } = event {
                if you {
                    story.moment(run, at, format!("You said: {text}"));
                }
                story.messages.push(ApplyMessage {
                    at: run.local(at),
                    you,
                    text,
                    asks: None,
                });
                continue;
            }
            if let Some(last) = story.attempts.last_mut() {
                last.last = at;
                if let Some(one) = doing(run, at, last.at, &event) {
                    match last.pages.last_mut() {
                        Some(page) => page.doing.push(one),
                        None => last.early.push(one),
                    }
                }
            }
            match event {
                Event::Arrived {
                    number,
                    title,
                    address,
                } => story.page(at, unread(number, title, address)),
                Event::Page(page) => story.page(at, page),
                Event::Answer(a) => {
                    let meaning = profile::key(&a.question, &job.company);
                    if a.basis == crate::types::ApplyBasis::You
                        && let Some(n) = asked.iter().position(|k| *k == meaning)
                    {
                        asked.remove(n);
                        story.moment(run, at, format!("You answered: {}", a.question));
                    }
                    let answer = ApplyAnswer {
                        id: format!("a{id}"),
                        question: a.question,
                        value: a.value,
                        basis: a.basis,
                        reason: a.reason,
                        page: a.page,
                        consent: a.consent,
                    };
                    story.answer(meaning, answer);
                }
                Event::Asked(a) => {
                    let meaning = profile::key(&a.question, &job.company);
                    if !asked.contains(&meaning) {
                        asked.push(meaning);
                        story.moment(run, at, format!("Asked: {}", a.question));
                    }
                }
                Event::Ended(ended) => {
                    let text = match ended.state {
                        ApplyState::Applied => format!("Sent: {}", ended.line),
                        ApplyState::Queued | ApplyState::Running => {
                            format!("Queued again: {}", ended.line)
                        }
                        ApplyState::Ready | ApplyState::Stopped => {
                            format!("Stopped: {}", ended.line)
                        }
                    };
                    story.moment(run, at, text);
                    if let Some(last) = story.attempts.last_mut() {
                        last.ended = Some(ended);
                    }
                }
                Event::Spent(usd) | Event::Cost { usd, .. } => {
                    if let Some(last) = story.attempts.last_mut() {
                        last.usd = Some(last.usd.unwrap_or(0.0) + usd);
                    }
                }
                _ => {}
            }
        }
        story
    }
}

/// What a job's money went on, in the order of [`ApplyCostOn`].
fn costs_of(events: &[(i64, i64, Event)]) -> Vec<ApplyCost> {
    let mut costs: BTreeMap<ApplyCostOn, (f64, f64)> = BTreeMap::new();
    let mut attempts = 0;
    for (_, _, event) in events {
        let (on, usd) = match event {
            Event::Attempt => {
                attempts += 1;
                continue;
            }
            Event::Spent(usd) => (ApplyCostOn::Unsplit, *usd),
            Event::Cost { on, usd } => (*on, *usd),
            _ => continue,
        };
        let (all, again) = costs.entry(on).or_default();
        *all += usd;
        if attempts > 1 {
            *again += usd;
        }
    }
    costs
        .into_iter()
        .map(|(on, (usd, again))| ApplyCost { on, usd, again })
        .collect()
}

/// The attempts, newest first. One of an earlier version has no end written down: the latest
/// ended as the job stands, an earlier one with whatever it last said.
fn attempts(
    run: &Run,
    job: &Job,
    lines: &Lines,
    pictured: (&HashSet<u32>, &HashSet<u32>),
    attempts: Vec<Attempt>,
) -> Vec<ApplyAttempt> {
    let count = attempts.len();
    let mut shown: Vec<ApplyAttempt> = attempts
        .into_iter()
        .enumerate()
        .map(|(n, mut one)| {
            let latest = n + 1 == count;
            let since = |to: i64| u32::try_from((to - one.at).max(0)).unwrap_or(u32::MAX);
            let (state, stop, line, by_user, seconds): (_, Option<ApplyStop>, _, _, _) =
                match one.ended.take() {
                    Some(e) => (e.state, e.stop, e.line, e.by_user, e.seconds),
                    None if latest && job.state == ApplyState::Running => (
                        job.state,
                        None,
                        line::of(job, lines),
                        false,
                        list::running_for(job, lines),
                    ),
                    None if latest => (
                        job.state,
                        job.stop,
                        line::of(job, lines),
                        false,
                        since(one.last),
                    ),
                    None => {
                        let all = one.pages.iter().flat_map(|p| &p.doing).chain(&one.early);
                        let last = all
                            .clone()
                            .rfind(|d| d.kind == ApplyDoingKind::Trouble)
                            .or_else(|| all.last())
                            .map_or_else(|| "Ended without a result".into(), |d| d.text.clone());
                        (ApplyState::Stopped, None, last, false, since(one.last))
                    }
                };
            // An attempt that never got to a page still says what it did.
            if one.pages.is_empty() && !one.early.is_empty() {
                one.pages.push(Shown {
                    page: unread(0, "The posting".into(), job.link.clone()),
                    at: one.at,
                    doing: std::mem::take(&mut one.early),
                    answers: Vec::new(),
                });
            }
            ApplyAttempt {
                number: u32::try_from(n + 1).unwrap_or(u32::MAX),
                at: run.local(one.at),
                seconds,
                usd: one.usd,
                state,
                stop,
                line,
                by_user,
                pages: one
                    .pages
                    .into_iter()
                    .map(|p| ApplyPage {
                        number: p.page.number,
                        title: p.page.title,
                        site: posting::site(&p.page.address),
                        at: run.local(p.at),
                        before: pictured.0.contains(&p.page.number),
                        after: pictured.1.contains(&p.page.number),
                        doing: p.doing,
                        answers: p.answers.into_iter().map(|(_, a)| a).collect(),
                    })
                    .collect(),
            }
        })
        .collect();
    shown.reverse();
    shown
}

/// Each site the pages were on, once, in the order first seen.
fn route(record: &Record) -> Vec<ApplyHop> {
    let mut hops: Vec<ApplyHop> = Vec::new();
    for address in &record.visited {
        let site = posting::site(address);
        if !site.is_empty() && !hops.iter().any(|h| h.site == site) {
            hops.push(ApplyHop {
                site,
                address: address.clone(),
            });
        }
    }
    hops
}

/// What a job's row says, for a job whose posting was never read into its facts.
fn marked(job: &Job) -> Vec<ApplyNoted> {
    [("pay", &job.pay), ("experience", &job.experience)]
        .into_iter()
        .filter_map(|(name, value)| {
            Some(ApplyNoted {
                name: name.into(),
                value: value.clone()?,
                quote: None,
            })
        })
        .collect()
}

/// The number a confirmation gives the application, when it names one.
fn reference(confirmation: &str) -> Option<String> {
    let trim = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let words: Vec<&str> = confirmation.split_whitespace().collect();
    let named = |w: &str| {
        matches!(
            trim(w).to_lowercase().as_str(),
            "reference" | "ref" | "id" | "number" | "no"
        )
    };
    let code = |w: &str| {
        let w = trim(w);
        (w.len() >= 4
            && w.chars().any(|c| c.is_ascii_digit())
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_/".contains(c)))
        .then_some(w)
    };
    let after = words.iter().position(|w| named(w))?;
    words[after + 1..].iter().take(4).find_map(|w| code(w))
}

/// Whether an answer is one that matters when they call: pay, notice, start date or place.
fn told(question: &str) -> bool {
    let q = squash(question);
    profile::sensitive(question) == Some(Sensitive::Pay)
        || [
            "salary",
            "compensation",
            "notice",
            "start date",
            "when can you start",
            "earliest",
            "joining",
            "relocat",
            "location",
            "current city",
        ]
        .iter()
        .any(|word| q.contains(word))
}

/// Why the job goes with another resume than was wanted.
fn resume_why(job: &Job, going: Option<&Going>) -> Option<String> {
    match going? {
        Going::Made(made) if job.tailor && made.general => {
            let why = made.why.as_deref()?;
            Some(format!("Not tailored. {why}"))
        }
        Going::Made(_) => None,
        Going::Uploaded(_) => {
            let why = job.unmade.as_deref()?;
            Some(format!("Resume could not give one. {why}"))
        }
    }
}

#[allow(clippy::too_many_lines)] // One field after another.
pub(crate) fn job(run: &Run, id: &str) -> Result<ApplyJob, AppError> {
    let job = views::one(run, id)?;
    run.with(|db, memory| {
        let record = store::record(db, job.id, &job.company)?;
        let profile = store::profile(db)?;
        let jobs = store::jobs(db)?;
        let lines = list::lines(db, memory, &jobs)?;
        let open = views::groups(db)?
            .into_iter()
            .filter(|g| g.jobs.iter().any(|(j, _, _)| j.id == job.id))
            .map(|g| views::question(run, &lines, &profile, g))
            .collect();
        let company = job.company_key();
        let others: Vec<&Job> = jobs
            .iter()
            .filter(|j| j.id != job.id && !company.is_empty() && j.company_key() == company)
            .collect();
        let rivals = if job.stop == Some(ApplyStop::Pick) {
            others
                .iter()
                .filter(|j| j.stop == Some(ApplyStop::Pick))
                .map(|j| list::row(run, j, &lines))
                .collect()
        } else {
            Vec::new()
        };
        let going = going(&profile, &job);
        let made_name = |made: &Made| {
            if made.general {
                made.name.clone()
            } else {
                "Tailored for this job".into()
            }
        };
        // What was sent stays said, also once that resume is gone.
        let resume = match (&job.made, &going) {
            (_, Some(Going::Made(made))) => Some(made_name(made)),
            _ => job.sent_with.clone().or_else(|| {
                let id = job.resume.as_ref()?;
                let resume = profile.resumes.iter().find(|r| r.id == *id)?;
                Some(resume.name.clone())
            }),
        };
        let resume_file = resume.is_some() && going.as_ref().is_some_and(|g| g.file(run).exists());
        let resume_why = resume_why(&job, going.as_ref());
        let resume_drawing = drawn(run, going.as_ref()).is_some();
        let description = store::description(db, job.id)?;
        let reading = reading::kept(db, job.id)?.and_then(|k| k.reading);
        let events = store::events(db, job.id)?;
        // The question can still be answered only while nothing was said or done since: by
        // message, by the user's own hand or by what settled the job.
        let asks = twice::standing(&events, None) == Some(store::acts(db, job.id)?)
            && job.state != ApplyState::Running;
        let costs = costs_of(&events);
        let mut story = Story::of(run, &job, events);
        if asks && let Some(last) = story.messages.last_mut() {
            last.asks = Some(ApplyAsks::ApplyAgain);
        }
        let replies = heard::of(db, run, &job, &jobs, &lines)?;
        // The mail that answered "Did it go through?" is part of what happened.
        if let Some(at) = &replies.settled {
            let place = story.timeline.partition_point(|m| m.at <= *at);
            story.timeline.insert(
                place,
                ApplyMoment {
                    at: at.clone(),
                    text: "Their mail confirms it was sent".into(),
                },
            );
        }
        let before = store::pages_before(db, job.id)?;
        let after = store::pages_after(db, job.id)?;
        Ok(ApplyJob {
            row: list::row(run, &job, &lines),
            costs,
            link: job.link.clone(),
            added_at: run.local(job.added),
            applied_at: job.applied.map(|at| run.local(at)),
            review: job.review,
            resume,
            resume_why,
            resume_file,
            resume_drawing,
            rule: job.rule.clone(),
            confirmation: job.confirmation.clone(),
            reference: job.confirmation.as_deref().and_then(reference),
            route: route(&record),
            timeline: story.timeline,
            posting: reading.as_ref().map(Reading::shown).or_else(|| {
                (!description.is_empty()).then(|| ApplyPosting {
                    site: posting::site(&job.address),
                    original: description.clone(),
                    ..ApplyPosting::default()
                })
            }),
            facts: reading
                .as_ref()
                .map_or_else(|| marked(&job), |r| r.facts.clone()),
            watch: reading
                .as_ref()
                .map(|r| r.watch.clone())
                .unwrap_or_default(),
            fit: reading.as_ref().map(|r| r.fit.clone()).unwrap_or_default(),
            told: record
                .applying()
                .filter(|a| told(&a.question))
                .map(|a| ApplyGave {
                    question: a.question.clone(),
                    value: a.value.clone(),
                })
                .collect(),
            others: list::count(others.iter()),
            open,
            rivals,
            same: job.same_as.is_some(),
            page_open: job.page_open,
            attempts: attempts(run, &job, &lines, (&before, &after), story.attempts),
            messages: story.messages,
            reading: messages::reading(db, job.id)?,
            mails: replies.mails,
            probable: replies.probable,
            asking: replies.asking,
            follows: heard::follows(&run.ctx),
        })
    })
}

pub(crate) fn live(run: &Run) -> Result<ApplyLive, AppError> {
    run.with(|db, memory| {
        let jobs = store::jobs(db)?;
        let lines = list::lines(db, memory, &jobs)?;
        let running = jobs.iter().find(|j| j.state == ApplyState::Running);
        let ended = memory
            .live
            .ended
            .and_then(|id| jobs.iter().find(|j| j.id == id))
            .filter(|j| j.state != ApplyState::Running)
            .map(|j| list::row(run, j, &lines));
        let mut live = ApplyLive {
            job: running.map(|j| list::row(run, j, &lines)),
            seconds: 0,
            words: None,
            doing: Vec::new(),
            page: None,
            picture: 0,
            clicked: false,
            queued: list::count(jobs.iter().filter(|j| j.state == ApplyState::Queued)),
            paused: lines.paused,
            ended,
            usd: None,
            busy: None,
            resume_drawing: false,
        };
        let Some(job) = running else {
            return Ok(live);
        };
        let profile = store::profile(db)?;
        live.resume_drawing = drawn(run, going(&profile, job).as_ref()).is_some();
        live.seconds = list::running_for(job, &lines);
        live.words.clone_from(&memory.live.words);
        live.picture = memory.live.picture().0;
        live.clicked = job.sum.click.is_some();
        let events = store::events(db, job.id)?;
        let from = events
            .iter()
            .rposition(|(_, _, e)| matches!(e, Event::Attempt))
            .unwrap_or(0);
        let began = job.sum.attempt_at.unwrap_or(job.at);
        live.busy = Some(ApplyBusy {
            what: memory.live.busy,
            seconds: memory.live.quiet(),
        });
        live.usd = memory.live.usd;
        // The record numbers pages over every attempt; here they are counted within this one.
        let mut first = None;
        for (_, at, event) in &events[from..] {
            if let Event::Spent(usd) | Event::Cost { usd, .. } = event {
                live.usd = Some(live.usd.unwrap_or(0.0) + usd);
            }
            live.doing.extend(doing(run, *at, began, event));
            let at = match event {
                Event::Page(p) => Some((p.number, &p.title, &p.address)),
                Event::Arrived {
                    number,
                    title,
                    address,
                } => Some((*number, title, address)),
                _ => None,
            };
            if let Some((number, title, address)) = at {
                let first = *first.get_or_insert(number);
                live.page = Some(ApplyPlace {
                    number: number.saturating_sub(first) + 1,
                    title: title.clone(),
                    site: posting::site(address),
                });
            }
        }
        Ok(live)
    })
}

/// The drawing of the resume a job goes with, when Resume made it and drew it.
fn drawn(run: &Run, going: Option<&Going>) -> Option<std::path::PathBuf> {
    let Some(Going::Made(made)) = going else {
        return None;
    };
    Some(resumes::drawing(&run.ctx, made)).filter(|path| path.exists())
}

pub(crate) fn resume_drawing(run: &Run, id: &str) -> Result<ApplyResumeDrawing, AppError> {
    let job = views::one(run, id)?;
    let profile = run.db(store::profile)?;
    let svg = drawn(run, going(&profile, &job).as_ref())
        .and_then(|path| std::fs::read_to_string(path).ok())
        .ok_or_else(|| AppError::not_found("There is no picture of that resume."))?;
    Ok(ApplyResumeDrawing { svg })
}

pub(crate) fn live_picture(run: &Run) -> Result<ApplyLivePicture, AppError> {
    run.memory(|memory| {
        let (picture, data) = memory.live.picture();
        ApplyLivePicture {
            picture,
            data: data.map(|d| STANDARD.encode(d)),
        }
    })
}

pub(crate) fn picture(run: &Run, input: &ApplyPictureInput) -> Result<ApplyPicture, AppError> {
    let job = views::one(run, &input.id)?;
    let picture = run.db(|db| {
        if input.after {
            store::picture_after(db, job.id, input.page)
        } else {
            store::picture(db, job.id, input.page)
        }
    })?;
    let picture =
        picture.ok_or_else(|| AppError::not_found("There is no picture of that page."))?;
    Ok(ApplyPicture {
        data: STANDARD.encode(picture),
    })
}

pub(crate) fn costs(run: &Run, input: &ApplyCostsInput) -> Result<ApplyCosts, AppError> {
    let now = run.local(run.now());
    let month = |moment: &str| moment.get(..7).map(str::to_owned);
    let mut costs = ApplyCosts {
        sent: 0,
        sent_usd: 0.0,
        unsent: 0,
        unsent_usd: 0.0,
    };
    // The removed ones too: their money was spent.
    for job in run.db(store::all_jobs)? {
        let Some(usd) = job.sum.usd else {
            continue;
        };
        let of = month(&run.local(job.applied.unwrap_or(job.at)));
        if matches!(input.period, ApplyCostsPeriod::Month) && of != month(&now) {
            continue;
        }
        let (count, sum) = if job.applied.is_some() {
            (&mut costs.sent, &mut costs.sent_usd)
        } else {
            (&mut costs.unsent, &mut costs.unsent_usd)
        };
        *count += 1;
        *sum += usd;
    }
    Ok(costs)
}
