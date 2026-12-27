//! What is read: the list, one job, the open questions, the profile and what Home shows.

use std::fs;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::Connection;
use talaria_core::{AppError, Figure, HomeContribution, ItemRef, Timed, WaitingItem};

use crate::actions::import_of;
use crate::logins::Vault;
use crate::posting;
use crate::profile::{self, Fact, Profile};
use crate::resumes::{self, Made};
use crate::run::{Going, Memory, Run, going, missing, why};
use crate::store::{self, Job, Record};
use crate::types::{
    ApplyAnswer, ApplyFact, ApplyFilter, ApplyJob, ApplyList, ApplyListInput, ApplyLogin,
    ApplyMissing, ApplyPage, ApplyPicture, ApplyPictureInput, ApplyProfile, ApplyQuestion,
    ApplyQuestions, ApplyResume, ApplyRow, ApplyScope, ApplyState, ApplyStep, ApplyStop,
    ApplyWaiting,
};

const PAGE: usize = 50;
pub(crate) const IMPORT: &str = "import.json";
const DAY: i64 = 86_400;

fn gone() -> AppError {
    AppError::not_found("That job is not here any more.")
}

/// The number an id stands for.
pub(crate) fn number(id: &str) -> Result<i64, AppError> {
    id.strip_prefix('j')
        .and_then(|n| n.parse().ok())
        .ok_or_else(gone)
}

pub(crate) fn one(run: &Run, id: &str) -> Result<Job, AppError> {
    let number = number(id)?;
    run.db(|db| store::job(db, number))?
        .filter(|j| !j.removed)
        .ok_or_else(gone)
}

fn row(run: &Run, db: &Connection, job: &Job) -> rusqlite::Result<ApplyRow> {
    let line = match (job.state, job.stop) {
        (ApplyState::Queued, _) => "Waiting its turn".into(),
        (ApplyState::Running, _) => store::last_step(db, job.id)?.unwrap_or_else(|| {
            if job.read {
                "Filling the form".into()
            } else {
                "Reading the posting".into()
            }
        }),
        (ApplyState::Applied, _) => "Applied".into(),
        (ApplyState::Stopped, _) if !job.why.is_empty() => job.why.clone(),
        (ApplyState::Stopped, Some(ApplyStop::Questions)) => {
            match store::record(db, job.id, &job.company)?.open.len() {
                1 => "1 question for you".into(),
                n => format!("{n} questions for you"),
            }
        }
        (ApplyState::Stopped, stop) => stop.map(why).unwrap_or_default().into(),
    };
    Ok(ApplyRow {
        id: job.key(),
        title: job.title.clone(),
        company: job.company.clone(),
        place: job.place.clone(),
        site: posting::site(&job.link),
        state: job.state,
        stop: job.stop,
        waits: job.waits(),
        line,
        at: run.local(job.at),
    })
}

fn rows<'a>(
    run: &Run,
    db: &Connection,
    jobs: impl IntoIterator<Item = &'a Job>,
) -> rusqlite::Result<Vec<ApplyRow>> {
    jobs.into_iter().map(|j| row(run, db, j)).collect()
}

/// The first day of this week, a Monday, as a local date.
fn monday(run: &Run) -> String {
    let now = run.now();
    let date = |at: i64| run.local(at).chars().take(10).collect::<String>();
    let today = date(now);
    let mut parts = today.split('-').map(|p| p.parse::<i64>().unwrap_or(0));
    let (y, m, d) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(1),
        parts.next().unwrap_or(1),
    );
    // Days from the civil date (Howard Hinnant); 1970-01-01 was a Thursday.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let day = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let since_1970 = era * 146_097 + day - 719_468;
    date(now - (since_1970 + 3).rem_euclid(7) * DAY)
}

fn this_week(run: &Run, jobs: &[Job]) -> u32 {
    let from = monday(run);
    count(jobs, |j| {
        j.applied
            .is_some_and(|at| run.local(at).as_str() >= from.as_str())
    })
}

fn count(jobs: &[Job], which: impl Fn(&Job) -> bool) -> u32 {
    u32::try_from(jobs.iter().filter(|j| which(j)).count()).unwrap_or(u32::MAX)
}

/// Running first, then what needs the user, then the queue, then the rest newest first.
fn order(job: &Job) -> (u8, i64) {
    match job.state {
        ApplyState::Running => (0, job.id),
        ApplyState::Stopped if job.waits() => (1, -job.at),
        ApplyState::Queued => (2, job.id),
        _ => (3, -job.at),
    }
}

