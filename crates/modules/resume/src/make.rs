//! Making a page: wants, pitch, write, check, fit, two readings, one rewrite, keep. Each try runs
//! on its own thread and is dropped if the page was removed or asked for again meanwhile.

use std::sync::Arc;
use std::thread;

use talaria_core::{AppError, ErrorCode, ItemRef, Note, Progress, Tell};

use crate::check;
use crate::draft::{self, Draft};
use crate::material::Material;
use crate::model::{Content, HEADLINE, Highlight, Kind, Page, SUMMARY};
use crate::pitch::{self, Pitch};
use crate::read::{self, Cold, Truth, Unsupported};
use crate::rewrite::{self, Rewritten};
use crate::run::Run;
use crate::sheet;
use crate::types::ResumePageState;
use crate::wants::{self, Wanted};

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

const NO_LINE: &str = "AI wrote no line that your highlights bear out. Try again.";
const THIN: &str = "The posting says too little to tailor to.";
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
    /// The brief of the job: all of it that goes on past the first step.
    job: Wanted,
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
    let job = wants::read(
        run,
        id,
        page.posting.as_deref(),
        role.as_ref().map(|r| (r.name.as_str(), r.about.as_str())),
        &page.name,
        tell,
    )?;
    tell.say(Progress::Step(format!(
        "Read what the job wants: {}",
        counted(job.wants.len(), "thing")
    )));
    // A tailored page is named from the posting where the user did not.
    run.db(|db| {
        let Some(mut page) = db.find::<Page>(id)? else {
            return Ok(());
        };
        if page.posting.is_some() {
            if page.company.is_empty() {
                page.company.clone_from(&job.company);
            }
            if page.name.is_empty() {
                page.name = if job.title.is_empty() {
                    "Tailored resume".into()
                } else {
                    job.title.clone()
                };
            }
            db.put(&page)?;
        }
        Ok(())
    })?;
    // Nothing is argued for a job that says too little: the general resume serves it better.
    if page.posting.is_some() && !job.says_enough() {
        return Err(AppError::validation(THIN));
    }

    let material = run.db(Material::read)?;
    let today = run.local(run.now());
    let months = material.months(today.get(..7).unwrap_or_default());
    let making = Making {
        run,
        id,
        attempt,
        tell,
        material,
        job,
        months,
        tailored: page.posting.is_some(),
    };
    making.page()
}

fn unread(e: AppError) -> AppError {
    let why = format!("The resume could not be read over. {}", e.message);
    AppError::new(ErrorCode::Ai, why)
}

/// Whether what someone new missed is something the record does speak of, and so is not the
/// user's to add: it names something wanted, and all the wanted it names is in the record or
/// among their skills.
fn answered(material: &Material, job: &Wanted, missed: &str) -> bool {
    let mut known: Vec<String> = material.highlights.iter().map(Highlight::facts).collect();
    known.extend(material.skills.iter().cloned());
    let known = known.join("\n");
    let mut named = job
        .wants
        .iter()
        .flat_map(|w| w.terms.iter().chain([&w.word]))
        .filter(|term| !term.is_empty() && check::shows(missed, term))
        .peekable();
    named.peek().is_some() && named.all(|term| check::shows(&known, term))
}

