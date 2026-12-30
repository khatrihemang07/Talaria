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
    Content, Edit, Group, HEADLINE, Highlight, Page, Part, Preferred, Proposal, SUMMARY, Written,
    tools_id,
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
Say only what the line's own highlights say: no new number, tool or claim, whatever is asked. A \
Technologies line lists only what was used at its entry. Bold only as **this**. No em dashes, no stock phrases.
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

/// The page's content with the edits made, fitted. The drawing shown while deciding and the page
/// that is kept both come from here.
pub(crate) fn applied(content: Content, edits: &[Edit]) -> Result<Content, AppError> {
    fitted(content, edits).map(|f| f.0)
}

/// [`applied`], and whether it is one page.
fn fitted(mut content: Content, edits: &[Edit]) -> Result<(Content, bool), AppError> {
    for edit in edits {
        match (&edit.line, &edit.text) {
            (Some(id), text) => {
                if let Some(line) = content.lines.iter_mut().find(|l| &l.id == id) {
                    if let Some(text) = text {
                        line.wordings = vec![text.clone()];
                        line.pinned = true;
                        line.out = false;
                        line.removed = false;
                    } else {
                        line.out = true;
                        line.pinned = false;
                        line.removed = true;
                    }
                }
            }
            (None, Some(text)) => add(&mut content, edit, text),
            (None, None) => {}
        }
    }
    let fits = sheet::settle(&mut content)?;
    Ok((content, fits))
}

/// The id a line added now would get.
fn next_id(content: &Content) -> String {
    format!("n{}", content.lines.len() + 1)
}

/// Puts a new line under its entry, and the entry on the page if it was not.
fn add(content: &mut Content, edit: &Edit, text: &str) {
    let Some(added) = &edit.added else {
        return;
    };
    let id = next_id(content);
    let entry = added.group.entry.clone();
    let on_page = |g: &Group| g.entry == entry;
    // An entry that comes back onto the page brings what was used there.
    let tools = entry.as_deref().map(tools_id);
    let new_tools = added
        .tools
        .as_ref()
        .zip(tools)
        .filter(|(_, tools)| !content.lines.iter().any(|l| &l.id == tools));
    if !content
        .sections
        .iter()
        .any(|s| s.blocks.iter().any(on_page))
    {
        let at = content
            .sections
            .iter()
            .position(|s| s.title == added.section);
        let at = at.unwrap_or_else(|| {
            content.sections.push(Part {
                title: added.section.clone(),
                blocks: Vec::new(),
            });
            content.sections.len() - 1
        });
        content.sections[at].blocks.push(added.group.clone());
    }
    let groups = content.sections.iter_mut().flat_map(|s| &mut s.blocks);
    if let Some(group) = groups.into_iter().find(|g| on_page(g)) {
        group.lines.push(id.clone());
        if let Some((_, tools)) = &new_tools {
            group.lines.insert(0, tools.clone());
        }
    }
    if let Some((text, tools)) = new_tools {
        content.lines.push(Written {
            id: tools,
            under: added.under.clone(),
            entry: entry.clone(),
            wordings: vec![text.clone()],
            ..Written::default()
        });
    }
    content.lines.push(Written {
        id,
        under: added.under.clone(),
        entry,
        highlights: edit.highlight.iter().cloned().collect(),
        highlight: edit.highlight.clone(),
        title: Some(added.title.clone()),
        wordings: vec![text.to_string()],
        pinned: true,
        bullet: true,
        ..Written::default()
    });
}

/// Whether the page holds all of `edits` on one page.
fn holds(content: &Content, edits: &[Edit]) -> Result<bool, AppError> {
    let (trial, fits) = fitted(content.clone(), edits)?;
    let new: Vec<String> = trial
        .lines
        .iter()
        .filter(|l| l.bullet && !content.lines.iter().any(|o| o.id == l.id))
        .map(|l| l.id.clone())
        .collect();
    let shown = |id: &str| id == HEADLINE || trial.shown.iter().any(|s| s.0 == id);
    let all = edits
        .iter()
        .filter(|e| e.text.is_some())
        .filter_map(|e| e.line.as_deref())
        .chain(new.iter().map(String::as_str))
        .all(shown);
    Ok(fits && all)
}

