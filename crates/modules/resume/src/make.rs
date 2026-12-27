//! Making a page: wants, write, check, fit, judge, keep. Each try runs on its own thread and is
//! dropped if the page was removed or asked for again meanwhile.

use std::sync::Arc;
use std::time::Instant;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note};

use crate::ask::{self, data, flag, list, object, text};
use crate::check;
use crate::draft::{self, Draft};
use crate::fill;
use crate::material::Material;
use crate::model::{Content, HEADLINE, Kind, Page, SUMMARY};
use crate::run::Run;
use crate::sheet;
use crate::types::{ResumeMet, ResumePageState};
use crate::wants::{self, Want, Wanted};

const JUDGE: &str =
    "Read this resume as a recruiter filling these wants. record is what the person \
did. A line with a highlight must stand on that highlight alone; the headline and summary on the \
whole record. Skills listed in stretched are close to ones they have: that is allowed there.
- remarks: what you would miss or not believe, or what reads as weak or generic, at most three, \
each under 25 words. Tell the person what to do, as in \"Say how many people used it\"; never \
write I. Quote a few words of a line, never its id. Nothing about years, degrees or places. \
A listed skill needs no line behind it: never remark on that.
- unsupported: the ids of lines that say something happened which their highlight, or for the \
summary the record, does not say. Strong wording of a true thing is not a fault, and nor is \
calling a thing by its ordinary kind, such as calling a random forest a classifier.
- repeats: the ids of lines that tell what a stronger line of the page already tells.
- rewrite: true only when the faults matter enough to write the page again.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verdict {
    remarks: Vec<String>,
    unsupported: Vec<String>,
    repeats: Vec<String>,
    rewrite: bool,
}

fn verdict_schema() -> Value {
    object(&[
        ("remarks", list(text())),
        ("unsupported", list(text())),
        ("repeats", list(text())),
        ("rewrite", flag()),
    ])
}

/// The page a try was started for, if it is still wanted.
fn current(run: &Run, id: &str, attempt: u32) -> Result<Option<Page>, AppError> {
    run.db(|db| {
        Ok(db
            .find::<Page>(id)?
            .filter(|p| p.state == ResumePageState::Making && p.attempt == attempt))
    })
}

/// Says what is being done, if the try is still wanted.
fn note(run: &Run, id: &str, attempt: u32, step: &str) -> Result<bool, AppError> {
    let kept = run.db(|db| {
        let Some(mut page) = db.find::<Page>(id)? else {
            return Ok(false);
        };
        if page.state != ResumePageState::Making || page.attempt != attempt {
            return Ok(false);
        }
        page.note = step.into();
        db.put(&page)?;
        Ok(true)
    })?;
    if kept {
        run.changed();
    }
    Ok(kept)
}

/// A new page, asked for and not made yet.
pub(crate) fn page(run: &Run, name: String) -> Result<Page, AppError> {
    let id = run.db(|db| db.new_id('p'))?;
    Ok(Page::new(id, name, run.now()))
}

/// Marks a page as being made and says which try this is. What it held stays until the new one is.
pub(crate) fn queue(page: &mut Page) {
    page.state = ResumePageState::Making;
    page.note = "Waiting".into();
    page.attempt += 1;
    page.change = None;
}

/// Starts making a page that was just stored as being made. `undo` is the token whose changes are
/// completed with what comes out.
pub(crate) fn start(
    run: &Arc<Run>,
    id: String,
    attempt: u32,
    undo: Option<String>,
) -> Result<(), AppError> {
    run.spawn(move |run| work(run, &id, attempt, undo.as_deref()))
}

pub(crate) fn about(page: &Page) -> String {
    if page.company.is_empty() {
        page.name.clone()
    } else if page.name.is_empty() {
        page.company.clone()
    } else {
        format!("{} at {}", page.name, page.company)
    }
}

