//! Changing a page: a line rewritten, taken out or swapped, and a change asked for in words.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, Change, ItemRef};

use crate::ask::{self, data, list, object, optional_text, words};
use crate::check;
use crate::draft;
use crate::make::about;
use crate::material::Material;
use crate::model::{Content, Edit, Highlight, Page, Preferred, Proposal, Written};
use crate::run::Run;
use crate::sheet;
use crate::types::ResumePageState;
use crate::undo::Changes;
use crate::wants::Want;

const INSTRUCTIONS: &str = "Change this resume as its owner asks, and nothing else. Give edits:
- to reword a line: its id in line, the new words in text.
- to take a line out: its id in line, text null.
- to add one: line null, the id of a highlight in highlight, the words in text.
Say only what the line's own highlight says: no new number, tool or claim, whatever is asked. \
Bold only as **this**. No em dashes, no stock phrases.";

const FULL: &str = "That does not fit on one page. Take a line out first.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    edits: Vec<Proposed>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    line: Option<String>,
    highlight: Option<String>,
    text: Option<String>,
}

fn schema() -> Value {
    let edit = object(&[
        ("line", optional_text()),
        ("highlight", optional_text()),
        ("text", optional_text()),
    ]);
    object(&[("edits", list(edit))])
}

/// The page's content with the edits made, fitted.
pub(crate) fn applied(mut content: Content, edits: &[Edit]) -> Result<Content, AppError> {
    for edit in edits {
        match (&edit.line, &edit.text) {
            (Some(id), text) => {
                if let Some(line) = content.lines.iter_mut().find(|l| &l.id == id) {
                    match text {
                        Some(text) => {
                            line.wordings = vec![text.clone()];
                            line.pinned = true;
                            line.out = false;
                        }
                        None => {
                            line.out = true;
                            line.pinned = false;
                        }
                    }
                }
            }
            (None, Some(text)) => {
                let number = content.lines.len() + 1;
                let entry = content
                    .lines
                    .iter()
                    .find(|l| l.highlight == edit.highlight)
                    .and_then(|l| l.entry.clone());
                let group = content
                    .sections
                    .iter_mut()
                    .flat_map(|s| &mut s.blocks)
                    .find(|g| entry.is_some() && g.entry == entry);
                if let Some(group) = group {
                    let id = format!("n{number}");
                    group.lines.push(id.clone());
                    let like = content.lines.iter().find(|l| l.highlight == edit.highlight);
                    content.lines.push(Written {
                        id,
                        wordings: vec![text.clone()],
                        pinned: true,
                        out: false,
                        ..like.cloned().unwrap_or_default()
                    });
                }
            }
            (None, None) => {}
        }
    }
    sheet::settle(&mut content)?;
    Ok(content)
}

/// A page that is made and can be changed.
fn made(run: &Run, id: &str) -> Result<(Page, Content), AppError> {
    let page = run.db(|db| db.get::<Page>(id))?;
    match (&page.content, page.state) {
        (_, ResumePageState::Making) => Err(AppError::validation(
            "That resume is being made. Wait for it.",
        )),
        (Some(content), _) => {
            let content = content.clone();
            Ok((page, content))
        }
        (None, _) => Err(AppError::not_found("That resume has not been made.")),
    }
}

fn changed(page: &Page, title: &str, message: &str, undo: Option<String>) -> Change {
    Change {
        message: message.into(),
        undo,
        title: title.into(),
        detail: about(page),
        item: Some(ItemRef::new("resume", &page.id)),
    }
}

/// Keeps a changed page, its PDF and what undoes it.
fn keep(
    run: &Run,
    mut page: Page,
    content: Content,
    preferred: Option<Preferred>,
    title: &str,
) -> Result<Change, AppError> {
    page.content = Some(content);
    page.change = None;
    page.taken = false;
    let token = run.db(|db| {
        db.atomic(|| {
            let mut changes = Changes::new(db);
            changes.put(&page)?;
            if let Some(preferred) = &preferred {
                changes.put(preferred)?;
            }
            changes.token()
        })
    })?;
    sheet::keep(run, &page.id, Some(&page))?;
    Ok(changed(&page, title, "Saved.", Some(token)))
}

