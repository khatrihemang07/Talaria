//! Everything that changes something.

use std::fs;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{AppError, Change, ItemRef, Tell};

use crate::check;
use crate::edit;
use crate::make::{self, about};
use crate::material::Material;
use crate::material::skills;
use crate::model::is_date;
use crate::model::{
    About, Dismissed, Entry, Highlight, Kind, Page, Preferred, Skill, Strike, Telling,
};
use crate::repo;
use crate::run::{INTERRUPTED, Run, entry_name};
use crate::sheet;
use crate::store::{Db, private};
use crate::tell;
use crate::types::{
    ResumeAbout, ResumeEntryInput, ResumeEstimateInput, ResumeHighlightInput, ResumeIdInput,
    ResumeIdsInput, ResumeKindInput, ResumeLineIdInput, ResumeLineInput, ResumeMark,
    ResumePageState, ResumeSayInput, ResumeSkillInput, ResumeStrikeInput, ResumeSwapInput,
    ResumeTailorInput, ResumeTellInput, ResumeTellingState,
};
use crate::undo::{Changes, revert};
use crate::views;

const TOLD: usize = 20_000;
const FILE: usize = 10 * 1024 * 1024;

fn change(
    message: impl Into<String>,
    title: &str,
    detail: impl Into<String>,
    item: Option<&str>,
    undo: Option<String>,
) -> Change {
    Change {
        message: message.into(),
        undo,
        title: title.into(),
        detail: detail.into(),
        item: item.map(|id| ItemRef::new("resume", id)),
    }
}

/// Does `work` in one piece, keeping what undoes it.
fn changing<T>(
    run: &Run,
    work: impl FnOnce(&mut Changes<'_>) -> Result<T, AppError>,
) -> Result<(T, String), AppError> {
    let done = run.db(|db| {
        db.atomic(|| {
            let mut changes = Changes::new(db);
            let value = work(&mut changes)?;
            Ok((value, changes.token()?))
        })
    })?;
    run.changed();
    Ok(done)
}

fn trimmed(text: &str, most: usize) -> String {
    text.trim().chars().take(most).collect()
}

fn required(text: &str, most: usize, say: &str) -> Result<String, AppError> {
    let text = trimmed(text, most);
    if text.is_empty() {
        Err(AppError::validation(say))
    } else {
        Ok(text)
    }
}

fn month(value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
        return Ok(None);
    };
    let shaped = is_date(&value);
    if shaped {
        Ok(Some(value))
    } else {
        Err(AppError::validation(
            "Give a month such as 2025-08, or a year.",
        ))
    }
}

/// Checks a repository's folder as typed, unless the work is invented.
fn folder(run: &Run, typed: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(typed) = typed.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    if !run.setup.invented {
        repo::folder(typed, &run.setup.home, run.ctx.data_dir())?;
    }
    Ok(Some(typed.to_string()))
}

/// A telling with its file kept, ready to be worked on; `failed` when AI cannot be asked now.
fn told(run: &Run, mut telling: Telling, file: Option<Vec<u8>>) -> Result<Telling, AppError> {
    if let Some(why) = tell::blocked(run) {
        telling.state = ResumeTellingState::Failed;
        telling.answer = why;
    }
    if let (Some(data), Some(path)) = (file, tell::given(run, &telling)) {
        let failed = |e| AppError::io("That file could not be kept.", e);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        fs::write(&path, data).map_err(failed)?;
        private(&path);
    }
    run.db(|db| db.put(&telling))?;
    run.changed();
    Ok(telling)
}

fn blank_telling(run: &Run, text: String) -> Result<Telling, AppError> {
    Ok(Telling {
        id: run.db(|db| db.new_id('t'))?,
        at: run.now(),
        text,
        entry: None,
        highlight: None,
        gap: None,
        repo: None,
        file: None,
        state: ResumeTellingState::Working,
        answer: String::new(),
        entries: Vec::new(),
        attempt: 1,
        changes: Vec::new(),
    })
}