/// The page as the try leaves it: the new content, or why there is none.
fn outcome(run: &Run, page: &mut Page, made: &Result<Content, AppError>) -> Option<Vec<u8>> {
    // Drawn before anything is stored, and with the database free.
    let drawn = made.clone().and_then(|content| {
        let mut with = page.clone();
        with.content = Some(content.clone());
        Ok((content, sheet::pdf(&with)?))
    });
    match drawn {
        Ok((content, pdf)) => {
            page.content = Some(content);
            page.state = ResumePageState::Ready;
            page.note = String::new();
            page.made = run.now();
            page.taken = false;
            Some(pdf)
        }
        Err(e) => {
            page.state = if page.content.is_some() {
                ResumePageState::Ready
            } else {
                ResumePageState::Failed
            };
            page.note = e.message;
            None
        }
    }
}

fn work(run: &Arc<Run>, id: &str, attempt: u32, undo: Option<&str>) {
    // What the Activity entry says of it already.
    let said = current(run, id, attempt)
        .ok()
        .flatten()
        .map_or_else(String::new, |p| about(&p));
    let made = match steps(run, id, attempt) {
        Ok(None) => return,
        Ok(Some(content)) => Ok(content),
        Err(e) => Err(e),
    };
    deliver(run, id, attempt, &made, undo, &said);
}

/// Keeps what a try came to and says so in Activity, unless the try is not wanted any more.
pub(crate) fn deliver(
    run: &Run,
    id: &str,
    attempt: u32,
    made: &Result<Content, AppError>,
    undo: Option<&str>,
    said: &str,
) {
    let Ok(Some(mut page)) = current(run, id, attempt) else {
        return;
    };
    let pdf = outcome(run, &mut page, made);
    page.undo = None;
    let stored = run.db(|db| {
        // Asked again, or removed, while it was drawn.
        if db
            .find::<Page>(id)?
            .is_none_or(|p| p.state != ResumePageState::Making || p.attempt != attempt)
        {
            return Ok(false);
        }
        if pdf.is_some() {
            sheet::forget(run, id);
        }
        db.put(&page)?;
        // The undo of the act now knows what it undoes.
        if let Some(token) = undo
            && let Some(mut changes) = db.undo_of(token)?
        {
            for delta in changes.iter_mut().filter(|d| d.id == id) {
                delta.after = db.raw("page", id)?;
            }
            db.set_undo(token, Some(&changes))?;
        }
        Ok(true)
    });
    if !matches!(stored, Ok(true)) {
        return;
    }
    let made = pdf.is_some();
    if let Some(pdf) = pdf {
        // It is drawn again when read, if it could not be written.
        let _ = sheet::write(run, id, &pdf);
    }
    finish(run, &page, undo, said, made);
}

/// Says in Activity how it went: on the entry of the act that asked, or as a new one for a page
/// made for another module.
fn finish(run: &Run, page: &Page, undo: Option<&str>, said: &str, made: bool) {
    let title = if made {
        "Resume made"
    } else {
        "Resume not made"
    };
    if let Some(token) = undo {
        // Only a title can be reworded: what the entry did not yet name goes there.
        let now = about(page);
        if now == said {
            run.reword(token, title, made);
        } else {
            run.reword(token, &format!("{title}: {now}"), made);
        }
    } else {
        // A fault of Activity does not undo the page.
        let _ = run.ctx.record(Note {
            kind: "resume".into(),
            title: title.into(),
            detail: about(page),
            item: Some(ItemRef::new("resume", &page.id)),
            failed: !made,
        });
        run.changed();
    }
}

const NO_SUMMARY: &str = "There is no summary: what was written said more than your highlights do.";

/// One writing of the page, checked, fitted and read over.
struct Tried {
    content: Content,
    unsupported: usize,
    /// What code asks for and the page does not have.
    missing: usize,
    rewrite: bool,
    /// All there is to say to a second writing, which is more than the page keeps.
    told: Vec<String>,
}

/// The most remarks a page keeps, and the most a second writing is told.
const KEPT: usize = 3;
const TOLD: usize = 10;

impl Tried {
    /// Better is fewer false lines, then less missing, then one a recruiter would leave as it is,
    /// then more wants shown.
    fn score(&self) -> (usize, usize, bool, std::cmp::Reverse<usize>, usize) {
        let shown = self
            .content
            .wants
            .iter()
            .filter(|w| w.met != ResumeMet::Gap)
            .count();
        (
            self.unsupported,
            self.missing,
            self.rewrite,
            std::cmp::Reverse(shown),
            self.content.remarks.len(),
        )
    }
}