fn one_page(content: &mut Content) -> Result<(), AppError> {
    if sheet::settle(content)? {
        Ok(())
    } else {
        Err(AppError::validation(FULL))
    }
}

fn line_of<'a>(content: &'a mut Content, id: &str) -> Result<&'a mut Written, AppError> {
    content
        .lines
        .iter_mut()
        .find(|l| l.id == id)
        .ok_or_else(|| AppError::not_found("That line is not on this resume."))
}

pub(crate) fn line_save(run: &Run, id: &str, line: &str, text: &str) -> Result<Change, AppError> {
    let (page, mut content) = made(run, id)?;
    let text = check::bold(text);
    if text.is_empty() || text.chars().count() > 600 {
        return Err(AppError::validation(
            "Write the line in at most 600 characters.",
        ));
    }
    let written = line_of(&mut content, line)?;
    written.wordings = vec![text.clone()];
    written.pinned = true;
    written.out = false;
    // The user's words, unchecked, and theirs for this highlight from now on.
    let preferred = written.highlight.clone().map(|id| Preferred { id, text });
    one_page(&mut content)?;
    keep(run, page, content, preferred, "Line changed")
}

pub(crate) fn line_remove(run: &Run, id: &str, line: &str) -> Result<Change, AppError> {
    let (page, mut content) = made(run, id)?;
    if line == "headline" {
        return Err(AppError::validation(
            "The headline stays. Change it instead.",
        ));
    }
    let written = line_of(&mut content, line)?;
    written.out = true;
    written.pinned = false;
    sheet::settle(&mut content)?;
    keep(run, page, content, None, "Line taken out")
}

pub(crate) fn line_use(
    run: &Run,
    id: &str,
    line: &str,
    instead: Option<&str>,
) -> Result<Change, AppError> {
    let (page, mut content) = made(run, id)?;
    if content.shown.iter().any(|s| s.0 == line) {
        return Err(AppError::validation("That line is on the page already."));
    }
    let written = line_of(&mut content, line)?;
    written.out = false;
    written.pinned = true;
    if let Some(instead) = instead {
        let other = line_of(&mut content, instead)?;
        other.out = true;
        other.pinned = false;
    }
    one_page(&mut content)?;
    keep(run, page, content, None, "Line swapped")
}

pub(crate) fn say(run: &Arc<Run>, id: &str, text: &str) -> Result<Change, AppError> {
    let (mut page, _) = made(run, id)?;
    let asked: String = text.trim().chars().take(2000).collect();
    if asked.is_empty() {
        return Err(AppError::validation("Say what to change."));
    }
    run.ctx.ai().ready()?;
    run.cancel(id);
    page.attempt += 1;
    page.change = Some(Proposal {
        asked,
        working: true,
        failed: None,
        edits: Vec::new(),
    });
    run.db(|db| db.put(&page))?;
    let (id, attempt) = (page.id.clone(), page.attempt);
    run.spawn(move |run| work(run, &id, attempt))?;
    Ok(changed(
        &page,
        "Change asked for",
        "Writing the change.",
        None,
    ))
}

fn work(run: &Arc<Run>, id: &str, attempt: u32) {
    let written = write(run, id);
    let kept = run.db(|db| {
        let Some(mut page) = db.find::<Page>(id)?.filter(|p| p.attempt == attempt) else {
            return Ok(());
        };
        let Some(change) = page.change.as_mut().filter(|c| c.working) else {
            return Ok(());
        };
        change.working = false;
        match written {
            Ok(edits) if edits.is_empty() => {
                change.failed = Some(
                    "Nothing could be changed that way without saying more than your highlights do."
                        .into(),
                );
            }
            Ok(edits) => change.edits = edits,
            Err(e) => change.failed = Some(e.message),
        }
        db.put(&page)
    });
    if kept.is_ok() {
        run.changed();
    }
}