/// Starts the work of a stored telling, and says how its action reads.
fn working(run: &Arc<Run>, telling: &Telling) -> Result<Change, AppError> {
    let detail = if telling.repo.is_some() {
        "a repository".to_string()
    } else {
        match &telling.entry {
            Some(entry) => run.db(|db| Ok(entry_name(db, entry)))?,
            None => String::new(),
        }
    };
    let message = if telling.state == ResumeTellingState::Failed {
        telling.answer.clone()
    } else {
        tell::start(run, telling.id.clone(), telling.attempt)?;
        "Told. Talaria is taking it in.".into()
    };
    let token = run.db(|db| tell::token(db, &telling.id, telling.attempt))?;
    Ok(change(
        message,
        "Told about your work",
        detail,
        telling.entry.as_deref(),
        Some(token),
    ))
}

fn tell(run: &Arc<Run>, input: ResumeTellInput) -> Result<Change, AppError> {
    let text = input.text.trim().to_string();
    if text.chars().count() > TOLD {
        return Err(AppError::validation("Tell it in smaller parts."));
    }
    let repo = folder(run, input.repo.as_deref())?;
    let file = match input.file {
        None => None,
        Some(file) => {
            let name = trimmed(file.name.rsplit('/').next().unwrap_or_default(), 100);
            let ending = name.rsplit('.').next().unwrap_or_default().to_lowercase();
            if !["pdf", "txt", "md"].contains(&ending.as_str()) {
                return Err(AppError::validation("Choose a PDF, text or Markdown file."));
            }
            let data = STANDARD
                .decode(file.data)
                .map_err(|_| AppError::validation("That file did not arrive whole."))?;
            if data.len() > FILE {
                return Err(AppError::validation("A file can be 10 MB at most."));
            }
            Some((name, data))
        }
    };
    if text.is_empty() && repo.is_none() && file.is_none() {
        return Err(AppError::validation("Say something about your work first."));
    }
    run.db(|db| {
        if let Some(id) = &input.entry {
            db.get::<Entry>(id)?;
        }
        if let Some(id) = &input.highlight {
            db.get::<Highlight>(id)?;
        }
        Ok(())
    })?;
    let mut telling = blank_telling(run, text)?;
    telling.entry = match (input.entry, &input.highlight) {
        (None, Some(id)) => Some(run.db(|db| db.get::<Highlight>(id))?.entry),
        (entry, _) => entry,
    };
    telling.highlight = input.highlight;
    telling.gap = input.gap;
    telling.repo.clone_from(&repo);
    telling.file = file.as_ref().map(|f| f.0.clone());
    // Part of the telling, so that taking it back forgets the folder too.
    if let (Some(repo), Some(id)) = (repo, &telling.entry) {
        telling.changes = run.db(|db| {
            db.atomic(|| {
                let mut changes = Changes::new(db);
                let mut entry = db.get::<Entry>(id)?;
                entry.repo = Some(repo);
                changes.put(&entry)?;
                Ok(changes.list)
            })
        })?;
    }
    let telling = told(run, telling, file.map(|f| f.1))?;
    working(run, &telling)
}

/// A telling that was never taken in goes for good, with its file.
fn remove_telling(run: &Run, id: &str) -> Result<Change, AppError> {
    let file = run.db(|db| {
        db.atomic(|| {
            let telling = db.get::<Telling>(id)?;
            revert(db, &telling.changes)?;
            let file = tell::given(run, &telling);
            db.delete::<Telling>(id)?;
            Ok(file)
        })
    })?;
    if let Some(file) = file {
        // Left behind, it is only clutter.
        let _ = fs::remove_file(file);
    }
    run.changed();
    Ok(change("Removed.", "Telling removed", "", None, None))
}

fn take_back_telling(run: &Run, id: &str, attempt: Option<u32>) -> Result<Change, AppError> {
    let telling = run.db(|db| db.find::<Telling>(id))?;
    let current = |t: &Telling| attempt.is_none_or(|a| a == t.attempt);
    if telling.is_some_and(|t| t.state == ResumeTellingState::Failed && current(&t)) {
        return remove_telling(run, id);
    }
    let left = run.db(|db| {
        db.atomic(|| {
            let mut telling = db.get::<Telling>(id)?;
            if telling.state == ResumeTellingState::Undone
                || attempt.is_some_and(|a| a != telling.attempt)
            {
                return Err(AppError::not_found("That was taken back already."));
            }
            let left = revert(db, &telling.changes)?;
            telling.changes.clear();
            telling.state = ResumeTellingState::Undone;
            telling.answer = if left.is_empty() {
                "Taken back.".into()
            } else {
                format!(
                    "Taken back, except what you changed since: {}.",
                    left.join(", ")
                )
            };
            db.put(&telling)?;
            Ok(telling.answer)
        })
    })?;
    run.cancel(id);
    run.changed();
    Ok(change(left, "Telling taken back", "", None, None))
}