/// An open question and the jobs that wait for it.
pub(crate) struct Group {
    pub id: String,
    pub question: String,
    pub options: Vec<String>,
    pub many: bool,
    pub suggested: Option<String>,
    pub scope: ApplyScope,
    pub company: String,
    meaning: (ApplyScope, String, i64, String),
    /// Each job, with its own wording and the page that asked.
    pub jobs: Vec<(Job, String, u32)>,
}

/// The open questions of the stopped jobs, each meaning once.
pub(crate) fn groups(db: &Connection) -> rusqlite::Result<Vec<Group>> {
    let mut groups: Vec<Group> = Vec::new();
    for job in store::jobs(db)? {
        if job.stop != Some(ApplyStop::Questions) || job.state != ApplyState::Stopped {
            continue;
        }
        let record: Record = store::record(db, job.id, &job.company)?;
        for (event, key, asked) in record.open {
            let scope = profile::scope(&asked.question, &job.company);
            let meaning = match scope {
                ApplyScope::Profile => (scope, String::new(), 0, key),
                ApplyScope::Company => (scope, job.company_key(), 0, key),
                ApplyScope::Job => (scope, String::new(), job.id, key),
            };
            let wording = (job.clone(), asked.question.clone(), asked.page);
            if let Some(group) = groups.iter_mut().find(|g| g.meaning == meaning) {
                group.jobs.push(wording);
            } else {
                groups.push(Group {
                    id: format!("q{event}"),
                    question: asked.question,
                    options: asked.options,
                    many: asked.many,
                    suggested: asked.suggested,
                    scope,
                    company: job.company.clone(),
                    meaning,
                    jobs: vec![wording],
                });
            }
        }
    }
    Ok(groups)
}

fn question(
    run: &Run,
    db: &Connection,
    profile: &Profile,
    group: Group,
) -> rusqlite::Result<ApplyQuestion> {
    let now = (group.scope != ApplyScope::Job)
        .then(|| profile.find(&group.question, &group.company))
        .flatten()
        .map(|f| f.value.clone());
    let jobs = rows(run, db, group.jobs.iter().map(|(j, _, _)| j))?;
    Ok(ApplyQuestion {
        id: group.id,
        question: group.question,
        options: group.options,
        many: group.many,
        suggested: group.suggested,
        scope: group.scope,
        now,
        jobs,
    })
}

pub(crate) fn questions(run: &Run) -> Result<ApplyQuestions, AppError> {
    run.db(|db| {
        let profile = store::profile(db)?;
        let questions = groups(db)?
            .into_iter()
            .map(|g| question(run, db, &profile, g))
            .collect::<rusqlite::Result<_>>()?;
        Ok(ApplyQuestions { questions })
    })
}

fn held(missing: ApplyMissing) -> &'static str {
    match missing {
        ApplyMissing::Profile => "Add your profile first.",
        ApplyMissing::Resume => "Add a resume first.",
        ApplyMissing::Import => "Check the imported profile first.",
        ApplyMissing::Browser => "ego-browser is not set up on this Mac.",
        ApplyMissing::Ai => "Claude is not set up as an AI connection.",
    }
}

