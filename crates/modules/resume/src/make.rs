//! Making a page: wants, write, check, fit, review, fix, keep. Each try runs on its own thread and
//! is dropped if the page was removed or asked for again meanwhile.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note, Progress, Tell};

use crate::ask::{self, data, list, object, text};
use crate::check;
use crate::draft::{self, Draft};
use crate::fill;
use crate::material::{self, Material};
use crate::model::{Content, HEADLINE, Highlight, Kind, Page, SUMMARY};
use crate::run::Run;
use crate::sheet;
use crate::types::ResumePageState;
use crate::wants::{self, Want, Wanted};

const REVIEW: &str =
    "Read this resume as the recruiter hiring for these wants. record is what the \
person did. A line with a highlight must stand on that highlight alone; the headline and summary \
on the whole record. Skills listed in stretched are close to ones they have: listing them, or \
saying that the person can work with them, is allowed. A line whose on_page is false is a spare: judge it by itself. A highlight says what was \
so before, what they did, what they did it with and what came of it; its estimate is a figure the \
person confirmed, as true as the rest.
- flags: each line with a highlight that you would pass over, and why, in under 25 words: it is \
weak, it cannot be understood by someone who does not know the work or the project, it repeats \
another line of the page, or it is beside these wants. Go through every line of a project phrase \
by phrase: one that names a part, method or measure of the project that you were never told of, \
such as \"with the pre-pass index\", is not understood, however good its figure; quote the \
phrase. Flag nothing else that is good enough.
- remarks: what you would miss or not believe on the page, at most three, each under 25 words. \
Tell the person what to do, as in \"Say how many people used it\"; never write I. Quote a few \
words of a line, never its id. Nothing about years, degrees or places. A listed skill needs no \
line behind it: never remark on that.
- unsupported: each place where a line says something happened which its highlight, or for the \
summary the record, does not say: the line's id, and words, the part of the line that says it, \
exactly as it stands there. A line that is weak, unclear, repeated or beside the wants is never \
unsupported: that goes in flags. Strong wording of a true thing is not a fault, and nor is \
calling a thing by its ordinary kind, such as calling a random forest a classifier.";

const CHECK: &str = "These lines of a resume were just reworded. Each must stand on its highlight \
alone, which says what was so before, what they did, what they did it with and what came of it: \
naming a tool listed under with is true of what they did, and an estimate is a figure they confirmed.
- unsupported: the ids of lines that say something happened which their highlight does not say, \
or whose verb claims more than was done, such as optimised for designed. Strong wording of a true \
thing is not a fault, and nor is calling a thing by its ordinary kind.
- worse: the ids of lines whose text is less clear than old, the wording it would replace, or \
says less: a fact, name, tool or figure of old is gone.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verdict {
    remarks: Vec<String>,
    flags: Vec<Flag>,
    unsupported: Vec<Claim>,
}

/// What a line says that its highlight does not.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    id: String,
    words: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Flag {
    id: String,
    why: String,
}

#[derive(Debug, Deserialize)]
struct Checked {
    unsupported: Vec<String>,
    #[serde(default)]
    worse: Vec<String>,
}

fn verdict_schema() -> Value {
    let flag = object(&[("id", text()), ("why", text())]);
    let claim = object(&[("id", text()), ("words", text())]);
    object(&[
        ("remarks", list(text())),
        ("flags", list(flag)),
        ("unsupported", list(claim)),
    ])
}

/// A highlight as a reading is told it: each fact under its name, and no id to mistake for a
/// line's.
fn labelled(h: &Highlight) -> Value {
    let mut told = material::told(h);
    if let Some(told) = told.as_object_mut() {
        told.remove("id");
    }
    told
}

/// Whether one of the wordings really says these words.
fn says(wordings: &[String], words: &str) -> bool {
    let words = words.trim_matches(|c: char| c.is_whitespace() || "\".…".contains(c));
    let words = check::plain(words).to_lowercase();
    !words.is_empty()
        && wordings
            .iter()
            .any(|w| check::plain(w).to_lowercase().contains(&words))
}

/// The page a try was started for, if it is still wanted.
fn current(run: &Run, id: &str, attempt: u32) -> Result<Option<Page>, AppError> {
    run.db(|db| {
        Ok(db
            .find::<Page>(id)?
            .filter(|p| p.state == ResumePageState::Making && p.attempt == attempt))
    })
}