fn tell_again(run: &Arc<Run>, id: &str) -> Result<Change, AppError> {
    let mut telling = run.db(|db| db.get::<Telling>(id))?;
    if !matches!(
        telling.state,
        ResumeTellingState::Failed | ResumeTellingState::Undone
    ) {
        return Err(AppError::validation("That has been taken in already."));
    }
    run.ctx.ai().ready()?;
    telling.state = ResumeTellingState::Working;
    telling.answer.clear();
    telling.attempt += 1;
    run.db(|db| db.put(&telling))?;
    run.changed();
    working(run, &telling)
}

/// Reads an entry's repository again.
fn update(run: &Arc<Run>, id: &str) -> Result<Change, AppError> {
    let entry = run.db(|db| db.get::<Entry>(id))?;
    let repo = folder(run, entry.repo.as_deref())?
        .ok_or_else(|| AppError::validation("Give its repository's folder first."))?;
    let reading = run.db(|db| {
        Ok(db
            .all::<Telling>()?
            .iter()
            .any(|t| t.state == ResumeTellingState::Working && t.entry.as_deref() == Some(id)))
    })?;
    if reading {
        return Err(AppError::validation("It is being read already."));
    }
    run.ctx.ai().ready()?;
    let mut telling = blank_telling(run, String::new())?;
    telling.entry = Some(entry.id);
    telling.repo = Some(repo);
    let telling = told(run, telling, None)?;
    working(run, &telling)
}

fn entry_save(run: &Run, input: ResumeEntryInput) -> Result<Change, AppError> {
    let name = required(&input.name, 100, "Give it a name.")?;
    let start = month(input.start)?;
    let end = if input.current {
        None
    } else {
        month(input.end)?
    };
    // Where either is only a year, the years are compared.
    if let (Some(start), Some(end)) = (&start, &end) {
        let both = start.len().min(end.len());
        if end.get(..both) < start.get(..both) {
            return Err(AppError::validation("The end cannot be before the start."));
        }
    }
    let repo = folder(run, input.repo.as_deref())?;
    let added = input.id.is_none();
    let (id, token) = changing(run, |changes| {
        let db = changes.db;
        let (id, repo_read) = match &input.id {
            Some(id) => (id.clone(), db.get::<Entry>(id)?.repo_read),
            None => (db.new_id('e')?, None),
        };
        changes.put(&Entry {
            id: id.clone(),
            kind: input.kind,
            name: name.clone(),
            role: trimmed(&input.role, 100),
            place: trimmed(&input.place, 100),
            start,
            end,
            current: input.current,
            link: trimmed(&input.link, 200),
            repo,
            repo_read,
            // The user's own from here on.
            found: false,
        })?;
        Ok(id)
    })?;
    let title = if added {
        "Entry added"
    } else {
        "Entry changed"
    };
    Ok(change("Saved.", title, name, Some(&id), Some(token)))
}

fn forget_highlight(changes: &mut Changes<'_>, id: &str) -> Result<(), AppError> {
    changes.delete::<Highlight>(id)?;
    if changes.db.find::<Preferred>(id)?.is_some() {
        changes.delete::<Preferred>(id)?;
    }
    Ok(())
}

fn entry_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let (name, token) = changing(run, |changes| {
        let entry = changes.db.get::<Entry>(id)?;
        for h in changes.db.all::<Highlight>()? {
            if h.entry == id {
                forget_highlight(changes, &h.id)?;
            }
        }
        // Last, so that undo puts it back first.
        changes.delete::<Entry>(id)?;
        Ok(entry.name)
    })?;
    Ok(change("Removed.", "Entry removed", name, None, Some(token)))
}

