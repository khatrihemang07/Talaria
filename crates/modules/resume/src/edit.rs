//! Changing a page: a line rewritten, taken out or swapped, and a change asked for in words.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, Change, ItemRef};

use crate::ask::{self, data, list, object, optional_text, text, words};
use crate::check;
use crate::draft::{self, Stretch};
use crate::make::about;
use crate::material::{self, Material};
use crate::model::{
    Content, Edit, HEADLINE, Highlight, Page, Preferred, Proposal, SUMMARY, Written,
};
use crate::run::Run;
use crate::sheet;
use crate::types::{ResumePageState, ResumeStretched};
use crate::undo::Changes;
use crate::wants::Want;

const INSTRUCTIONS: &str = "Change this resume as its owner asks, and nothing else. Give edits:
- to reword a line: its id in line, the new words in text.
- to take a line out: its id in line, text null.
- to add one: line null, the id of a highlight in highlight, the words in text.
Say only what the line's own highlight says: no new number, tool or claim, whatever is asked. \
Bold only as **this**. No em dashes, no stock phrases.
- names: every language, tool, framework, product, employer or client named in text.
- stretched: a skill they ask for, have not used, but that is close to one they have (from, \
exactly as listed) with why. It may stand in skill rows, and in the headline or summary only as \
something they can do, never in a line of their work.
- missing: each skill they ask for that is neither theirs nor close to one of theirs.";

const NOTHING: &str =
    "Nothing could be changed that way without saying more than your highlights do.";

const FULL: &str = "That does not fit on one page. Shorten it or take another line out.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    edits: Vec<Proposed>,
    stretched: Vec<Stretch>,
    missing: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    line: Option<String>,
    highlight: Option<String>,
    text: Option<String>,
    names: Vec<String>,
}

fn schema() -> Value {
    let edit = object(&[
        ("line", optional_text()),
        ("highlight", optional_text()),
        ("text", optional_text()),
        ("names", list(text())),
    ]);
    let stretch = object(&[("name", text()), ("from", text()), ("why", text())]);
    object(&[
        ("edits", list(edit)),
        ("stretched", list(stretch)),
        ("missing", list(text())),
    ])
}

