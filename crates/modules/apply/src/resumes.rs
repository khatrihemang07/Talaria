//! Resumes from Resume (ADR 0008; `docs/modules/resume.md`, "For Auto Apply"). Resume hands over
//! a PDF for a job, which is kept with the job and is what goes.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ModuleContext};

use crate::logins::write_private;
use crate::reach::Halt;
use crate::run::Run;
use crate::store::{self, Job};

/// What Resume calls itself and its offer.
pub(crate) const FROM: &str = "resume";
pub(crate) const OFFER: &str = "resume";
/// The setting of ours that allows it.
pub(crate) const SETTING: &str = "resumes";
/// How long a page may take to be made.
pub(crate) const WAIT: Duration = Duration::from_secs(600);
/// The folder of the PDFs that were handed over.
pub(crate) const FOLDER: &str = "made";

/// The most that is taken of what is handed over.
const PDF: usize = 10 * 1024 * 1024;
const TEXT: usize = 20_000;
const SKILLS: usize = 40;
const LINE: usize = 200;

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

/// Asks for the job's resume and waits, for as long as the job is to go on.
pub(crate) fn ask(run: &Run, job: &Job, posting: &str, halt: &Halt) -> Asked {
    let input = json!({
        "job": job.ask_key(),
        "company": job.company,
        "title": job.title,
        "posting": posting,
        "tailor": job.tailor,
    });
    let (done, answered) = mpsc::channel();
    let asked = run
        .ctx
        .offers()
        .ask(FROM, OFFER, input, run.setup.resume_wait, move |result| {
            let _ = done.send(result);
        });
    if let Err(e) = asked {
        return Asked::Failed(e.message);
    }
    loop {
        match answered.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => {
                return match result.and_then(|answer| keep(run, job, answer)) {
                    Ok(made) => Asked::Given(Box::new(made)),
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
