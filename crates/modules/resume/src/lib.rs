//! Resume. What it does and why is in `docs/modules/resume.md`.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{
    AiPurpose, AppError, Change, ErrorCode, HomeContribution, Manifest, Module, ModuleContext,
    OfferWork,
};

mod actions;
mod ask;
mod check;
mod contracts;
mod draft;
mod edit;
#[cfg(feature = "invented")]
mod invented;
mod make;
mod material;
mod model;
mod number;
mod offer;
pub mod paper;
mod pitch;
mod read;
mod repo;
mod rewrite;
mod run;
mod setup;
mod sheet;
mod store;
mod tell;
mod types;
mod undo;
mod views;
mod wants;

pub use contracts::RESUME as CONTRACT;
pub use repo::bounds;
pub use setup::{Clock, PdfReader, Setup};
pub use types::{ACTS, QUERIES, types};

use run::Run;
use types::{ResumeIdInput, ResumeTellingsInput};

/// The Resume module.
pub struct Resume {
    setup: Setup,
    run: Option<Arc<Run>>,
    /// The invented work starts over with the app.
    #[cfg(feature = "invented")]
    started: bool,
}

impl Resume {
    /// Resume as the host sets it up.
    pub fn new(setup: Setup) -> Self {
        Self {
            setup,
            run: None,
            #[cfg(feature = "invented")]
            started: false,
        }
    }

    fn running(&self) -> Result<&Arc<Run>, AppError> {
        self.run
            .as_ref()
            .ok_or_else(|| AppError::validation("Resume is turned off."))
    }
}

/// A module that is dropped writes nothing more, as after a crash.
impl Drop for Resume {
    fn drop(&mut self) {
        if let Some(run) = self.run.take() {
            run.stop();
        }
    }
}

fn output(value: impl serde::Serialize) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::new(ErrorCode::Internal, "The reply could not be written.")
    })
}

impl Module for Resume {
    fn manifest(&self) -> Manifest {
        let purpose = |id, label| AiPurpose {
            id,
            label,
            light: false,
        };
        Manifest {
            id: "resume",
            name: "Resume",
            description: "Keeps what you have done and writes one-page resumes from it",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![
                purpose("tell", "Taking in what you told"),
                purpose("repo", "Reading repositories"),
                purpose("wants", "Reading what a job wants"),
                purpose("pitch", "Deciding what to argue"),
                purpose("write", "Writing resumes"),
                purpose("fill", "Rewriting a page"),
                purpose("judge", "Reviewing resumes"),
                purpose("change", "Changes you asked for"),
            ],
            // What they lead to is recorded when it is done, or changes nothing yet.
            quiet_acts: &["highlight_seen", "change_say", "change_drop"],
            offers: &[offer::OFFER],
            takes: &[],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.stop()?;
        #[cfg(feature = "invented")]
        let first = !std::mem::replace(&mut self.started, true) && self.setup.invented;
        #[cfg(feature = "invented")]
        if first {
            invented::erase(ctx.data_dir())?;
        }
        let run = Run::open(self.setup.clone(), ctx)?;
        #[cfg(feature = "invented")]
        if self.setup.invented {
            invented::fill(&run)?;
        }
        self.run = Some(run);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        if let Some(run) = self.run.take() {
            run.stop();
        }
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        views::home(self.running()?)
    }

    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let run = self.running()?;
        match name {
            "overview" => output(views::overview(run)?),
            "entry" => output(views::entry(run, &read::<ResumeIdInput>(input)?.id)?),
            "tellings" => output(views::tellings(run, read::<ResumeTellingsInput>(input)?)?),
            "page" => output(views::page(run, &read::<ResumeIdInput>(input)?.id)?),
            "drawing" => output(views::drawing(run, &read::<ResumeIdInput>(input)?.id)?),
            "file" => output(views::file(run, &read::<ResumeIdInput>(input)?.id)?),
            "about" => output(views::about(run)?),
            "skills" => output(views::skill_list(run)?),
            _ => Err(AppError::not_found(format!(
                "Resume has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        actions::act(self.running()?, name, input)
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        actions::undo(self.running()?, token)
    }

    fn offer(&self, name: &str, to: &str, input: Value) -> Result<OfferWork, AppError> {
        if name != offer::OFFER {
            return Err(AppError::not_found(format!(
                "There is no offer called {name}."
            )));
        }
        offer::offer(self.running()?, to, input)
    }

    fn offer_ready(&self, _name: &str) -> Result<(), AppError> {
        offer::ready(self.running()?)
    }
}