impl Making<'_> {
    fn note(&self, step: &str) -> Result<bool, AppError> {
        note(self.run, self.id, self.attempt, self.tell, step)
    }

    fn say(&self, step: String) {
        self.tell.say(Progress::Step(step));
    }

    /// Argues, writes, reads and rewrites the page. `None` when the try is no longer wanted.
    fn page(&self) -> Result<Option<Content>, AppError> {
        if !self.note("Deciding what to argue")? {
            return Ok(None);
        }
        let request = pitch::request(&self.material, &self.job);
        let (pitched, _): (Pitch, _) = self.run.ask_told(self.id, request, self.tell)?;
        let reasons = pitched.reasons.clone();
        let outline = pitch::outline(&self.material, pitched);
        if outline.is_empty() {
            return Err(AppError::new(ErrorCode::Ai, NO_LINE));
        }
        if !self.note("Writing")? {
            return Ok(None);
        }
        let brief = draft::Brief {
            material: &self.material,
            job: &self.job,
            reasons: &reasons,
            outline: &outline,
            months: self.months,
        };
        let mut content = self.written(&brief)?;
        let lines = content.lines.iter().filter(|l| l.bullet).count();
        self.say(format!("{} written", counted(lines, "line")));
        if !self.note("Someone new to it is reading it")? {
            return Ok(None);
        }
        let (cold, truth) = self.readings(&content)?;
        self.leave_out(&mut content, &truth.unsupported)?;
        let missed: Vec<&String> = cold
            .missing
            .iter()
            .filter(|m| !answered(&self.material, &self.job, m))
            .collect();

        // Should the time run out meanwhile, the page as reviewed goes.
        let reviewed = self.settled(content.clone(), &cold, &missed);
        self.run.hold(self.id, self.attempt, reviewed);
        let rewritten = self.rewritten(&brief, &mut content, &cold, &truth.unsupported);
        self.run.held(self.id);
        if !rewritten? {
            return Ok(None);
        }
        Ok(Some(self.settled(content, &cold, &missed)))
    }

    /// Asks again when a request fails, unless the try was given up or its page removed.
    fn twice<T>(&self, ask: impl Fn() -> Result<T, AppError>) -> Result<T, AppError> {
        ask().or_else(|e| match current(self.run, self.id, self.attempt)? {
            Some(_) => ask(),
            None => Err(e),
        })
    }

    /// One writing of the whole page, checked and fitted.
    fn written(&self, brief: &draft::Brief<'_>) -> Result<Content, AppError> {
        let request = draft::request(brief);
        let (written, _): (Draft, _) = self.run.ask_told(self.id, request, self.tell)?;
        let outline = brief.outline;
        if written.is_empty() && outline.iter().any(|p| p.own.is_none()) {
            return Err(AppError::new(ErrorCode::Ai, NO_LINE));
        }
        let wants = &self.job.wants;
        let mut content = draft::assemble(&self.material, wants, outline, written, self.months)?;
        if !content.lines.iter().any(|l| l.bullet) {
            return Err(AppError::new(ErrorCode::Ai, NO_LINE));
        }
        draft::every_job(&mut content, &self.material);
        sheet::one_page(&mut content)?;
        Ok(content)
    }

    /// Both readings at once. Nothing unread is sent: a reading that fails is asked for once
    /// more, and if it fails again the page is not made.
    fn readings(&self, content: &Content) -> Result<(Cold, Truth), AppError> {
        let cold = read::cold(&self.job, content)?;
        let truth = read::truth(
            &self.material,
            content,
            content.lines.iter().filter(|l| !l.out),
            "lines",
            self.months,
        );
        let (cold, truth) = thread::scope(|scope| {
            let cold = scope.spawn(|| {
                self.twice(|| {
                    let answer = self.run.ask_told(self.id, cold.clone(), self.tell);
                    answer.map(|a: (Cold, _)| a.0)
                })
            });
            let truth = self.twice(|| {
                let answer = self.run.ask_told(self.id, truth.clone(), self.tell);
                answer.map(|a: (Truth, _)| a.0)
            });
            let cold = cold
                .join()
                .unwrap_or_else(|_| Err(AppError::new(ErrorCode::Internal, "Try again.")));
            (cold, truth)
        });
        Ok((cold.map_err(unread)?, truth.map_err(unread)?))
    }

    /// Takes out what the check does not bear out, and fits the page again. A highlight's line
    /// gives way to the highlight's own words, so that no highlight is lost.
    fn leave_out(
        &self,
        content: &mut Content,
        unsupported: &[Unsupported],
    ) -> Result<(), AppError> {
        let fallback = content.fallback.clone();
        content.lines.retain_mut(|line| {
            let claimed = unsupported
                .iter()
                .any(|c| c.id == line.id && read::says(&line.wordings, &c.words));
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
                    if !read::says(&line.wordings, &claim.words) {
                        continue;
                    }
                    line.wordings = line
                        .wordings
                        .iter()
                        .map(|w| {
                            let holds = |s: &str| read::says(&[s.to_string()], &claim.words);
                            draft::without_claim(w, holds)
                        })
                        .filter(|w| !w.is_empty())
                        .collect();
                }
                return !line.wordings.is_empty();
            };
            let worded = self.material.preference(highlight).is_some();
            let highlights: Vec<&Highlight> = line
                .rests_on()
                .iter()
                .filter_map(|id| self.material.highlight(id))
                .collect();
            if highlights.is_empty() {
                return false;
            }
            // Words the user gave are theirs to say.
            if !worded {
                line.wordings = draft::stored_of(&highlights);
            }
            !line.wordings.is_empty()
        });
        draft::every_job(content, &self.material);
        sheet::one_page(content)
    }

    /// The one rewrite of the page, and a check of what it changed. Says whether the try is still
    /// wanted. A rewrite that cannot be had, or whose changes cannot be read, leaves the page.
    fn rewritten(
        &self,
        brief: &draft::Brief<'_>,
        content: &mut Content,
        cold: &Cold,
        unsupported: &[Unsupported],
    ) -> Result<bool, AppError> {
        if !self.note("Rewriting it")? {
            return Ok(false);
        }
        let request = rewrite::request(brief, content, cold, unsupported)?;
        let Ok((answer, _)) = self.run.ask_told::<Rewritten>(self.id, request, self.tell) else {
            return Ok(true);
        };
        let mut next = rewrite::apply(brief, content, answer)?;
        let changed = rewrite::changed(content, &next);
        if !changed.is_empty() {
            if !self.note("Checking the changed lines")? {
                return Ok(false);
            }
            let read =
                |id: &str| id == HEADLINE || id == SUMMARY || changed.iter().any(|c| c == id);
            let request = read::truth(
                &self.material,
                &next,
                next.lines.iter().filter(|l| read(&l.id)),
                "changed",
                self.months,
            );
            let checked = self.twice(|| {
                let answer = self.run.ask_told(self.id, request.clone(), self.tell);
                answer.map(|a: (Truth, _)| a.0)
            });
            // What was not read is not used.
            let Ok(checked) = checked else {
                return Ok(true);
            };
            rewrite::take_back(content, &mut next, &changed, &checked.unsupported);
        }
        draft::every_job(&mut next, &self.material);
        if sheet::one_page(&mut next).is_ok() {
            *content = next;
        }
        Ok(true)
    }

    /// What to tell the user of lines on the page that someone new faulted and that stand in words
    /// of their own: those are never rewritten, so only they can better them.
    fn own_words(&self, content: &Content, cold: &Cold) -> Vec<String> {
        let shown = content.shown.iter().filter_map(|(id, _)| {
            let why = cold.lines.iter().find(|l| &l.id == id)?.fault()?;
            let said = sheet::wording(content, id)?;
            let line = content.lines.iter().find(|l| &l.id == id)?;
            let preferred = self.material.preference(line.highlight.as_ref()?)?;
            (preferred.text == said).then(|| {
                let said = check::plain(said);
                let short: String = said.chars().take(60).collect();
                let more = if short == said { "" } else { "…" };
                format!("Your own line \"{short}{more}\": {why}")
            })
        });
        shown.collect()
    }

    /// What is said of a page about to be kept: the wants it shows, and what to remark.
    fn settled(&self, mut content: Content, cold: &Cold, missed: &[&String]) -> Content {
        draft::match_page(&mut content, &self.job.wants);
        let numbers = draft::numbers_left_out(&content, &self.material);
        let summary = content.lines.iter().any(|l| l.id == SUMMARY);
        let page = draft::page_words(&content);
        let missed = missed
            .iter()
            // The rewrite may have said it since.
            .filter(|m| !check::shows(&page, m))
            .map(|m| {
                let m: String = m.trim().trim_end_matches('.').chars().take(200).collect();
                format!("A reader looked for this and did not find it: {m}.")
            });
        // Numbers first, as the user can act on them.
        content.remarks = numbers
            .into_iter()
            .map(|n| n.say)
            .chain((!summary).then(|| NO_SUMMARY.to_string()))
            .chain(self.own_words(&content, cold))
            .chain(missed)
            .take(KEPT)
            .collect();
        if !self.tailored {
            content.gaps.clear();
        }
        content
    }
}
