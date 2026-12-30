//! Resumes from Resume (ADR 0008; `docs/modules/resume.md`, "For Auto Apply"). Resume hands over
//! a PDF for a job, which is kept with the job and is what goes. While it makes one, what it does
//! and spends is written on the job (ADR 0020).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ModuleContext, Progress};

use crate::logins::write_private;
use crate::reach::Halt;
use crate::run::Run;
use crate::store::{self, Event, Job};
use crate::types::{ApplyCostOn, ApplyDoingKind};

/// What Resume calls itself and its offer.
pub(crate) const FROM: &str = "resume";
pub(crate) const OFFER: &str = "resume";
/// The setting of ours that allows it.
pub(crate) const SETTING: &str = "resumes";
/// How long a page may take to be made.
pub(crate) const WAIT: Duration = Duration::from_mins(10);
/// The folder of the PDFs that were handed over.
pub(crate) const FOLDER: &str = "made";

/// The most that is taken of what is handed over.
const PDF: usize = 10 * 1024 * 1024;
const TEXT: usize = 20_000;
const SKILLS: usize = 40;
const LINE: usize = 200;
const DRAWING: usize = 2 * 1024 * 1024;

/// A resume Resume made for a job, as the job keeps it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Made {
    /// Its file, in [`FOLDER`].
    pub file: String,
    pub name: String,
    pub text: String,
    /// Skills it lists that the user has not used.
    pub stretched: Vec<String>,
    /// The general one of a kind of role, and why it is not tailored.
    pub general: bool,
    pub why: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    name: String,
    file: String,
    text: String,
    stretched: Vec<String>,
    general: bool,
    why: Option<String>,
    /// The finished page as SVG, to look at.
    #[serde(default)]
    drawing: Option<String>,
}

/// How asking ended.
pub(crate) enum Asked {
    Given(Box<Made>),
    /// Resume could not answer, and why.
    Failed(String),
    /// The job was stopped.
    Halted,
    /// The user paused the queue.
    Paused,
}

fn line(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LINE)
        .collect()
}

/// Checks what was handed over and writes its file, owner-only.
fn keep(run: &Run, job: &Job, answer: Value) -> Result<Made, AppError> {
    let odd = || AppError::new(ErrorCode::Internal, "Resume's answer was not understood.");
    let answer: Answer = serde_json::from_value(answer).map_err(|_| odd())?;
    let data = STANDARD
        .decode(answer.file.as_bytes())
        .ok()
        .filter(|d| d.starts_with(b"%PDF") && d.len() <= PDF)
        .ok_or_else(odd)?;
    let failed = |e| AppError::io("The resume could not be kept.", e);
    let file = format!("{}.pdf", job.ask_key());
    let folder = folder(&run.ctx);
    fs::create_dir_all(&folder).map_err(failed)?;
    write_private(&folder.join(&file), &data).map_err(failed)?;
    // Only to look at, so a job goes on without it.
    let drawing = folder.join(&file).with_extension("svg");
    match answer
        .drawing
        .filter(|d| d.len() <= DRAWING && d.starts_with("<svg"))
    {
        Some(svg) => drop(write_private(&drawing, svg.as_bytes())),
        None => drop(fs::remove_file(&drawing)),
    }
    Ok(Made {
        file,
        name: line(&answer.name),
        text: answer.text.chars().take(TEXT).collect(),
        stretched: answer
            .stretched
            .iter()
            .map(|s| line(s))
            .filter(|s| !s.is_empty())
            .take(SKILLS)
            .collect(),
        general: answer.general,
        why: answer.why.as_deref().map(line),
    })
}

pub(crate) fn folder(ctx: &ModuleContext) -> PathBuf {
    ctx.data_dir().join(FOLDER)
}

/// Whether the user has allowed it.
pub(crate) fn allowed(ctx: &ModuleContext) -> bool {
    ctx.offers().allowed(FROM, OFFER)
}

/// Where the drawing of a made resume is kept, when there is one.
pub(crate) fn drawing(ctx: &ModuleContext, made: &Made) -> PathBuf {
    folder(ctx).join(&made.file).with_extension("svg")
}

/// What Resume tells of its work. A step is part of the attempt that asked, so one of an attempt
/// that is over is let go. Money was spent for the job however it has gone since.
fn heard(run: &Run, id: i64, session: u32, progress: Progress) {
    let now = run.moment(id);
    let written = match progress {
        Progress::Spent(usd) if usd.is_finite() && usd > 0.0 => run
            .db(|db| {
                let on = ApplyCostOn::Resume;
                store::add(db, id, now, &Event::Cost { on, usd })
            })
            .is_ok(),
        Progress::Spent(_) => false,
        Progress::Step(text) => {
            let step = Event::Doing {
                kind: ApplyDoingKind::Read,
                text: line(&text),
                given: Vec::new(),
            };
            let written = run.on_job(id, session, |db, memory, _| {
                store::add(db, id, now, &step)?;
                memory.live.showed();
                Ok(())
            });
            matches!(written, Ok(Some(())))
        }
    };
    if written {
        run.changed();
    }
}

/// Why a general resume went although tailoring was wanted: there was nothing to tailor to.
const NO_DESCRIPTION: &str = "The page has no job description.";

/// Asks for the job's resume and waits, for as long as the job is to go on.
pub(crate) fn ask(run: &Arc<Run>, job: &Job, posting: &str, halt: &Halt) -> Asked {
    let input = json!({
        "job": job.ask_key(),
        "company": job.company,
        "title": job.title,
        "posting": posting,
        "tailor": job.tailor && !job.undescribed,
    });
    let (done, answered) = mpsc::channel();
    let (listener, id, session) = (run.clone(), job.id, job.attempt);
    let asked = run.ctx.offers().ask_heard(
        FROM,
        OFFER,
        input,
        run.setup.resume_wait,
        move |progress| heard(&listener, id, session, progress),
        move |result| {
            let _ = done.send(result);
        },
    );
    if let Err(e) = asked {
        return Asked::Failed(e.message);
    }
    loop {
        match answered.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => {
                return match result.and_then(|answer| keep(run, job, answer)) {
                    Ok(mut made) => {
                        // Resume would only say that it was not asked to tailor.
                        if job.undescribed && made.general {
                            made.why = Some(NO_DESCRIPTION.into());
                        }
                        Asked::Given(Box::new(made))
                    }
                    Err(e) => Asked::Failed(e.message),
                };
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Asked::Halted,
        }
        if halt.halted() {
            return Asked::Halted;
        }
        if !allowed(&run.ctx) {
            return Asked::Failed("It is no longer allowed.".into());
        }
        if matches!(run.db(|db| store::meta(db, "paused")), Ok(Some(_))) {
            return Asked::Paused;
        }
    }
}