fn write(run: &Run, id: &str) -> Result<Vec<Edit>, AppError> {
    let (page, content) = made(run, id)?;
    let material = run.db(Material::read)?;
    let asked = page.change.as_ref().map_or("", |c| c.asked.as_str());
    let stretched: Vec<String> = content.stretched.iter().map(|s| s.name.clone()).collect();
    let shown: Vec<Value> = std::iter::once("headline")
        .chain(content.shown.iter().map(|s| s.0.as_str()))
        .filter_map(|id| {
            let line = content.lines.iter().find(|l| l.id == id)?;
            Some(
                json!({"id": id, "under": line.under, "highlight": line.highlight,
                "text": sheet::wording(&content, id)}),
            )
        })
        .collect();
    let mut prompt = String::new();
    data(&mut prompt, "lines", &shown);
    data(&mut prompt, "highlights", &material.highlights);
    data(&mut prompt, "skills", &material.skills);
    words(&mut prompt, "asked", asked);
    let (answer, _): (Answer, _) =
        run.ask(id, ask::request("change", INSTRUCTIONS, prompt, schema()))?;
    // Wanted names count here too, so that asking cannot slip one in.
    let wants: Vec<Want> = content
        .wants
        .iter()
        .map(|w| Want {
            text: w.text.clone(),
            must: w.must,
            word: w.text.clone(),
            named: false,
        })
        .collect();
    let months = {
        let today = run.local(run.now());
        material.months(today.get(..7).unwrap_or_default())
    };
    let of = |highlight: &str| {
        material
            .highlights
            .iter()
            .find(|h: &&Highlight| h.id == highlight)
    };
    let edits = answer.edits.into_iter().filter_map(|edit| {
        let line = match &edit.line {
            Some(id) => Some(content.lines.iter().find(|l| &l.id == id)?),
            None => None,
        };
        let highlight = match line {
            Some(line) => line.highlight.clone(),
            None => edit.highlight.clone(),
        };
        let text = match &edit.text {
            None => {
                return line.filter(|l| l.id != "headline").map(|l| Edit {
                    line: Some(l.id.clone()),
                    highlight: None,
                    text: None,
                });
            }
            Some(text) => text,
        };
        let text = match highlight.as_deref() {
            Some(h) => draft::line_wordings(&material, &wants, of(h)?, &[text]).pop()?,
            // The headline, the summary and skill rows draw on all of the work.
            None => {
                line?;
                let kept = draft::overall_text(&material, &wants, &stretched, months, text);
                (kept == check::bold(text) && !kept.is_empty()).then_some(kept)?
            }
        };
        Some(Edit {
            line: line.map(|l| l.id.clone()),
            highlight,
            text: Some(text),
        })
    });
    Ok(edits.take(30).collect())
}

pub(crate) fn keep_change(run: &Run, id: &str) -> Result<Change, AppError> {
    let (page, content) = made(run, id)?;
    let Some(change) = page.change.clone().filter(|c| !c.edits.is_empty()) else {
        return Err(AppError::validation("There is no change to keep."));
    };
    let content = applied(content, &change.edits)?;
    let mut fitted = content.clone();
    one_page(&mut fitted)?;
    keep(run, page, fitted, None, "Resume changed")
}

pub(crate) fn drop_change(run: &Run, id: &str) -> Result<Change, AppError> {
    let mut page = run.db(|db| db.get::<Page>(id))?;
    if page.change.take().is_none() {
        return Err(AppError::validation("There is no change to drop."));
    }
    run.cancel(id);
    run.db(|db| db.put(&page))?;
    Ok(changed(&page, "Change dropped", "Left as it was.", None))
}