pub(crate) fn list(run: &Run, input: ApplyListInput) -> Result<ApplyList, AppError> {
    let importing = run.ctx.data_dir().join(IMPORT).exists();
    let start: usize = input
        .before
        .as_deref()
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let linked = resumes::allowed(&run.ctx);
    let mut look = false;
    let list = run.with(|db, memory: &mut Memory| {
        // Just turned on: the queue looks whether Resume can.
        look = linked && memory.resume_ready.is_none();
        let tailoring = linked && memory.resume_ready == Some(true);
        let mut jobs = store::jobs(db)?;
        let paused = store::meta(db, "paused")?.is_some();
        let mut lacking = missing(db, memory, linked)?;
        let queued = count(&jobs, |j| j.state == ApplyState::Queued);
        let held = (!paused && queued > 0)
            .then(|| {
                let lack = lacking.first().copied().map(|l| held(l).to_string());
                lack.or_else(|| memory.hold.as_ref().map(|h| h.reason.clone()))
            })
            .flatten();
        if importing {
            lacking.push(ApplyMissing::Import);
        }
        let counts = (
            count(&jobs, Job::waits),
            count(&jobs, |j| j.state == ApplyState::Running),
            count(&jobs, |j| j.state == ApplyState::Applied),
            this_week(run, &jobs),
        );
        let questions = u32::try_from(groups(db)?.len()).unwrap_or(u32::MAX);
        jobs.retain(|j| match input.filter {
            ApplyFilter::All => true,
            ApplyFilter::NeedsYou => j.waits(),
            ApplyFilter::Queued => matches!(j.state, ApplyState::Queued | ApplyState::Running),
            ApplyFilter::Applied => j.state == ApplyState::Applied,
            ApplyFilter::Over => j.state == ApplyState::Stopped && !j.waits(),
        });
        jobs.sort_by_key(order);
        let next = (jobs.len() > start + PAGE).then(|| (start + PAGE).to_string());
        Ok(ApplyList {
            needs_you: counts.0,
            queued,
            running: counts.1,
            applied: counts.2,
            applied_this_week: counts.3,
            questions,
            paused,
            held,
            missing: lacking,
            tailoring,
            rows: rows(run, db, jobs.iter().skip(start).take(PAGE))?,
            next,
        })
    })?;
    if look {
        run.ring();
    }
    Ok(list)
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

pub(crate) fn job(run: &Run, id: &str) -> Result<ApplyJob, AppError> {
    let job = one(run, id)?;
    run.db(|db| {
        let record = store::record(db, job.id, &job.company)?;
        let profile = store::profile(db)?;
        let open = groups(db)?
            .into_iter()
            .filter(|g| g.jobs.iter().any(|(j, _, _)| j.id == job.id))
            .map(|g| question(run, db, &profile, g))
            .collect::<rusqlite::Result<_>>()?;
        let rivals = if job.stop == Some(ApplyStop::Pick) {
            let company = job.company_key();
            let others: Vec<Job> = store::jobs(db)?
                .into_iter()
                .filter(|j| {
                    j.id != job.id && j.stop == Some(ApplyStop::Pick) && j.company_key() == company
                })
                .collect();
            rows(run, db, &others)?
        } else {
            Vec::new()
        };
        let (consents, answers): (Vec<_>, Vec<_>) =
            record.answers.into_iter().partition(|(_, _, a)| a.consent);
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
        Ok(ApplyJob {
            row: row(run, db, &job)?,
            link: job.link.clone(),
            added_at: run.local(job.added),
            applied_at: job.applied.map(|at| run.local(at)),
            review: job.review,
            resume,
            resume_why,
            resume_file,
            rule: job.rule.clone(),
            confirmation: job.confirmation.clone(),
            description: store::description(db, job.id)?,
            answers: answers
                .into_iter()
                .map(|(event, _, a)| ApplyAnswer {
                    id: format!("a{event}"),
                    question: a.question,
                    value: a.value,
                    basis: a.basis,
                    reason: a.reason,
                    page: a.page,
                })
                .collect(),
            open,
            consents: consents.into_iter().map(|(_, _, a)| a.question).collect(),
            pages: record
                .pages
                .into_iter()
                .map(|(at, p)| ApplyPage {
                    number: p.number,
                    title: p.title,
                    site: posting::site(&p.address),
                    at: run.local(at),
                    picture: p.picture,
                })
                .collect(),
            steps: record
                .steps
                .into_iter()
                .map(|(at, text, trouble)| ApplyStep {
                    at: run.local(at),
                    text,
                    trouble,
                })
                .collect(),
            rivals,
            page_open: job.page_open,
        })
    })
}

pub(crate) fn picture(run: &Run, input: ApplyPictureInput) -> Result<ApplyPicture, AppError> {
    let job = one(run, &input.id)?;
    let picture = run.db(|db| store::picture(db, job.id, input.page))?;
    let picture =
        picture.ok_or_else(|| AppError::not_found("There is no picture of that page."))?;
    Ok(ApplyPicture {
        data: STANDARD.encode(picture),
    })
}

/// What a waiting import would bring. One that cannot be read brings nothing to show.
fn waiting_import(run: &Run) -> Option<ApplyWaiting> {
    let text = fs::read(run.ctx.data_dir().join(IMPORT)).ok()?;
    let import = import_of(&text).ok()?;
    let facts = import.facts.into_iter().enumerate();
    Some(ApplyWaiting {
        facts: facts
            .map(|(n, f)| {
                fact(Fact {
                    id: format!("i{n}"),
                    ..f
                })
            })
            .collect(),
        gaps: import.gaps,
        conflicts: import.conflicts,
        limits: import.limits,
        logins: u32::try_from(import.logins.len()).unwrap_or(u32::MAX),
        sign_up: import.sign_up.is_some(),
    })
}

fn fact(f: Fact) -> ApplyFact {
    ApplyFact {
        id: f.id,
        name: f.name,
        value: f.value,
        group: f.group,
        company: f.company,
        wordings: f.wordings,
    }
}

pub(crate) fn profile(run: &Run) -> Result<ApplyProfile, AppError> {
    let profile = run.db(store::profile)?;
    let Vault { sheet, .. } = run.sheet()?;
    Ok(ApplyProfile {
        facts: profile.facts.into_iter().map(fact).collect(),
        gaps: profile.gaps,
        conflicts: profile.conflicts,
        waiting: waiting_import(run),
        limits: profile.limits,
        resumes: profile
            .resumes
            .into_iter()
            .map(|r| ApplyResume {
                id: r.id,
                name: r.name,
                about: r.about,
                usual: r.usual,
            })
            .collect(),
        sign_up: sheet.sign_up.is_some(),
        logins: sheet
            .logins
            .into_iter()
            .map(|l| ApplyLogin {
                id: l.id,
                site: l.site,
                company: l.company,
                username: l.username,
                google: l.google,
            })
            .collect(),
    })
}

fn counted(jobs: u32) -> String {
    format!("{jobs} job{}", if jobs == 1 { "" } else { "s" })
}

/// How long something has waited, in a few characters.
fn since(run: &Run, at: i64) -> String {
    let passed = (run.now() - at).max(0);
    if passed < 3600 {
        format!("{} min", passed / 60)
    } else if passed < DAY {
        format!("{} h", passed / 3600)
    } else {
        format!("{} d", passed / DAY)
    }
}

fn action(stop: ApplyStop) -> &'static str {
    match stop {
        ApplyStop::Review => "Review",
        ApplyStop::Pick => "Pick",
        ApplyStop::Captcha | ApplyStop::Code => "Open",
        _ => "Look",
    }
}