/// A change to one highlight, named in Activity by its entry.
fn highlight(
    run: &Run,
    id: &str,
    title: &str,
    message: &str,
    edit: impl FnOnce(&mut Highlight) -> Result<(), AppError>,
) -> Result<Change, AppError> {
    let ((entry, name), token) = changing(run, |changes| {
        let mut h = changes.db.get::<Highlight>(id)?;
        edit(&mut h)?;
        changes.highlight(&h)?;
        Ok((h.entry.clone(), entry_name(changes.db, &h.entry)))
    })?;
    Ok(change(message, title, name, Some(&entry), Some(token)))
}

fn highlight_save(run: &Run, input: ResumeHighlightInput) -> Result<Change, AppError> {
    let mut title = trimmed(&input.title, 100);
    let did = trimmed(&input.did, 600);
    // A page is written from what was done, and never prints a title.
    if did.is_empty() {
        return Err(AppError::validation("Say what you did."));
    }
    if title.is_empty() {
        title = trimmed(&did, 60);
    }
    let many = |list: Vec<String>, most: usize| -> Vec<String> {
        list.iter()
            .map(|s| trimmed(s, most))
            .filter(|s| !s.is_empty())
            .take(30)
            .collect()
    };
    let added = input.id.is_none();
    let ((entry, name), token) = changing(run, |changes| {
        let db = changes.db;
        let entry = db.get::<Entry>(&input.entry)?;
        let old = input
            .id
            .as_ref()
            .map(|id| db.get::<Highlight>(id))
            .transpose()?;
        let id = match &old {
            Some(old) => old.id.clone(),
            None => db.new_id('h')?,
        };
        changes.highlight(&Highlight {
            id,
            entry: entry.id.clone(),
            title,
            before: trimmed(&input.before, 600),
            did,
            with: many(input.with, 40),
            result: trimmed(&input.result, 600),
            details: many(input.details, 600),
            // The sample line was of the old words.
            reads_as: String::new(),
            question: old.as_ref().and_then(|o| o.question.clone()),
            estimate: old.as_ref().and_then(|o| o.estimate.clone()),
            mark: ResumeMark::None,
            suggestion: None,
            asked: old.as_ref().is_some_and(|o| o.asked),
        })?;
        Ok((entry.id, entry.name))
    })?;
    let title = if added {
        "Highlight added"
    } else {
        "Highlight changed"
    };
    Ok(change("Saved.", title, name, Some(&entry), Some(token)))
}

fn highlight_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let ((entry, name), token) = changing(run, |changes| {
        let h = changes.db.get::<Highlight>(id)?;
        forget_highlight(changes, id)?;
        Ok((h.entry.clone(), entry_name(changes.db, &h.entry)))
    })?;
    Ok(change(
        "Removed.",
        "Highlight removed",
        name,
        Some(&entry),
        Some(token),
    ))
}

/// Looked at: nothing to read later, and safe twice.
fn seen(run: &Run, ids: &[String]) -> Result<Change, AppError> {
    run.db(|db| {
        for id in ids {
            if let Some(mut h) = db.find::<Highlight>(id)?
                && matches!(h.mark, ResumeMark::New | ResumeMark::Changed)
            {
                h.mark = ResumeMark::None;
                db.put(&h)?;
            }
        }
        Ok(())
    })?;
    run.changed();
    Ok(change("", "Looked at", "", None, None))
}

/// Keeps or drops what a repository suggested.
fn suggestions(run: &Run, ids: &[String], keep: bool) -> Result<Change, AppError> {
    let (entries, token) = changing(run, |changes| {
        let db = changes.db;
        let mut entries: Vec<String> = Vec::new();
        for id in ids {
            let mut h = db.get::<Highlight>(id)?;
            match (h.mark, keep) {
                (ResumeMark::Suggested, true) => h.mark = ResumeMark::None,
                (ResumeMark::Suggested, false) => {
                    forget_highlight(changes, id)?;
                }
                (ResumeMark::Outdated, keep) => {
                    if keep && let Some(now) = h.suggestion.clone() {
                        h.did = now;
                        h.result.clear();
                        h.reads_as.clear();
                    }
                    h.mark = ResumeMark::None;
                    h.suggestion = None;
                }
                _ => return Err(AppError::validation("That is not waiting for a decision.")),
            }
            let name = entry_name(db, &h.entry);
            // A dropped one is gone; anything else is kept as it is now.
            if db.find::<Highlight>(id)?.is_some() {
                changes.highlight(&h)?;
            } else if db.find::<Entry>(&h.entry)?.is_some_and(|e| e.found)
                && !db.all::<Highlight>()?.iter().any(|x| x.entry == h.entry)
            {
                // The reading made the entry and nothing of it is kept.
                changes.delete::<Entry>(&h.entry)?;
            }
            if !entries.contains(&name) {
                entries.push(name);
            }
        }
        if entries.is_empty() {
            return Err(AppError::validation("Choose what to decide on."));
        }
        Ok(entries)
    })?;
    let (message, title) = if keep {
        ("Kept.", "Suggestions kept")
    } else {
        ("Dropped.", "Suggestions dropped")
    };
    Ok(change(
        message,
        title,
        entries.join(", "),
        None,
        Some(token),
    ))
}

