//! Making a page: wants, write, check, fit, judge, keep. Each try runs on its own thread and is
//! dropped if the page was removed or asked for again meanwhile.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note};

use crate::ask::{self, data, flag, list, object, text};
use crate::check;
use crate::draft::{self, Draft};
use crate::material::Material;
use crate::model::{Content, Page, Role};
use crate::run::Run;
use crate::sheet;
use crate::types::{ResumeMet, ResumePageState};
use crate::wants::{self, Want, Wanted};

const JUDGE: &str =
    "Read this resume as a recruiter filling these wants. record is what the person \
did. A line with a highlight must stand on that highlight alone; the headline and summary on the \
whole record. Skills listed in stretched are close to ones they have: that is allowed there.
- remarks: what you would miss or not believe, or what reads as weak or generic, at most three, \
each under 25 words, to the person whose resume it is. Quote a few words of a line, never its id. \
A listed skill needs no line behind it: never remark on that.
- unsupported: the ids of lines that say something happened which their highlight, or for the \
summary the record, does not say. Strong wording of a true thing is not a fault.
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
    } else {
        format!("{} at {}", page.name, page.company)
    }
}

fn work(run: &Arc<Run>, id: &str, attempt: u32, undo: Option<&str>) {
    let made = steps(run, id, attempt);
    let outcome = run.db(|db| {
        let Some(mut page) = db
            .find::<Page>(id)?
            .filter(|p| p.state == ResumePageState::Making && p.attempt == attempt)
        else {
            return Ok(None);
        };
        let failed = match &made {
            Ok(Some(content)) => {
                page.content = Some(content.clone());
                page.state = ResumePageState::Ready;
                page.note = String::new();
                page.made = run.now();
                page.taken = false;
                sheet::keep(run, id, Some(&page)).err()
            }
            Ok(None) => return Ok(None),
            Err(e) => Some(e.clone()),
        };
        if let Some(e) = &failed {
            page.state = if page.content.is_some() {
                ResumePageState::Ready
            } else {
                ResumePageState::Failed
            };
            page.note.clone_from(&e.message);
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
        Ok(Some((about(&page), failed)))
    });
    let Ok(Some((what, failed))) = outcome else {
        return;
    };
    let title = match failed {
        None => "Resume made",
        Some(_) => "Resume not made",
    };
    // Said only once; a fault of Activity does not undo the page.
    let _ = run.ctx.record(Note {
        kind: "resume".into(),
        title: title.into(),
        detail: what,
        item: Some(ItemRef::new("resume", id)),
        failed: failed.is_some(),
    });
    run.changed();
}

const NO_SUMMARY: &str = "There is no summary: what was written said more than your highlights do.";

/// One writing of the page, checked, fitted and read over.
struct Tried {
    content: Content,
    unsupported: usize,
    rewrite: bool,
}

impl Tried {
    /// Better is fewer false lines, then one a recruiter would leave as it is, then more wants shown.
    fn score(&self) -> (usize, bool, std::cmp::Reverse<usize>, usize) {
        let shown = self
            .content
            .wants
            .iter()
            .filter(|w| w.met != ResumeMet::Gap)
            .count();
        (
            self.unsupported,
            self.rewrite,
            std::cmp::Reverse(shown),
            self.content.remarks.len(),
        )
    }
}

/// `None` when the try is no longer wanted.
fn steps(run: &Arc<Run>, id: &str, attempt: u32) -> Result<Option<Content>, AppError> {
    let Some(page) = current(run, id, attempt)? else {
        return Ok(None);
    };
    let role = run.db(|db| match &page.role {
        Some(role) => db.find::<Role>(role),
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
    let fallback = run.db(|db| {
        let Some(mut page) = db.find::<Page>(id)? else {
            return Ok(String::new());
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
        Ok(page.name)
    })?;

    if !note(run, id, attempt, "Writing")? {
        return Ok(None);
    }
    let Some(first) = write(run, id, attempt, &wants, &fallback, &[])? else {
        return Ok(None);
    };
    let mut best = first;
    if best.rewrite {
        if !note(run, id, attempt, "Writing it once more")? {
            return Ok(None);
        }
        // A second try that fails leaves the first.
        if let Ok(Some(second)) = write(run, id, attempt, &wants, &fallback, &best.content.remarks)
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
    fallback: &str,
    remarks: &[String],
) -> Result<Option<Tried>, AppError> {
    let material = run.db(Material::read)?;
    let today = run.local(run.now());
    let months = material.months(today.get(..7).unwrap_or_default());
    let (written, _): (Draft, _) =
        run.ask(id, draft::request(&material, wants, months, remarks))?;
    let mut content = draft::assemble(&material, wants, written, months, fallback);
    if !content.lines.iter().any(|l| l.highlight.is_some()) {
        return Err(AppError::new(
            ErrorCode::Ai,
            "AI wrote no line that your highlights bear out. Try again.",
        ));
    }
    sheet::settle(&mut content)?;
    if !note(run, id, attempt, "Reading it over")? {
        return Ok(None);
    }
    // A page that was not read over is still checked: the reading is extra.
    let verdict = judge(run, id, &material, wants, &content, months).ok();
    let (mut unsupported, mut rewrite) = (0, false);
    if let Some(verdict) = verdict {
        // A repeat is no false claim, but the room is better used. The last line of an entry stays.
        for id in &verdict.repeats {
            let of = |l: &crate::model::Written| l.entry.clone().filter(|_| !l.out);
            let entry = content.lines.iter().find(|l| &l.id == id).and_then(of);
            if entry.is_some() && content.lines.iter().filter(|l| of(l) == entry).count() > 1 {
                content.lines.retain(|l| &l.id != id);
            }
        }
        let before = content.lines.len();
        // Rows of skills hold only what code allowed.
        content.lines.retain(|l| {
            let judged = l.highlight.is_some() || l.id == "summary";
            !judged || !verdict.unsupported.contains(&l.id)
        });
        unsupported = before - content.lines.len();
        rewrite = verdict.rewrite;
        content.remarks = verdict
            .remarks
            .iter()
            .map(|r| r.trim().chars().take(300).collect::<String>())
            .filter(|r| !r.is_empty())
            .take(3)
            .collect();
        sheet::settle(&mut content)?;
    }
    draft::match_page(&mut content, wants);
    // What code left out, or the reading did, is asked for again.
    let summary = content.lines.iter().any(|l| l.id == "summary");
    if !summary {
        rewrite = true;
        content.remarks.push(NO_SUMMARY.into());
    }
    Ok(Some(Tried {
        content,
        unsupported,
        rewrite,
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
    let headline = "headline".to_string();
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
    let request = ask::request("judge", JUDGE, prompt, verdict_schema());
    run.ask(id, request).map(|r: (Verdict, _)| r.0)
}