/// Says what is being done, to the page and to whoever asked, if the try is still wanted.
fn note(run: &Run, id: &str, attempt: u32, tell: &Tell, step: &str) -> Result<bool, AppError> {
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
        tell.say(Progress::Step(step.into()));
    }
    Ok(kept)
}

/// "1 line", "3 lines".
fn counted(n: usize, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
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
/// completed with what comes out, and `tell` hears how it goes.
pub(crate) fn start(
    run: &Arc<Run>,
    id: String,
    attempt: u32,
    undo: Option<String>,
    tell: Tell,
) -> Result<(), AppError> {
    run.spawn(move |run| work(run, &id, attempt, undo.as_deref(), &tell))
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

fn work(run: &Arc<Run>, id: &str, attempt: u32, undo: Option<&str>, tell: &Tell) {
    // What the Activity entry says of it already.
    let said = current(run, id, attempt)
        .ok()
        .flatten()
        .map_or_else(String::new, |p| about(&p));
    let made = match steps(run, id, attempt, tell) {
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

/// The most remarks a page keeps.
const KEPT: usize = 3;

/// What every step of one try works from.
struct Making<'a> {
    run: &'a Run,
    id: &'a str,
    attempt: u32,
    tell: &'a Tell,
    material: Material,
    wants: Vec<Want>,
    months: u32,
    /// Whether it is for a posting.
    tailored: bool,
}

/// `None` when the try is no longer wanted.
fn steps(run: &Arc<Run>, id: &str, attempt: u32, tell: &Tell) -> Result<Option<Content>, AppError> {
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
        "Reading what the job wants"
    } else {
        "Thinking about the role"
    };
    if !note(run, id, attempt, tell, step)? {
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
        tell,
    )?;
    tell.say(Progress::Step(format!(
        "Read what the job wants: {}",
        counted(wants.len(), "thing")
    )));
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

    let material = run.db(Material::read)?;
    let today = run.local(run.now());
    let months = material.months(today.get(..7).unwrap_or_default());
    let making = Making {
        run,
        id,
        attempt,
        tell,
        material,
        wants,
        months,
        tailored: page.posting.is_some(),
    };
    making.page()
}

impl Making<'_> {
    fn note(&self, step: &str) -> Result<bool, AppError> {
        note(self.run, self.id, self.attempt, self.tell, step)
    }

    fn say(&self, step: String) {
        self.tell.say(Progress::Step(step));
    }

    /// Writes the page, has it reviewed, and mends what the review and the fit found. `None` when
    /// the try is no longer wanted.
    fn page(&self) -> Result<Option<Content>, AppError> {
        if !self.note("Writing")? {
            return Ok(None);
        }
        let mut content = self.written()?;
        let lines = content
            .lines
            .iter()
            .filter(|l| l.highlight.is_some())
            .count();
        self.say(format!("{} written", counted(lines, "line")));
        if !self.note("The reviewer is reading it")? {
            return Ok(None);
        }
        // Nothing unread is sent: a reading that fails is asked for once more.
        let verdict = self.twice(|| self.review(&content)).map_err(|e| {
            let why = format!("The resume could not be read over. {}", e.message);
            AppError::new(ErrorCode::Ai, why)
        })?;
        self.leave_out(&mut content, &verdict.unsupported)?;
        let flags: HashMap<String, String> = verdict
            .flags
            .into_iter()
            .map(|f| (f.id, f.why.chars().take(300).collect()))
            .collect();
        let mut remarks = self.own_words(&content, &flags);
        remarks.extend(verdict.remarks);

        let unsaid = draft::match_page(&mut content.clone(), &self.material, &self.wants);
        let numbers = draft::numbers_left_out(&content, &self.material);
        let lines = fill::to_ask(
            &self.material,
            &content,
            &flags,
            &numbers,
            !unsaid.is_empty(),
        )?;
        if !lines.is_empty() {
            // Should the time run out meanwhile, the page as reviewed goes.
            let reviewed = self.settled(content.clone(), &remarks);
            self.run.hold(self.id, self.attempt, reviewed);
            let needed = fill::Needed {
                lines,
                missing: unsaid,
            };
            let mended = self.mend(&mut content, &needed);
            self.run.held(self.id);
            if !mended? {
                return Ok(None);
            }
        }
        Ok(Some(self.settled(content, &remarks)))
    }

    /// What to tell the user of lines on the page that the reviewer flagged and that stand in words
    /// of their own: those are never rewritten, so only they can better them.
    fn own_words(&self, content: &Content, flags: &HashMap<String, String>) -> Vec<String> {
        let shown = content.shown.iter().filter_map(|(id, _)| {
            let why = flags.get(id)?;
            let said = sheet::wording(content, id)?;
            let own = self
                .material
                .preferred
                .get(&self.highlight(content, id)?.id)?;
            (own == said).then(|| {
                let said = check::plain(said);
                let short: String = said.chars().take(60).collect();
                let more = if short == said { "" } else { "…" };
                format!("Your own line \"{short}{more}\": {why}")
            })
        });
        shown.collect()
    }

    /// Asks again when a request fails, unless the try was given up or its page removed.
    fn twice<T>(&self, ask: impl Fn() -> Result<T, AppError>) -> Result<T, AppError> {
        ask().or_else(|e| match current(self.run, self.id, self.attempt)? {
            Some(_) => ask(),
            None => Err(e),
        })
    }

    /// One writing, checked and fitted.
    fn written(&self) -> Result<Content, AppError> {
        let request = draft::request(&self.material, &self.wants, self.months);
        let (written, _): (Draft, _) = self.run.ask_told(self.id, request, self.tell)?;
        let mut content = draft::assemble(&self.material, &self.wants, written, self.months);
        if !content.lines.iter().any(|l| l.highlight.is_some()) {
            return Err(AppError::new(
                ErrorCode::Ai,
                "AI wrote no line that your highlights bear out. Try again.",
            ));
        }
        draft::every_job(&mut content, &self.material);
        sheet::one_page(&mut content)?;
        Ok(content)
    }

    /// Takes out what the review does not bear out, and fits the page again. A highlight's line
    /// gives way to the highlight's own words, so that no highlight is lost.
    fn leave_out(&self, content: &mut Content, unsupported: &[Claim]) -> Result<(), AppError> {
        let fallback = content.fallback.clone();
        content.lines.retain_mut(|line| {
            let claimed = unsupported
                .iter()
                .any(|c| c.id == line.id && says(&line.wordings, &c.words));
            if !claimed {
                return true;
            }
            if line.id == HEADLINE {
                line.wordings = vec![fallback.clone()];
                return true;
            }
            let Some(highlight) = &line.highlight else {
                // Rows of skills hold only what code allowed. A summary loses the sentences that
                // claim too much, and goes when the words stand in no single one.
                if line.id != SUMMARY {
                    return true;
                }
                let claims = unsupported.iter().filter(|c| c.id == line.id);
                for claim in claims {
                    // Its sentence may have gone with an earlier claim.
                    if !says(&line.wordings, &claim.words) {
                        continue;
                    }
                    line.wordings = line
                        .wordings
                        .iter()
                        .map(|w| draft::without_claim(w, |s| says(&[s.to_string()], &claim.words)))
                        .filter(|w| !w.is_empty())
                        .collect();
                }
                return !line.wordings.is_empty();
            };
            let found = self.material.highlights.iter().find(|h| &h.id == highlight);
            let Some(h) = found else {
                return false;
            };
            // Words the user gave are theirs to say.
            if !self.material.preferred.contains_key(&h.id) {
                line.wordings = draft::stored(h);
            }
            !line.wordings.is_empty()
        });
        draft::every_job(content, &self.material);
        sheet::one_page(content)
    }

    /// One request for every line that needs another go, then a check of those that changed.
    /// Says whether the try is still wanted.
    fn mend(&self, content: &mut Content, needed: &fill::Needed) -> Result<bool, AppError> {
        let on_page = needed.lines.iter().filter(|a| a.wanting && a.shown);
        let step = match on_page.count() {
            // Only spares, or a term the page does not say.
            0 => "Fixing lines".to_string(),
            n => format!("Fixing {}", counted(n, "line")),
        };
        if !self.note(&step)? {
            return Ok(false);
        }
        let mut changes = fill::lines(
            self.run,
            self.id,
            &self.material,
            &self.wants,
            content,
            needed,
            self.tell,
        );
        if !changes.is_empty() {
            if !self.note("Checking the changed lines")? {
                return Ok(false);
            }
            match self.twice(|| self.check(content, &changes)) {
                Ok(refused) => changes.retain(|c| !refused.contains(&c.id)),
                // What was not read is not used.
                Err(_) => changes.clear(),
            }
        }
        let fixed = fill::apply(&self.material, content, &changes, &needed.lines);
        if fixed > 0 {
            self.say(format!("{} fixed", counted(fixed, "line")));
        }
        Ok(true)
    }

    /// What is said of a page about to be kept: the wants it shows, and what to remark.
    fn settled(&self, mut content: Content, remarks: &[String]) -> Content {
        draft::match_page(&mut content, &self.material, &self.wants);
        let numbers = draft::numbers_left_out(&content, &self.material);
        let summary = content.lines.iter().any(|l| l.id == SUMMARY);
        // Numbers first, as the user can act on them. A missing term is not said to the user: the
        // gap asks for it.
        content.remarks = numbers
            .into_iter()
            .map(|n| n.say)
            .chain((!summary).then(|| NO_SUMMARY.to_string()))
            .chain(remarks.iter().map(|r| r.trim().chars().take(300).collect()))
            .filter(|r| !r.is_empty())
            .take(KEPT)
            .collect();
        if !self.tailored {
            content.gaps.clear();
        }
        content
    }

    fn highlight(&self, content: &Content, line: &str) -> Option<&Highlight> {
        let written = content.lines.iter().find(|l| l.id == line)?;
        let highlight = written.highlight.as_ref()?;
        self.material.highlights.iter().find(|h| &h.id == highlight)
    }

    /// Reads every line that may stand on the page.
    fn review(&self, content: &Content) -> Result<Verdict, AppError> {
        let on_page = |id: &str| content.shown.iter().any(|s| s.0 == id);
        let spare = content
            .lines
            .iter()
            .filter(|l| !l.out && l.id != HEADLINE && !on_page(&l.id))
            .map(|l| l.id.as_str());
        let lines: Vec<Value> = std::iter::once(HEADLINE)
            .chain(content.shown.iter().map(|(line, _)| line.as_str()))
            .chain(spare)
            .filter_map(|line| {
                let words = sheet::wording(content, line).map(check::plain)?;
                Some(json!({"id": line, "text": words,
                    "on_page": line == HEADLINE || on_page(line),
                    "highlight": self.highlight(content, line).map(labelled)}))
            })
            .collect();
        let mut prompt = String::new();
        let record: Vec<Value> = self
            .material
            .entries
            .iter()
            .map(|e| {
                let held = self.material.highlights.iter().filter(|h| h.entry == e.id);
                let highlights: Vec<Value> = held.map(labelled).collect();
                json!({"name": e.name, "role": e.role, "place": e.place,
                    "dates": crate::views::dates(e), "highlights": highlights})
            })
            .collect();
        let stretched: Vec<&String> = content.stretched.iter().map(|s| &s.name).collect();
        data(&mut prompt, "record", &record);
        data(
            &mut prompt,
            "years_of_work",
            &draft::years_said(self.months),
        );
        data(&mut prompt, "their_skills", &self.material.skills);
        data(&mut prompt, "stretched", &stretched);
        data(&mut prompt, "lines", &lines);
        data(&mut prompt, "wants", &self.wants);
        let mut request = ask::request("judge", REVIEW, prompt, verdict_schema());
        request.time_limit = ask::PAGE;
        self.run
            .ask_told(self.id, request, self.tell)
            .map(|r: (Verdict, _)| r.0)
    }

    /// The changed lines that say more than their highlight does, or are worse than they were.
    fn check(&self, content: &Content, changes: &[fill::Change]) -> Result<Vec<String>, AppError> {
        let lines: Vec<Value> = changes
            .iter()
            .map(|c| {
                json!({"id": c.id, "text": check::plain(&c.wording),
                    "old": sheet::wording(content, &c.id).map(check::plain),
                    "highlight": self.highlight(content, &c.id).map(labelled)})
            })
            .collect();
        let mut prompt = String::new();
        data(&mut prompt, "changed", &lines);
        let schema = object(&[("unsupported", list(text())), ("worse", list(text()))]);
        let mut request = ask::request("judge", CHECK, prompt, schema);
        request.time_limit = ask::PAGE;
        self.run
            .ask_told(self.id, request, self.tell)
            .map(|(checked, _): (Checked, _)| [checked.unsupported, checked.worse].concat())
    }
}