fn about_save(run: &Run, input: ResumeAbout) -> Result<Change, AppError> {
    let ((), token) = changing(run, |changes| {
        changes.put(&About {
            id: "about".into(),
            name: trimmed(&input.name, 100),
            title: trimmed(&input.title, 100),
            place: trimmed(&input.place, 100),
            email: trimmed(&input.email, 200),
            phone: trimmed(&input.phone, 50),
            links: input
                .links
                .iter()
                .map(|l| trimmed(l, 200))
                .filter(|l| !l.is_empty())
                .take(6)
                .collect(),
        })
    })?;
    Ok(change("Saved.", "About you changed", "", None, Some(token)))
}

fn skill_save(run: &Run, name: &str) -> Result<Change, AppError> {
    let name = required(name, 100, "Name the skill.")?;
    if name.chars().count() > 40 {
        return Err(AppError::validation(
            "A skill can be 40 characters at most.",
        ));
    }
    let id = check::norm(&name);
    // Told or shown by a highlight, it is listed already.
    if run.db(skills)?.iter().any(|s| check::norm(&s.0) == id) {
        return Err(AppError::validation("You have that skill listed."));
    }
    let ((), token) = changing(run, |changes| {
        changes.put(&Skill {
            id: id.clone(),
            name: name.clone(),
        })
    })?;
    Ok(change("Added.", "Skill added", name, None, Some(token)))
}

fn skill_remove(run: &Run, name: &str) -> Result<Change, AppError> {
    let id = check::norm(name);
    let (name, token) = changing(run, |changes| {
        let skill = changes.db.get::<Skill>(&id)?;
        changes.delete::<Skill>(&id)?;
        Ok(skill.name)
    })?;
    Ok(change("Removed.", "Skill removed", name, None, Some(token)))
}

fn skill_strike(run: &Run, name: &str, struck: bool) -> Result<Change, AppError> {
    let name = required(name, 40, "Name the skill.")?;
    let id = check::norm(&name);
    // What was said of it, from the latest page that listed it.
    let said = views::skill_list(run)?
        .stretched
        .into_iter()
        .find(|s| check::norm(&s.name) == id);
    // Pages that list it lose it at once, drawn before anything is kept. What Auto Apply was given
    // is a record and stays.
    let (before, mut pages) = run.db(|db| Ok((Material::read(db)?.print(), db.all::<Page>()?)))?;
    let mut drawn = Vec::new();
    for page in &mut pages {
        let Some(content) = page.content.as_mut().filter(|_| struck && !page.taken) else {
            continue;
        };
        if sheet::strike(content, std::slice::from_ref(&name)) {
            sheet::one_page(content)?;
            drawn.push((page.id.clone(), sheet::pdf(page)?));
        }
    }
    let ((), token) = changing(run, |changes| {
        if struck {
            let (from, why) = said
                .as_ref()
                .map(|s| (s.from.clone(), s.why.clone()))
                .unwrap_or_default();
            changes.put(&Strike {
                id: id.clone(),
                name: name.clone(),
                from,
                why,
            })?;
        } else {
            changes.delete::<Strike>(&id)?;
        }
        let after = Material::read(changes.db)?.print();
        for mut page in pages {
            let was = changes.db.find::<Page>(&page.id)?;
            // One changed meanwhile is left as it is.
            let same = was
                .as_ref()
                .is_some_and(|w| w.attempt == page.attempt && w.made == page.made);
            if !same {
                continue;
            }
            let ours = drawn.iter().any(|(id, _)| *id == page.id);
            let current = page.content.as_mut().filter(|c| c.print == before);
            let fresh = current.is_some();
            if let Some(content) = current {
                // Striking is no news for a page that no longer lists it.
                content.print.clone_from(&after);
            }
            if ours || fresh {
                changes.put(&page)?;
            }
        }
        Ok(())
    })?;
    for (id, pdf) in &drawn {
        sheet::forget(run, id);
        // It is drawn again when read, if it could not be written.
        let _ = sheet::write(run, id, pdf);
    }
    let (message, title) = if struck {
        ("It is off your pages.", "Skill struck")
    } else {
        ("It may be listed again.", "Skill allowed again")
    };
    Ok(change(message, title, name, None, Some(token)))
}