/// The page's content with the edits made, fitted.
pub(crate) fn applied(mut content: Content, edits: &[Edit]) -> Result<Content, AppError> {
    for edit in edits {
        match (&edit.line, &edit.text) {
            (Some(id), text) => {
                if let Some(line) = content.lines.iter_mut().find(|l| &l.id == id) {
                    if let Some(text) = text {
                        line.wordings = vec![text.clone()];
                        line.pinned = true;
                        line.out = false;
                    } else {
                        line.out = true;
                        line.pinned = false;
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
    let pdf = sheet::pdf(&page)?;
    sheet::forget(run, &page.id);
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
    // It is drawn again when read, if it could not be written.
    let _ = sheet::write(run, &page.id, &pdf);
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
    if line == HEADLINE {
        return Err(AppError::validation(
            "The headline stays. Change it instead.",
        ));
    }
    let written = line_of(&mut content, line)?;
    written.out = true;
    written.pinned = false;
    one_page(&mut content)?;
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
    let same = |c: &Proposal| c.working && c.asked == asked;
    if page.change.as_ref().is_some_and(same) {
        return Ok(changed(
            &page,
            "Change asked for",
            "Writing the change.",
            None,
        ));
    }
    run.ctx.ai().ready()?;
    run.cancel(id);
    page.attempt += 1;
    page.change = Some(Proposal {
        asked,
        working: true,
        failed: None,
        edits: Vec::new(),
        note: None,
        stretched: Vec::new(),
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
            Ok(written) if written.edits.is_empty() => {
                change.failed = Some(written.note.unwrap_or_else(|| NOTHING.into()));
            }
            Ok(written) => {
                change.edits = written.edits;
                change.note = written.note;
                change.stretched = written.stretched;
            }
            Err(e) => change.failed = Some(e.message),
        }
        db.put(&page)
    });
    if kept.is_ok() {
        run.changed();
    }
}

/// A change as code allows it.
struct Allowed {
    edits: Vec<Edit>,
    /// One line about what was asked for and could not come in.
    note: Option<String>,
    stretched: Vec<ResumeStretched>,
}

/// What an edit's text may be, checked as the first writing was.
struct Checker<'a> {
    material: &'a Material,
    content: &'a Content,
    wants: Vec<Want>,
    stretched: Vec<String>,
    months: u32,
}

impl Checker<'_> {
    fn text(&self, line: Option<&Written>, edit: &Proposed, text: &str) -> Option<String> {
        let highlight = line.map_or(edit.highlight.as_ref(), |l| l.highlight.as_ref());
        if let Some(id) = highlight {
            let h = self.material.highlights.iter().find(|h| &h.id == id)?;
            let (stretched, names) = (&self.stretched, &edit.names);
            return draft::line_wordings(self.material, &self.wants, stretched, h, &[text], names)
                .pop();
        }
        // The headline, the summary and skill rows draw on all of the work.
        let line = line?;
        let text = check::bold(text);
        let kept = draft::overall_text(
            self.material,
            &self.wants,
            &self.stretched,
            self.months,
            &text,
            &edit.names,
        );
        let row = line.id != HEADLINE && line.id != SUMMARY;
        if kept.is_empty() || kept != text || row && !self.row(&text) {
            return None;
        }
        Some(if line.id == SUMMARY {
            draft::cut(&text)
        } else {
            text
        })
    }

    /// Whether a row lists only skills they have, or stretched ones.
    fn row(&self, text: &str) -> bool {
        let names = text.split_once(":** ").map_or(text, |r| r.1);
        names.split(", ").all(|name| {
            self.material.has_skill(name).is_some()
                || self
                    .stretched
                    .iter()
                    .any(|s| check::norm(s) == check::norm(name))
        })
    }

    /// The names asked for that are neither theirs nor stretched.
    fn refused(&self, answer: &Answer) -> Vec<String> {
        let mut words: Vec<String> = self
            .material
            .highlights
            .iter()
            .map(Highlight::facts)
            .collect();
        words.extend(self.material.skills.clone());
        words.extend(self.stretched.clone());
        for e in &self.material.entries {
            words.push(format!("{}\n{}\n{}", e.name, e.role, e.place));
        }
        let words = words.join("\n");
        let declared: Vec<String> = answer
            .edits
            .iter()
            .flat_map(|e| e.names.clone())
            .chain(answer.missing.clone())
            .collect();
        let mut out: Vec<String> = Vec::new();
        for name in draft::unshown(&declared, &words) {
            if !out.iter().any(|o| check::norm(o) == check::norm(name)) {
                out.push(name.chars().take(40).collect());
            }
        }
        out.truncate(5);
        out
    }
}

fn write(run: &Run, id: &str) -> Result<Allowed, AppError> {
    let (page, content) = made(run, id)?;
    let material = run.db(Material::read)?;
    let asked = page.change.as_ref().map_or("", |c| c.asked.as_str());
    let shown: Vec<Value> = std::iter::once(HEADLINE)
        .chain(content.shown.iter().map(|s| s.0.as_str()))
        .filter_map(|id| {
            let line = content.lines.iter().find(|l| l.id == id)?;
            Some(
                json!({"id": id, "under": line.under, "highlight": line.highlight,
                "text": sheet::wording(&content, id)}),
            )
        })
        .collect();
    let highlights: Vec<Value> = material.highlights.iter().map(material::told).collect();
    let mut prompt = String::new();
    data(&mut prompt, "lines", &shown);
    data(&mut prompt, "highlights", &highlights);
    data(&mut prompt, "skills", &material.skills);
    words(&mut prompt, "asked", asked);
    let (mut answer, _): (Answer, _) =
        run.ask(id, ask::request("change", INSTRUCTIONS, prompt, schema()))?;

    let mut stretched = content.stretched.clone();
    let proposed = std::mem::take(&mut answer.stretched);
    let brought: Vec<ResumeStretched> = draft::allowed_stretches(&material, proposed)
        .into_iter()
        .filter(|s| {
            !stretched
                .iter()
                .any(|o| check::norm(&o.name) == check::norm(&s.name))
        })
        .collect();
    stretched.extend(brought.clone());
    let today = run.local(run.now());
    let checker = Checker {
        material: &material,
        content: &content,
        // Wanted names count too, so that asking cannot slip one in.
        wants: content
            .named
            .iter()
            .map(|word| Want {
                text: word.clone(),
                must: false,
                word: word.clone(),
                named: true,
            })
            .collect(),
        stretched: stretched.into_iter().map(|s| s.name).collect(),
        months: material.months(today.get(..7).unwrap_or_default()),
    };
    let refused = checker.refused(&answer);
    let note = (!refused.is_empty()).then(|| {
        format!(
            "Nothing in your work shows {}. Tell Talaria about it first.",
            refused.join(" or ")
        )
    });
    let edits = answer.edits.iter().filter_map(|edit| {
        let line = match &edit.line {
            Some(id) => Some(checker.content.lines.iter().find(|l| &l.id == id)?),
            None => None,
        };
        let text = match &edit.text {
            Some(text) => Some(checker.text(line, edit, text)?),
            None if line.is_some_and(|l| l.id != HEADLINE) => None,
            None => return None,
        };
        Some(Edit {
            line: line.map(|l| l.id.clone()),
            highlight: line.map_or_else(|| edit.highlight.clone(), |l| l.highlight.clone()),
            text,
        })
    });
    Ok(Allowed {
        edits: edits.take(30).collect(),
        note,
        stretched: brought,
    })
}

pub(crate) fn keep_change(run: &Run, id: &str) -> Result<Change, AppError> {
    let (page, content) = made(run, id)?;
    let Some(change) = page.change.clone().filter(|c| !c.edits.is_empty()) else {
        return Err(AppError::validation("There is no change to keep."));
    };
    let mut content = applied(content, &change.edits)?;
    one_page(&mut content)?;
    // A stretched skill the change brought is listed only if it stands on the page.
    content.stretched.extend(change.stretched);
    let page_words: Vec<String> = std::iter::once(HEADLINE)
        .chain(content.shown.iter().map(|s| s.0.as_str()))
        .filter_map(|id| sheet::wording(&content, id).map(check::plain))
        .collect();
    let page_words = page_words.join("\n");
    content
        .stretched
        .retain(|s| check::names(&page_words, &s.name));
    keep(run, page, content, None, "Resume changed")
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
