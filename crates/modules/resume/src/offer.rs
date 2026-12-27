//! The offer `resume`: a PDF for a job, tailored when it can be, else the general one that fits.
//! See docs/modules/resume.md, and ADR 0008.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note, OfferWork, Offered};

use crate::check;
use crate::make;
use crate::model::{Page, Role, Strike};
use crate::run::Run;
use crate::sheet;
use crate::types::ResumePageState;
use crate::views::missing_work;

pub(crate) const OFFER: &str = "resume";
/// A little under the ten minutes the asker waits.
const LIMIT: Duration = Duration::from_secs(585);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    job: String,
    company: String,
    title: String,
    posting: String,
    tailor: bool,
}

pub(crate) fn ready(run: &Run) -> Result<(), AppError> {
    match run.db(missing_work)? {
        Some(why) => Err(AppError::new(ErrorCode::Prerequisite, why)),
        None => Ok(()),
    }
}

pub(crate) fn offer(run: &Arc<Run>, to: &str, input: Value) -> Result<OfferWork, AppError> {
    ready(run)?;
    let asked: Asked = talaria_core::api::read(input)?;
    let (run, to) = (run.clone(), to.to_string());
    Ok(Box::new(move || work(&run, &to, &asked)))
}

/// Waits for a page being made to be done.
fn finished(run: &Run, id: &str) -> Result<Page, AppError> {
    run.wait(LIMIT, |db| {
        Ok(Some(db.get::<Page>(id)?).filter(|p| p.state != ResumePageState::Making))
    })
}

/// Stores a page as being made and starts on it.
fn begin(run: &Arc<Run>, mut page: Page) -> Result<String, AppError> {
    make::queue(&mut page);
    run.db(|db| db.put(&page))?;
    make::start(run, page.id.clone(), page.attempt, None)?;
    run.changed();
    Ok(page.id)
}

fn blank(run: &Run, name: &str) -> Result<Page, AppError> {
    Ok(Page {
        id: run.db(|db| db.new_id('p'))?,
        role: None,
        job: None,
        name: name.to_string(),
        company: String::new(),
        posting: None,
        state: ResumePageState::Making,
        note: String::new(),
        made: run.now(),
        taken: false,
        attempt: 0,
        content: None,
        change: None,
    })
}

/// The page made for this job, tailoring one if there is none. `Err` says why there is none.
fn tailored(run: &Arc<Run>, asked: &Asked) -> Result<Page, AppError> {
    let held = run.db(|db| {
        Ok(db.all::<Page>()?.into_iter().rev().find(|p| {
            p.job.as_deref() == Some(&asked.job)
                && (asked.company.is_empty() || p.company.eq_ignore_ascii_case(&asked.company))
        }))
    })?;
    let id = match held {
        Some(page) if page.content.is_some() => return Ok(page),
        Some(page) if page.state == ResumePageState::Making => page.id,
        _ if !asked.tailor => {
            return Err(AppError::validation("A tailored resume was not asked for."));
        }
        held => {
            if asked.posting.trim().is_empty() {
                return Err(AppError::validation("There was no posting to tailor to."));
            }
            run.ctx.ai().ready()?;
            let mut page = match held {
                Some(page) => page,
                None => blank(run, asked.title.trim())?,
            };
            page.job = Some(asked.job.clone());
            page.company = asked.company.trim().to_string();
            page.posting = Some(asked.posting.chars().take(30_000).collect());
            begin(run, page)?
        }
    };
    let page = finished(run, &id)?;
    if page.content.is_some() {
        Ok(page)
    } else {
        Err(AppError::new(ErrorCode::Ai, page.note))
    }
}

/// The general resume whose kind of role shares the most words with the title, made if need be.
fn general(run: &Arc<Run>, title: &str) -> Result<(Page, Role), AppError> {
    let split = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 1)
            .map(Into::into)
            .collect()
    };
    let title = split(title);
    let (role, page) = run.db(|db| {
        let mut roles = db.all::<Role>()?;
        // The first of those that fit best.
        roles.reverse();
        let role = roles
            .into_iter()
            .max_by_key(|r| {
                let words = split(&format!("{} {}", r.name, r.about));
                title.iter().filter(|w| words.contains(w)).count()
            })
            .ok_or_else(|| AppError::validation("There is no kind of role to make one for."))?;
        let page = db
            .all::<Page>()?
            .into_iter()
            .find(|p| p.role.as_ref() == Some(&role.id));
        Ok((role, page))
    })?;
    let id = match page {
        Some(page) if page.content.is_some() => return Ok((page, role)),
        Some(page) if page.state == ResumePageState::Making => page.id,
        held => {
            run.ctx.ai().ready()?;
            let mut page = match held {
                Some(page) => page,
                None => blank(run, &role.name)?,
            };
            page.role = Some(role.id.clone());
            begin(run, page)?
        }
    };
    let page = finished(run, &id)?;
    if page.content.is_some() {
        Ok((page, role))
    } else {
        Err(AppError::new(ErrorCode::Ai, page.note))
    }
}

fn work(run: &Arc<Run>, to: &str, asked: &Asked) -> Result<Offered, AppError> {
    let (page, general, why) = match tailored(run, asked) {
        Ok(page) => (page, false, None),
        Err(e) => {
            let (page, _) = general(run, &asked.title)?;
            (page, true, Some(e.message))
        }
    };
    let content = page.content.as_ref().cloned().unwrap_or_default();
    let drawn = sheet::draw(&sheet::sheet(&content)?).map_err(sheet::unfit)?;
    let struck: Vec<String> =
        run.db(|db| Ok(db.all::<Strike>()?.into_iter().map(|s| s.id).collect()))?;
    let stretched: Vec<&str> = content
        .stretched
        .iter()
        .map(|s| s.name.as_str())
        .filter(|name| !struck.contains(&check::norm(name)))
        .collect();
    let answer = json!({
        "name": make::about(&page),
        "file": STANDARD.encode(sheet::pdf(&page)?),
        "text": drawn.text(),
        "stretched": stretched,
        "general": general,
        "why": why,
    });
    let detail = if asked.company.is_empty() {
        asked.title.clone()
    } else {
        format!("{} at {}", asked.title, asked.company)
    };
    let (run, to, id) = (run.clone(), to.to_string(), page.id);
    Ok(Offered::new(answer, move || {
        run.db(|db| {
            let mut page = db.get::<Page>(&id)?;
            page.taken = true;
            db.put(&page)
        })?;
        run.ctx.record(Note {
            kind: "handed".into(),
            title: format!("Resume handed to {to}"),
            detail,
            item: Some(ItemRef::new("resume", &id)),
            failed: false,
        })?;
        run.changed();
        Ok(())
    }))
}
