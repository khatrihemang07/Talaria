//! Mail. What it does and why is in `docs/modules/mail.md`.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{
    AiPurpose, AppError, Change, ChoiceOption, HomeContribution, Manifest, Module, ModuleContext,
    SettingControl, SettingDef,
};

mod actions;
mod ai;
mod compose;
mod contracts;
mod fetch;
mod files;
mod gmail;
mod google;
mod html;
mod images;
#[cfg(feature = "invented")]
mod invented;
mod outbox;
mod parse;
mod run;
mod service;
mod setup;
mod store;
mod sync;
mod types;
mod views;

pub use contracts::MAIL as CONTRACT;
pub use setup::{Clock, Endpoints, Marker, Opener, Pace, Reach, Setup};
pub use types::{ACTS, QUERIES, types};

use run::Run;
use types::{MailFilePartInput, MailIdInput, MailListInput};

/// The Mail module.
pub struct Mail {
    setup: Setup,
    run: Option<Arc<Run>>,
    /// The invented mailbox starts over with the app.
    #[cfg(feature = "invented")]
    started: bool,
}

impl Mail {
    /// Mail as the host sets it up.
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
            .ok_or_else(|| AppError::validation("Mail is turned off."))
    }

    fn open(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        let run = Run::open(self.setup.clone(), ctx)?;
        run.begin()?;
        self.run = Some(run);
        Ok(())
    }

    /// Deletes held mail, the outbox and the secrets, and gives the sign-in up.
    fn disconnect(&mut self) -> Result<Change, AppError> {
        let run = self.running()?.clone();
        let Some(address) = run.known_address() else {
            return Err(AppError::validation("No Google account is connected."));
        };
        run.stop();
        // Revoking goes over the network, so it happens on a thread of its own.
        if let Some(revoke) = run.service.sign_out() {
            std::thread::spawn(revoke);
        }
        run::erase(run.ctx.data_dir())?;
        self.run = None;
        self.open(run.ctx.clone())?;
        Ok(actions::change(
            "Google account disconnected.",
            "Disconnected",
            address,
        ))
    }
}

fn options(options: &[(&str, &str)]) -> Vec<ChoiceOption> {
    options
        .iter()
        .map(|(value, label)| ChoiceOption {
            value: (*value).into(),
            label: (*label).into(),
        })
        .collect()
}

fn setting(key: &str, label: &str, control: SettingControl) -> SettingDef {
    SettingDef {
        key: key.into(),
        label: label.into(),
        help: None,
        group: None,
        control,
    }
}

impl Module for Mail {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "mail",
            name: "Mail",
            description: "Reads your Gmail, and drafts replies when you ask",
            prerequisites: Vec::new(),
            settings: vec![
                setting(
                    "frequency",
                    "Check for mail",
                    SettingControl::Choice {
                        default: "5".into(),
                        options: options(&[
                            ("5", "Every 5 minutes"),
                            ("15", "Every 15 minutes"),
                            ("30", "Every 30 minutes"),
                            ("60", "Every hour"),
                        ]),
                    },
                ),
                setting(
                    "about",
                    "About you",
                    SettingControl::Text {
                        default: String::new(),
                        multiline: true,
                        placeholder: Some(
                            "Who you are and how you write, for replies by AI".into(),
                        ),
                    },
                ),
                setting(
                    "tone",
                    "Writing tone",
                    SettingControl::Choice {
                        default: "neutral".into(),
                        options: options(&[
                            ("brief", "Brief"),
                            ("neutral", "Neutral"),
                            ("warm", "Warm"),
                        ]),
                    },
                ),
            ],
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![AiPurpose {
                id: "reply",
                label: "Replies",
            }],
            quiet_acts: &[
                "opened",
                "check_now",
                // Connecting finishes later, and records `Connected` itself.
                "connect",
                "connect_cancel",
                "stop_writing",
                "file_get",
            ],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.stop()?;
        #[cfg(feature = "invented")]
        if !std::mem::replace(&mut self.started, true)
            && self.setup.invented_mailbox()
        {
            run::erase(ctx.data_dir())?;
        }
        self.open(ctx)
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
            "list" => output(views::list(run, read::<MailListInput>(input)?)?),
            "conversation" => output(views::conversation(run, &read::<MailIdInput>(input)?.id)?),
            "file_part" => output(fetch::part(run, read::<MailFilePartInput>(input)?)?),
            _ => Err(AppError::not_found(format!(
                "Mail has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        if name == "disconnect" {
            return self.disconnect();
        }
        actions::act(self.running()?, name, input)
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        actions::undo(self.running()?, token)
    }
}

fn output(value: impl serde::Serialize) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::new(
            talaria_core::ErrorCode::Internal,
            "The reply could not be written.",
        )
    })
}