fn kind_save(run: &Run, input: ResumeKindInput) -> Result<Change, AppError> {
    let name = required(&input.name, 100, "Name the kind of role.")?;
    let added = input.id.is_none();
    let (renamed, token) = changing(run, |changes| {
        let mut renamed = None;
        let there = changes.db.all::<Kind>()?.into_iter().any(|k| {
            Some(&k.id) != input.id.as_ref() && k.name.to_lowercase() == name.to_lowercase()
        });
        if there {
            return Err(AppError::validation(
                "There is a kind of role with that name already.",
            ));
        }
        let id = match &input.id {
            Some(id) => changes.db.get::<Kind>(id)?.id,
            None => changes.db.new_id('k')?,
        };
        if let Some(mut page) = changes
            .db
            .all::<Page>()?
            .into_iter()
            .find(|p| p.kind.as_ref() == Some(&id) && p.name != name)
        {
            page.name.clone_from(&name);
            changes.put(&page)?;
            renamed = Some(page.id);
        }
        changes.put(&Kind {
            id,
            name: name.clone(),
            about: trimmed(&input.about, 2000),
        })?;
        Ok(renamed)
    })?;
    // Its PDF carries the old name.
    if let Some(id) = renamed {
        sheet::forget(run, &id);
    }
    let title = if added {
        "Kind of role added"
    } else {
        "Kind of role changed"
    };
    Ok(change("Saved.", title, name, None, Some(token)))
}

/// Takes pages away with their PDFs, each with the Activity entry still saying it is being made.
fn forget_pages(run: &Run, pages: &[(String, Option<String>)]) {
    for (id, being_made) in pages {
        run.cancel(id);
        if let Some(token) = being_made {
            run.reword(token, "Resume not made", false);
        }
        sheet::forget(run, id);
    }
}

fn kind_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let ((name, pages), token) = changing(run, |changes| {
        let kind = changes.db.get::<Kind>(id)?;
        let mut pages = Vec::new();
        for page in changes.db.all::<Page>()? {
            if page.kind.as_deref() == Some(id) {
                changes.delete::<Page>(&page.id)?;
                pages.push((page.id, page.undo));
            }
        }
        changes.delete::<Kind>(id)?;
        Ok((kind.name, pages))
    })?;
    forget_pages(run, &pages);
    Ok(change(
        "Removed.",
        "Kind of role removed",
        name,
        None,
        Some(token),
    ))
}

/// Refuses to start a page that could not be made.
fn can_make(run: &Run) -> Result<(), AppError> {
    if let Some(why) = run.db(views::missing_work)? {
        return Err(AppError::validation(why));
    }
    run.ctx.ai().ready()
}

/// Stores a page as being made and starts on it.
fn making(run: &Arc<Run>, mut page: Page, message: &str) -> Result<Change, AppError> {
    if page.state == ResumePageState::Making && page.attempt > 0 {
        return Err(AppError::validation("That resume is being made already."));
    }
    make::queue(&mut page);
    page.undo = None;
    let ((), token) = changing(run, |changes| changes.put(&page))?;
    // So that the entry can be reworded however the work ends.
    page.undo = Some(token.clone());
    run.db(|db| db.put(&page))?;
    // Nobody is told how it goes: the user watches the page itself.
    make::start(
        run,
        page.id.clone(),
        page.attempt,
        Some(token.clone()),
        Tell::default(),
    )?;
    Ok(change(
        message,
        "Resume being made",
        about(&page),
        Some(&page.id),
        Some(token),
    ))
}