/// `None` when the try is no longer wanted.
fn steps(run: &Arc<Run>, id: &str, attempt: u32) -> Result<Option<Content>, AppError> {
    let started = Instant::now();
    let Some(page) = current(run, id, attempt)? else {
        return Ok(None);
    };
    let role = run.db(|db| match &page.kind {
        Some(kind) => db.find::<Kind>(kind),
        None => Ok(None),
    })?;
    if page.posting.is_none() && role.is_none() {
        return Err(AppError::validation(
            "That kind of role is not here any more.",
        ));
    }
    let step = if page.posting.is_some() {
        "Reading the posting"
    } else {
        "Thinking about the role"
    };
    if !note(run, id, attempt, step)? {
        return Ok(None);
    }
    let Wanted {
        company,
        title,
        wants,
    } = wants::read(
        run,
        id,
        page.posting.as_deref(),
        role.as_ref().map(|r| (r.name.as_str(), r.about.as_str())),
        &page.name,
    )?;
    // A tailored page is named from the posting where the user did not.
    run.db(|db| {
        let Some(mut page) = db.find::<Page>(id)? else {
            return Ok(());
        };
        if page.posting.is_some() {
            if page.company.is_empty() {
                page.company.clone_from(&company);
            }
            if page.name.is_empty() {
                page.name = if title.is_empty() {
                    "Tailored resume".into()
                } else {
                    title.clone()
                };
            }
            db.put(&page)?;
        }
        Ok(())
    })?;

    if !note(run, id, attempt, "Writing")? {
        return Ok(None);
    }
    let Some(first) = write(run, id, attempt, &wants, &[])? else {
        return Ok(None);
    };
    let mut best = first;
    // Late in a tailoring's time, 150 seconds of it, a second writing would not be done.
    if best.rewrite && started.elapsed() < run.setup.tailor_time / 11 * 5 {
        if !note(run, id, attempt, "Writing it once more")? {
            return Ok(None);
        }
        // Should the time run out meanwhile, this one goes.
        run.hold(id, attempt, best.content.clone());
        // A second try that fails leaves the first.
        let second = write(run, id, attempt, &wants, &best.told);
        run.held(id);
        if let Ok(Some(second)) = second
            && second.score() < best.score()
        {
            best = second;
        }
    }
    let mut content = best.content;
    if page.posting.is_none() {
        content.gaps.clear();
    }
    Ok(Some(content))
}