/// The edits that change the page and fit on it: lines taken out first, as they make room, then
/// as many of the rest, in turn, as there is room for.
fn fitting(content: &Content, edits: Vec<Edit>) -> Result<Vec<Edit>, AppError> {
    let shown = |id: &str| id == HEADLINE || content.shown.iter().any(|s| s.0 == id);
    let mut edits: Vec<Edit> = edits
        .into_iter()
        .filter(|e| match (&e.line, &e.text) {
            (Some(id), Some(text)) => !shown(id) || sheet::wording(content, id) != Some(text),
            (Some(id), None) => shown(id),
            (None, text) => text.is_some() && e.added.is_some(),
        })
        .collect();
    edits.sort_by_key(|e| e.text.is_some());
    if holds(content, &edits)? {
        return Ok(edits);
    }
    let (mut fits, mut over) = (0, edits.len());
    while over - fits > 1 {
        let middle = usize::midpoint(fits, over);
        if holds(content, &edits[..middle])? {
            fits = middle;
        } else {
            over = middle;
        }
    }
    edits.truncate(fits);
    Ok(edits)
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
    let message = page
        .content
        .as_ref()
        .map_or_else(|| "Saved.".into(), |was| saved(was, &content));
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
                // One wording of a highlight at a time.
                for highlight in preferred.rests_on() {
                    changes.unprefer(highlight)?;
                }
                changes.put(preferred)?;
            }
            changes.token()
        })
    })?;
    // It is drawn again when read, if it could not be written.
    let _ = sheet::write(run, &page.id, &pdf);
    Ok(changed(&page, title, &message, Some(token)))
}

/// How much of a line names it in a message.
const NAMED: usize = 30;

/// What is said of a changed page. A line that was on it, was not taken out and is not on it now
/// has been pushed off for room, and is named.
fn saved(was: &Content, now: &Content) -> String {
    let gone: Vec<String> = was
        .shown
        .iter()
        .filter(|(id, _)| !now.shown.iter().any(|s| &s.0 == id))
        .filter(|(id, _)| {
            now.lines
                .iter()
                .any(|l| &l.id == id && !l.out && !l.is_tools())
        })
        .filter_map(|(id, _)| sheet::wording(was, id))
        .map(|words| {
            let words = check::plain(words);
            match words.char_indices().nth(NAMED) {
                Some((end, _)) => format!("“{}…”", words[..end].trim_end()),
                None => format!("“{words}”"),
            }
        })
        .collect();
    match gone.as_slice() {
        [] => "Saved.".into(),
        // A notice is two lines at most, so where the line went is said before its words.
        [one] => format!("Saved. Moved to Lines that did not fit: {one}"),
        many => format!(
            "Saved. {} lines moved to Lines that did not fit: {}",
            many.len(),
            many.join(", ")
        ),
    }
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
    written.removed = false;
    // The user's words, unchecked, and theirs for these highlights from now on.
    let rests_on = written.rests_on();
    let preferred = rests_on.first().map(|id| Preferred {
        id: id.clone(),
        text,
        highlights: if rests_on.len() > 1 {
            rests_on.to_vec()
        } else {
            Vec::new()
        },
    });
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
    written.removed = true;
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
    written.removed = false;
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
                let why = if written.too_long { FULL } else { NOTHING };
                change.failed = Some(written.note.unwrap_or_else(|| why.into()));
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
    /// Something was left out only for lack of room.
    too_long: bool,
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
        let rests_on = match line {
            Some(line) => line.rests_on(),
            None => edit.highlight.as_slice(),
        };
        if !rests_on.is_empty() {
            let held: Vec<&Highlight> = rests_on
                .iter()
                .filter_map(|id| self.material.highlight(id))
                .collect();
            if held.is_empty() {
                return None;
            }
            let (stretched, names) = (&self.stretched, &edit.names);
            let material = self.material;
            return draft::line_wordings(material, &self.wants, stretched, &held, &[text], names)
                .pop();
        }
        if let Some(line) = line.filter(|l| l.is_tools()) {
            return self.tools(line, text);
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

    /// A line of what was used, if it lists only what may stand at its entry.
    fn tools(&self, line: &Written, text: &str) -> Option<String> {
        let text = check::bold(text);
        let listed = text.strip_prefix("**Technologies:** ")?;
        let names: Vec<String> = listed.split(", ").map(Into::into).collect();
        let held = draft::tool_names(self.material, line.entry.as_deref()?, &names);
        (held.len() == names.len()).then_some(text)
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
                "highlights": line.rests_on(), "text": sheet::wording(&content, id)}),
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
                terms: Vec::new(),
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
        let highlight = line.map_or_else(|| edit.highlight.clone(), |l| l.highlight.clone());
        let added = line
            .is_none()
            .then(|| {
                let h = material
                    .highlights
                    .iter()
                    .find(|h| Some(&h.id) == highlight.as_ref());
                draft::added(&material, h?)
            })
            .flatten();
        Some(Edit {
            line: line.map(|l| l.id.clone()),
            highlight,
            text,
            added,
        })
    });
    let edits: Vec<Edit> = edits.take(30).collect();
    let asked_for = edits.len();
    let edits = fitting(&content, edits)?;
    Ok(Allowed {
        too_long: edits.len() < asked_for,
        edits,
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
