//! What is read besides the list and a job: the open questions, the profile and what Home shows.

use std::fs;

use rusqlite::Connection;
use talaria_core::{AppError, Figure, HomeContribution, ItemRef, Timed, WaitingItem};

use crate::actions::import_of;
use crate::heard;
use crate::line::{self, Lines};
use crate::list::{self, count};
use crate::logins::Vault;
use crate::profile::{self, Fact, Profile};
use crate::run::Run;
use crate::store::{self, Job, Record};
use crate::types::{
    ApplyFact, ApplyLogin, ApplyProfile, ApplyQuestion, ApplyQuestions, ApplyResume, ApplyScope,
    ApplyStage, ApplyState, ApplyStop, ApplyWaiting,
};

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

pub(crate) fn question(run: &Run, lines: &Lines, profile: &Profile, group: Group) -> ApplyQuestion {
    let now = (group.scope != ApplyScope::Job)
        .then(|| profile.find(&group.question, &group.company))
        .flatten()
        .map(|f| f.value.clone());
    let jobs = group
        .jobs
        .iter()
        .map(|(j, _, _)| list::row(run, j, lines))
        .collect();
    ApplyQuestion {
        id: group.id,
        question: group.question,
        options: group.options,
        many: group.many,
        suggested: group.suggested,
        scope: group.scope,
        now,
        jobs,
    }
}

pub(crate) fn questions(run: &Run) -> Result<ApplyQuestions, AppError> {
    run.with(|db, memory| {
        let profile = store::profile(db)?;
        let lines = list::lines(db, memory, &store::jobs(db)?)?;
        let questions = groups(db)?
            .into_iter()
            .map(|g| question(run, &lines, &profile, g))
            .collect();
        Ok(ApplyQuestions { questions })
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

/// The words on a waiting item's button: the same as in the table (`words.ts`).
fn action(stop: ApplyStop) -> &'static str {
    match stop {
        ApplyStop::Review => "Review",
        ApplyStop::Pick => "Choose",
        ApplyStop::Captcha => "Open page",
        ApplyStop::Code => "Get the code",
        ApplyStop::Unclear => "Check",
        ApplyStop::Stuck => "Tell it",
        _ => "Look",
    }
}

#[allow(clippy::too_many_lines)] // One kind of waiting after another.
pub(crate) fn home(run: &Run) -> Result<HomeContribution, AppError> {
    run.with(|db, memory| {
        let jobs = store::jobs(db)?;
        let lines = list::lines(db, memory, &jobs)?;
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
                        subtitle: format!(
                            "{} there",
                            counted(count(jobs.iter().filter(|j| there(j))))
                        ),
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
                    subtitle: line::of(job, &lines),
                    since: since(run, job.at),
                    action: action(stop).into(),
                    quick_act: None,
                },
            });
        }
        // Those their mails ask something of.
        for job in jobs
            .iter()
            .filter(|j| j.state == ApplyState::Applied && j.stage() == ApplyStage::NeedsYou)
        {
            let at = heard::since(job).unwrap_or(job.at);
            let asking = job.replies.asking.is_some();
            waiting.push(Timed {
                at: run.local(at),
                value: WaitingItem {
                    item: ItemRef::new("apply", &job.key()),
                    title: job.about(),
                    subtitle: heard::line(run, job).unwrap_or_else(|| line::of(job, &lines)),
                    since: since(run, at),
                    action: if asking { "Open" } else { "Check" }.into(),
                    quick_act: None,
                },
            });
        }
        let queued = count(
            jobs.iter()
                .filter(|j| matches!(j.state, ApplyState::Queued | ApplyState::Running)),
        );
        let week = list::applied_this_week(run, &jobs);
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