fn write(
    run: &Run,
    id: &str,
    attempt: u32,
    wants: &[Want],
    remarks: &[String],
) -> Result<Option<Tried>, AppError> {
    let material = run.db(Material::read)?;
    let today = run.local(run.now());
    let months = material.months(today.get(..7).unwrap_or_default());
    let (written, _): (Draft, _) =
        run.ask(id, draft::request(&material, wants, months, remarks))?;
    let mut content = draft::assemble(&material, wants, written, months);
    if !content.lines.iter().any(|l| l.highlight.is_some()) {
        return Err(AppError::new(
            ErrorCode::Ai,
            "AI wrote no line that your highlights bear out. Try again.",
        ));
    }
    draft::every_job(&mut content, &material);
    sheet::one_page(&mut content)?;
    let loose = fill::to_ask(&material, &content)?;
    let mut filled = fill::Added::new();
    if !loose.is_empty() {
        if !note(run, id, attempt, "Filling out lines")? {
            return Ok(None);
        }
        filled = fill::lines(run, id, &material, wants, &mut content, loose);
    }
    if !note(run, id, attempt, "Reading it over")? {
        return Ok(None);
    }
    // Nothing unread is sent: a reading that fails is asked for once more.
    let verdict = judge(run, id, &material, wants, &content, months)
        .or_else(|_| judge(run, id, &material, wants, &content, months))
        .map_err(|e| {
            let why = format!("The resume could not be read over. {}", e.message);
            AppError::new(ErrorCode::Ai, why)
        })?;
    // A repeat is no false claim, but the room is better used. The last line of an entry stays.
    for id in &verdict.repeats {
        let of = |l: &crate::model::Written| l.entry.clone().filter(|_| !l.out);
        let entry = content.lines.iter().find(|l| &l.id == id).and_then(of);
        if entry.is_some() && content.lines.iter().filter(|l| of(l) == entry).count() > 1 {
            content.lines.retain(|l| &l.id != id);
        }
    }
    // Where only the filling out claims too much, that wording goes and the line stays.
    let mut unsupported = verdict.unsupported.clone();
    unsupported.retain(|id| {
        let Some(added) = filled.get(id) else {
            return true;
        };
        let said = sheet::wording(&content, id);
        if !added.iter().any(|w| Some(w.as_str()) == said) {
            return true;
        }
        for line in content.lines.iter_mut().filter(|l| &l.id == id) {
            line.wordings.retain(|w| !added.contains(w));
        }
        false
    });
    let before = content.lines.len();
    // Rows of skills hold only what code allowed.
    content.lines.retain(|l| {
        let judged = l.highlight.is_some() || l.id == SUMMARY;
        !judged || !unsupported.contains(&l.id)
    });
    // Counted apart from the rewordings that only gave way.
    let unsupported = before - content.lines.len();
    let mut rewrite = verdict.rewrite;
    if verdict.unsupported.iter().any(|id| id == HEADLINE) {
        let fallback = content.fallback.clone();
        for line in content.lines.iter_mut().filter(|l| l.id == HEADLINE) {
            line.wordings = vec![fallback.clone()];
        }
    }
    draft::every_job(&mut content, &material);
    sheet::one_page(&mut content)?;
    let unsaid = draft::match_page(&mut content, &material, wants);
    let numbers = draft::numbers_left_out(&content, &material);
    let missing = numbers.len() + unsaid.len();
    // What code left out, or the reading did, is asked for again.
    let summary = content.lines.iter().any(|l| l.id == SUMMARY);
    rewrite |= missing > 0 || !summary;
    let read: Vec<String> = (!summary)
        .then(|| NO_SUMMARY.to_string())
        .into_iter()
        .chain(verdict.remarks.iter().map(|r| r.trim().to_string()))
        .filter(|r| !r.is_empty())
        .map(|r| r.chars().take(300).collect())
        .collect();
    // Numbers first, as the user can act on them. A missing term is not said to the user: the
    // gap asks for it.
    content.remarks = numbers.iter().chain(&read).take(KEPT).cloned().collect();
    let told = numbers
        .into_iter()
        .chain(unsaid)
        .chain(read)
        .take(TOLD)
        .collect();
    Ok(Some(Tried {
        content,
        unsupported,
        missing,
        rewrite,
        told,
    }))
}

fn judge(
    run: &Run,
    id: &str,
    material: &Material,
    wants: &[Want],
    content: &Content,
    months: u32,
) -> Result<Verdict, AppError> {
    let headline = HEADLINE.to_string();
    let lines: Vec<Value> = std::iter::once(&headline)
        .chain(content.shown.iter().map(|(line, _)| line))
        .filter_map(|line| {
            let written = content.lines.iter().find(|l| &l.id == line)?;
            let highlight = written
                .highlight
                .as_ref()
                .and_then(|h| material.highlights.iter().find(|x| &x.id == h));
            Some(
                json!({"id": line, "text": sheet::wording(content, line).map(check::plain),
                "highlight": highlight.map(crate::model::Highlight::facts)}),
            )
        })
        .collect();
    let mut prompt = String::new();
    let record: Vec<String> = material
        .entries
        .iter()
        .map(|e| {
            let held = material.highlights.iter().filter(|h| h.entry == e.id);
            let facts: Vec<String> = held.map(crate::model::Highlight::facts).collect();
            let dates = crate::views::dates(e);
            format!(
                "{}, {}, {}, {dates}\n{}",
                e.name,
                e.role,
                e.place,
                facts.join("\n")
            )
        })
        .collect();
    let stretched: Vec<&String> = content.stretched.iter().map(|s| &s.name).collect();
    data(&mut prompt, "record", &record);
    data(&mut prompt, "years_of_work", &draft::years_said(months));
    data(&mut prompt, "their_skills", &material.skills);
    data(&mut prompt, "stretched", &stretched);
    data(&mut prompt, "lines", &lines);
    data(&mut prompt, "wants", &wants);
    let mut request = ask::request("judge", JUDGE, prompt, verdict_schema());
    request.time_limit = ask::PAGE;
    run.ask(id, request).map(|r: (Verdict, _)| r.0)
}