fn make_general(run: &Arc<Run>, role: &str) -> Result<Change, AppError> {
    can_make(run)?;
    let (role, page) = run.db(|db| {
        let page = db
            .all::<Page>()?
            .into_iter()
            .find(|p| p.kind.as_deref() == Some(role));
        Ok((db.get::<Kind>(role)?, page))
    })?;
    let page = match page {
        Some(page) => page,
        None => Page {
            kind: Some(role.id),
            ..make::page(run, role.name)?
        },
    };
    making(run, page, "Making it.")
}

fn tailor(run: &Arc<Run>, input: ResumeTailorInput) -> Result<Change, AppError> {
    let posting = required(&input.posting, 30_000, "Paste the posting.")?;
    can_make(run)?;
    let page = Page {
        company: trimmed(&input.company, 80),
        posting: Some(posting),
        ..make::page(run, trimmed(&input.title, 100))?
    };
    making(run, page, "Tailoring it.")
}

fn make_again(run: &Arc<Run>, id: &str) -> Result<Change, AppError> {
    can_make(run)?;
    let page = run.db(|db| db.get::<Page>(id))?;
    making(run, page, "Making it again.")
}

fn page_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    let ((detail, being_made), token) = changing(run, |changes| {
        let page = changes.db.get::<Page>(id)?;
        changes.delete::<Page>(id)?;
        Ok((about(&page), page.undo))
    })?;
    forget_pages(run, &[(id.to_string(), being_made)]);
    Ok(change(
        "Removed.",
        "Resume removed",
        detail,
        None,
        Some(token),
    ))
}

/// Puts the PDF into the user's own documents. A taken name gets a number.
fn page_save(run: &Run, id: &str) -> Result<Change, AppError> {
    let page = run.db(|db| db.get::<Page>(id))?;
    let bytes = sheet::kept(run, &page)?;
    let folder = if run.setup.invented {
        run.ctx.data_dir().join("Documents")
    } else {
        run.setup.home.join("Documents").join("Talaria")
    };
    let name = sheet::save(&folder, &sheet::title(&page), &bytes)
        .map_err(|e| AppError::io("The PDF could not be saved.", e))?;
    Ok(change(
        format!("Saved to Documents/Talaria as {name}."),
        "Resume saved",
        about(&page),
        None,
        None,
    ))
}

fn gap_dismiss(run: &Run, id: &str) -> Result<Change, AppError> {
    let ((), token) = changing(run, |changes| {
        views::gap(changes.db, id)?
            .ok_or_else(|| AppError::not_found("That is not listed any more."))?;
        changes.put(&Dismissed { id: id.into() })
    })?;
    Ok(change(
        "It will not come back.",
        "Gap dismissed",
        "",
        None,
        Some(token),
    ))
}