pub(crate) fn home(run: &Run) -> Result<HomeContribution, AppError> {
    run.db(|db| {
        let jobs = store::jobs(db)?;
        let mut waiting = Vec::new();
        let questions = groups(db)?;
        let mut asking: Vec<&Job> = Vec::new();
        for (job, _, _) in questions.iter().flat_map(|g| &g.jobs) {
            if !asking.iter().any(|j| j.id == job.id) {
                asking.push(job);
            }
        }
        if let Some(at) = asking.iter().map(|j| j.at).min() {
            let count =
                |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
            waiting.push(Timed {
                at: run.local(at),
                value: WaitingItem {
                    item: ItemRef::new("apply", "questions"),
                    title: format!("Answer {}", count(questions.len(), "question")),
                    subtitle: format!("For {}", count(asking.len(), "job")),
                    since: since(run, at),
                    action: "Answer".into(),
                    quick_act: None,
                },
            });
        }
        let mut picking: Vec<String> = Vec::new();
        for job in jobs.iter().filter(|j| j.waits()) {
            let Some(stop) = job.stop.filter(|s| *s != ApplyStop::Questions) else {
                continue;
            };
            // One decision for all the jobs at a company.
            if stop == ApplyStop::Pick {
                let company = job.company_key();
                if picking.contains(&company) {
                    continue;
                }
                let there = |j: &Job| {
                    j.waits() && j.stop == Some(ApplyStop::Pick) && j.company_key() == company
                };
                waiting.push(Timed {
                    at: run.local(job.at),
                    value: WaitingItem {
                        item: ItemRef::new("apply", &job.key()),
                        title: format!("Pick jobs at {}", job.company),
                        subtitle: format!("{} there", counted(count(&jobs, there))),
                        since: since(run, job.at),
                        action: action(stop).into(),
                        quick_act: None,
                    },
                });
                picking.push(company);
                continue;
            }
            waiting.push(Timed {
                at: run.local(job.at),
                value: WaitingItem {
                    item: ItemRef::new("apply", &job.key()),
                    title: job.about(),
                    subtitle: row(run, db, job)?.line,
                    since: since(run, job.at),
                    action: action(stop).into(),
                    quick_act: None,
                },
            });
        }
        let queued = count(&jobs, |j| {
            matches!(j.state, ApplyState::Queued | ApplyState::Running)
        });
        let week = this_week(run, &jobs);
        let figures = vec![Figure {
            value: week.to_string(),
            unit: "applied this week".into(),
            detail: (queued > 0).then(|| format!("{queued} in the queue")),
            bar: None,
            link: None,
        }];
        Ok(HomeContribution {
            waiting,
            figures,
            ..HomeContribution::default()
        })
    })
}
