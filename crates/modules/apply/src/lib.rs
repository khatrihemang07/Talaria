//! Auto Apply. What it does and why is in `docs/modules/apply.md`.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{
    AiPurpose, AppError, Change, ErrorCode, HomeContribution, Manifest, Module, ModuleContext,
    SettingControl, SettingDef, Take,
};

mod actions;
mod browser;
mod claims;
mod codeline;
mod codes;
mod contracts;
mod desk;
mod detail;
#[cfg(feature = "invented")]
mod drawing;
mod guard;
mod heard;
#[cfg(feature = "invented")]
mod invented;
#[cfg(feature = "invented")]
mod invented_reading;
mod line;
mod list;
mod live;
mod logins;
mod messages;
mod placing;
mod posting;
mod profile;
mod proof;
mod reach;
mod reading;
mod resumes;
mod run;
mod session;
mod setup;
mod steer;
mod store;
#[cfg(test)]
mod tests;
mod theirs;
mod tidy;
mod tool;
mod twice;
mod types;
mod views;

pub use contracts::APPLY as CONTRACT;
pub use setup::{Clock, PdfReader, Setup, Teller};
pub use tool::command;
pub use types::{ACTS, QUERIES, types};

use run::Run;
use types::{
    ApplyCheckInput, ApplyChoicesInput, ApplyCostsInput, ApplyIdInput, ApplyListInput,
    ApplyPictureInput,
};

/// The Auto Apply module.
pub struct Apply {
    setup: Setup,
    run: Option<Arc<Run>>,
    /// The invented jobs start over with the app.
    #[cfg(feature = "invented")]
    started: bool,
}

impl Apply {
    /// Auto Apply as the host sets it up.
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
            .ok_or_else(|| AppError::validation("Auto Apply is turned off."))
    }
}

/// A module that is dropped writes nothing more, as after a crash.
impl Drop for Apply {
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

impl Module for Apply {
    #[allow(clippy::too_many_lines)] // One entry after another.
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "apply",
            name: "Auto Apply",
            description: "Applies to jobs from the links you give it",
            prerequisites: Vec::new(),
            settings: vec![
                SettingDef {
                    key: codes::SETTING.into(),
                    label: "Get sign-up codes from Mail".into(),
                    help: Some(
                        "While signing up, Claude sees your newest mails and opens the one it needs."
                            .into(),
                    ),
                    group: None,
                    control: SettingControl::Toggle { default: false },
                },
                SettingDef {
                    key: resumes::SETTING.into(),
                    label: "Use resumes from Resume".into(),
                    help: Some("Resume makes the one each job is sent.".into()),
                    group: None,
                    control: SettingControl::Toggle { default: false },
                },
                SettingDef {
                    key: heard::SETTING.into(),
                    label: "Follow replies in Mail".into(),
                    help: Some(
                        "Mail hands over what it read of mails about your applications: sender, \
                         subject, time and one sentence are kept."
                            .into(),
                    ),
                    group: None,
                    control: SettingControl::Toggle { default: false },
                },
            ],
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![
                AiPurpose {
                    id: "read",
                    label: "Reading postings",
                    light: false,
                },
                AiPurpose {
                    id: "apply",
                    label: "Filling forms",
                    light: false,
                },
                AiPurpose {
                    id: "message",
                    label: "Reading your messages",
                    light: false,
                },
            ],
            quiet_acts: &["open_browser", "resume_open"],
            offers: &[],
            takes: &[
                Take {
                    from: codes::FROM,
                    offer: codes::OFFER,
                    setting: codes::SETTING,
                },
                Take {
                    from: resumes::FROM,
                    offer: resumes::OFFER,
                    setting: resumes::SETTING,
                },
                Take {
                    from: heard::FROM,
                    offer: heard::ABOUT,
                    setting: heard::SETTING,
                },
                Take {
                    from: heard::FROM,
                    offer: heard::PLACED,
                    setting: heard::SETTING,
                },
            ],
        }
    }

    fn news(&mut self, from: &str, offer: &str) {
        if (from, offer) == (heard::FROM, heard::ABOUT)
            && let Some(run) = &self.run
        {
            heard::news(run);
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.stop()?;
        #[cfg(feature = "invented")]
        let first = !std::mem::replace(&mut self.started, true) && self.setup.is_invented();
        #[cfg(feature = "invented")]
        if first {
            invented::erase(ctx.data_dir())?;
        }
        let run = Run::open(self.setup.clone(), ctx)?;
        #[cfg(feature = "invented")]
        if self.setup.is_invented() {
            invented::fill(&run)?;
        }
        run.begin()?;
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
            "list" => output(list::list(run, &read::<ApplyListInput>(input)?)?),
            "choices" => output(list::choices(run, &read::<ApplyChoicesInput>(input)?)?),
            "check" => output(list::check(run, &read::<ApplyCheckInput>(input)?)?),
            "job" => output(detail::job(run, &read::<ApplyIdInput>(input)?.id)?),
            "live" => output(detail::live(run)?),
            "costs" => output(detail::costs(run, &read::<ApplyCostsInput>(input)?)?),
            "live_picture" => output(detail::live_picture(run)?),
            "resume_drawing" => output(detail::resume_drawing(
                run,
                &read::<ApplyIdInput>(input)?.id,
            )?),
            "questions" => output(views::questions(run)?),
            "picture" => output(detail::picture(run, &read::<ApplyPictureInput>(input)?)?),
            "profile" => output(views::profile(run)?),
            _ => Err(AppError::not_found(format!(
                "Auto Apply has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        actions::act(self.running()?, name, input)
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        actions::undo(self.running()?, token)
    }
}