pub(crate) fn act(run: &Arc<Run>, name: &str, input: Value) -> Result<Change, AppError> {
    let id = |input: Value| read::<ResumeIdInput>(input).map(|i| i.id);
    let ids = |input: Value| read::<ResumeIdsInput>(input).map(|i| i.ids);
    match name {
        "tell" => tell(run, read::<ResumeTellInput>(input)?),
        "telling_undo" => take_back_telling(run, &id(input)?, None),
        "telling_again" => tell_again(run, &id(input)?),
        "entry_save" => entry_save(run, read(input)?),
        "entry_remove" => entry_remove(run, &id(input)?),
        "entry_update" => update(run, &id(input)?),
        "highlight_save" => highlight_save(run, read(input)?),
        "highlight_remove" => highlight_remove(run, &id(input)?),
        "highlight_seen" => seen(run, &ids(input)?),
        "suggestion_keep" => suggestions(run, &ids(input)?, true),
        "suggestion_drop" => suggestions(run, &ids(input)?, false),
        "question_skip" => highlight(run, &id(input)?, "Question skipped", "Skipped.", |h| {
            h.question = None;
            h.asked = true;
            Ok(())
        }),
        "estimate_accept" => {
            let input: ResumeEstimateInput = read(input)?;
            let text = required(&input.text, 200, "Say what the number is.")?;
            highlight(run, &input.id, "Estimate accepted", "Accepted.", |h| {
                let estimate = h
                    .estimate
                    .as_mut()
                    .ok_or_else(|| AppError::not_found("There is no estimate there."))?;
                // The working explains the number suggested, and no other.
                if estimate.text.trim() != text {
                    estimate.working = "Your own number".into();
                }
                estimate.text = text;
                estimate.accepted = true;
                Ok(())
            })
        }
        "estimate_drop" => highlight(run, &id(input)?, "Estimate dropped", "Dropped.", |h| {
            h.estimate = None;
            Ok(())
        }),
        "about_save" => about_save(run, read(input)?),
        "skill_save" => skill_save(run, &read::<ResumeSkillInput>(input)?.name),
        "skill_remove" => skill_remove(run, &read::<ResumeSkillInput>(input)?.name),
        "skill_strike" => {
            let input: ResumeStrikeInput = read(input)?;
            skill_strike(run, &input.name, input.struck)
        }
        "kind_save" => kind_save(run, read(input)?),
        "kind_remove" => kind_remove(run, &id(input)?),
        "make" => make_general(run, &id(input)?),
        "tailor" => tailor(run, read(input)?),
        "make_again" => make_again(run, &id(input)?),
        "page_remove" => page_remove(run, &id(input)?),
        "page_save" => page_save(run, &id(input)?),
        "line_save" => {
            let input: ResumeLineInput = read(input)?;
            edit::line_save(run, &input.id, &input.line, &input.text)
        }
        "line_remove" => {
            let input: ResumeLineIdInput = read(input)?;
            edit::line_remove(run, &input.id, &input.line)
        }
        "line_use" => {
            let input: ResumeSwapInput = read(input)?;
            edit::line_use(run, &input.id, &input.line, input.instead.as_deref())
        }
        "change_say" => {
            let input: ResumeSayInput = read(input)?;
            edit::say(run, &input.id, &input.text)
        }
        "change_keep" => edit::keep_change(run, &id(input)?),
        "change_drop" => edit::drop_change(run, &id(input)?),
        "gap_dismiss" => gap_dismiss(run, &id(input)?),
        _ => Err(AppError::not_found(format!("Resume cannot {name}."))),
    }
}

/// A page that was being made or changed when it was last kept, with no work behind it now.
fn stopped(page: &mut Page) {
    if page.state == ResumePageState::Making {
        page.state = if page.content.is_some() {
            ResumePageState::Ready
        } else {
            ResumePageState::Failed
        };
        page.note = INTERRUPTED.into();
        page.undo = None;
    }
    if let Some(change) = page.change.as_mut().filter(|c| c.working) {
        change.working = false;
        change.failed = Some(INTERRUPTED.into());
    }
}

pub(crate) fn undo(run: &Run, token: &str) -> Result<Change, AppError> {
    let gone = || AppError::not_found("That can no longer be undone.");
    if let Some(telling) = token.strip_prefix("t:") {
        let mark = run.db(Db::mark)?;
        let (id, attempt) = telling
            .strip_suffix(&mark)
            .and_then(|t| t.strip_suffix(':')?.split_once(':'))
            .and_then(|(id, n)| Some((id, n.parse().ok()?)))
            .ok_or_else(gone)?;
        return take_back_telling(run, id, Some(attempt));
    }
    let (left, pages) = run.db(|db| {
        db.atomic(|| {
            let changes = db
                .undo_of(token)?
                .ok_or_else(|| AppError::not_found("That can no longer be undone."))?;
            let left = revert(db, &changes)?;
            db.set_undo(token, None)?;
            let pages: Vec<String> = changes
                .iter()
                .filter(|d| d.kind == "page")
                .map(|d| d.id.clone())
                .collect();
            Ok((left, pages))
        })
    })?;
    for id in &pages {
        run.cancel(id);
        sheet::forget(run, id);
        // Nobody is making what undo brought back.
        run.db(|db| match db.find::<Page>(id)? {
            Some(mut page) => {
                stopped(&mut page);
                db.put(&page)
            }
            None => Ok(()),
        })?;
    }
    run.changed();
    let message = if left.is_empty() {
        "Undone.".to_string()
    } else {
        format!(
            "Undone, except what you changed since: {}.",
            left.join(", ")
        )
    };
    Ok(change(message, "Undone", "", None, None))
}
