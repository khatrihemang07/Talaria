//! The offer `resume`: a PDF for a job, tailored when it can be, else the general one that fits.
//! It answers within the ten minutes the asker waits. See docs/modules/resume.md, and ADR 0008.

use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note, OfferWork, Offered, Progress, Tell};

use crate::make;
use crate::model::{Kind, Page, Strike};
use crate::run::Run;
use crate::sheet;
use crate::types::ResumePageState;
use crate::views::missing_work;

pub(crate) const OFFER: &str = "resume";
const SLOW: &str = "Tailoring took too long.";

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

/// The page once it is no longer being made, if that is within `limit` and there is one.
fn finished(run: &Run, id: &str, limit: Duration) -> Result<Page, AppError> {
    let page = run.wait(limit, |db| {
        Ok(Some(db.get::<Page>(id)?).filter(|p| p.state != ResumePageState::Making))
    })?;
    if page.content.is_some() {
        Ok(page)
    } else {
        Err(AppError::new(ErrorCode::Ai, page.note))
    }
}

/// Stores a page as being made and starts on it.
fn begin(run: &Arc<Run>, mut page: Page, tell: &Tell) -> Result<String, AppError> {
    make::queue(&mut page);
    run.db(|db| db.put(&page))?;
    make::start(run, page.id.clone(), page.attempt, None, tell.clone())?;
    run.changed();
    Ok(page.id)
}

/// Ends a tailoring that has had its time. The page as reviewed goes, where only its fixes were
/// not done; else the try is stopped, so that it does not hold up the general page.
fn give_up(run: &Run, id: &str) -> Result<Option<Page>, AppError> {
    if let Some((attempt, content)) = run.held(id) {
        let page = run.db(|db| db.get::<Page>(id))?;
        let said = make::about(&page);
        make::deliver(run, id, attempt, &Ok(content), page.undo.as_deref(), &said);
    }
    let page = run.db(|db| {
        let mut page = db.get::<Page>(id)?;
        if page.state == ResumePageState::Making {
            page.state = ResumePageState::Failed;
            page.note = SLOW.into();
            page.attempt += 1;
            db.put(&page)?;
        }
        Ok(page)
    })?;
    run.cancel(id);
    run.changed();
    Ok(Some(page).filter(|p| p.state == ResumePageState::Ready && p.content.is_some()))
}

/// The page made for this job, tailoring one if there is none. `Err` says why there is none.
fn tailored(run: &Arc<Run>, asked: &Asked, end: Instant, tell: &Tell) -> Result<Page, AppError> {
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
                None => make::page(run, asked.title.trim().to_string())?,
            };
            page.job = Some(asked.job.clone());
            page.company = asked.company.trim().to_string();
            page.posting = Some(asked.posting.chars().take(30_000).collect());
            begin(run, page, tell)?
        }
    };
    let left = end.saturating_duration_since(Instant::now());
    let limit = run.setup.tailor_time.min(left);
    let started = Instant::now();
    finished(run, &id, limit).or_else(|e| {
        if started.elapsed() < limit {
            return Err(e);
        }
        give_up(run, &id)?.ok_or_else(|| AppError::new(ErrorCode::Ai, SLOW))
    })
}

/// The general resume whose kind of role shares the most words with the title, made if need be.
fn general(run: &Arc<Run>, title: &str, end: Instant, tell: &Tell) -> Result<Page, AppError> {
    // Titles spell out what kinds of role abbreviate.
    let split = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .replace("artificial intelligence", "ai")
            .replace("machine learning", "ml")
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 1)
            .map(Into::into)
            .collect()
    };
    let title = split(title);
    let (kind, page) = run.db(|db| {
        let mut kinds = db.all::<Kind>()?;
        // The first of those that fit best.
        kinds.reverse();
        let kind = kinds
            .into_iter()
            .max_by_key(|r| {
                let words = split(&format!("{} {}", r.name, r.about));
                title.iter().filter(|w| words.contains(w)).count()
            })
            .ok_or_else(|| AppError::validation("There is no kind of role to make one for."))?;
        let page = db
            .all::<Page>()?
            .into_iter()
            .find(|p| p.kind.as_ref() == Some(&kind.id));
        Ok((kind, page))
    })?;
    let id = match page {
        Some(page) if page.content.is_some() => return Ok(page),
        Some(page) if page.state == ResumePageState::Making => page.id,
        held => {
            run.ctx.ai().ready()?;
            let mut page = match held {
                Some(page) => page,
                None => make::page(run, kind.name.clone())?,
            };
            page.kind = Some(kind.id);
            begin(run, page, tell)?
        }
    };
    finished(run, &id, end.saturating_duration_since(Instant::now()))
}

/// The page without the skills struck since it was made, kept and drawn again when any went.
fn unstruck(run: &Run, mut page: Page) -> Result<Page, AppError> {
    let struck: Vec<String> =
        run.db(|db| Ok(db.all::<Strike>()?.into_iter().map(|s| s.name).collect()))?;
    let mut content = page.content.clone().unwrap_or_default();
    if !sheet::strike(&mut content, &struck) {
        return Ok(page);
    }
    sheet::one_page(&mut content)?;
    page.content = Some(content);
    let pdf = sheet::pdf(&page)?;
    sheet::forget(run, &page.id);
    run.db(|db| db.put(&page))?;
    sheet::write(run, &page.id, &pdf)?;
    Ok(page)
}

fn work(run: &Arc<Run>, to: &str, asked: &Asked) -> Result<Offered, AppError> {
    let end = Instant::now() + run.setup.offer_time;
    let tell = Tell::here();
    let (page, general, why) = match tailored(run, asked, end, &tell) {
        Ok(page) => (page, false, None),
        Err(e) => {
            let step = format!("Not tailored: {} Using the general resume.", e.message);
            tell.say(Progress::Step(step));
            (
                general(run, &asked.title, end, &tell)?,
                true,
                Some(e.message),
            )
        }
    };
    let page = unstruck(run, page)?;
    let content = page.content.clone().unwrap_or_default();
    let drawn = sheet::draw(&sheet::sheet(&content)?).map_err(sheet::unfit)?;
    if drawn.pages() > 1 {
        return Err(AppError::validation(
            "That resume runs over one page. Make it again.",
        ));
    }
    let stretched: Vec<&str> = content.stretched.iter().map(|s| s.name.as_str()).collect();
    let answer = json!({
        "name": make::about(&page),
        "file": STANDARD.encode(sheet::kept(run, &page)?),
        "text": drawn.text(),
        "stretched": stretched,
        "general": general,
        "why": why,
        "drawing": drawn.svg(),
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
