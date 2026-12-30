//! Mail. What it does and why is in `docs/modules/mail.md`.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{
    AiPurpose, AppError, Change, ChoiceOption, HomeContribution, Manifest, Module, ModuleContext,
    OfferWork, SettingControl, SettingDef, SettingValue,
};

mod about;
mod actions;
mod ai;
mod codes;
mod compose;
mod contracts;
mod dates;
mod fetch;
mod files;
mod folders;
mod gmail;
mod google;
mod handover;
mod html;
mod icons;
mod images;
#[cfg(feature = "invented")]
mod invented;
mod items;
mod marks;
mod outbox;
mod parse;
mod place;
mod quota;
mod read;
mod record;
mod rules;
mod run;
mod send;
mod service;
mod setup;
mod shelf;
mod shelving;
mod statements;
mod store;
mod sync;
mod talk;
mod tidy;
mod types;
mod undo;
mod views;

pub use contracts::MAIL as CONTRACT;
#[cfg(feature = "steps")]
pub use setup::Steps;
pub use setup::{Clock, Endpoints, Marker, Opener, Pace, Reach, Setup, Sites};
pub use types::{ACTS, QUERIES, types};

use items::{MailFolderInput, MailFolderPreviewInput, MailIconInput, MailSearchInput};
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

    fn open(&mut self, ctx: ModuleContext, seed: bool) -> Result<(), AppError> {
        let run = Run::open(self.setup.clone(), ctx)?;
        run.begin(seed)?;
        // What was read before is there to be asked for again.
        about::news(&run);
        self.run = Some(run);
        Ok(())
    }

    /// Deletes held mail, the outbox and the secrets.
    fn disconnect(&mut self) -> Result<Change, AppError> {
        let run = self.running()?.clone();
        let Some(address) = run.known_address() else {
            return Err(AppError::validation("No Google account is connected."));
        };
        // Records outlive the connection; a code in one does not.
        run.db(|db| record::drop_codes(db, None, |_, _, _| false))?;
        run.stop();
        run.service.sign_out();
        run::erase(run.ctx.data_dir(), true)?;
        self.run = None;
        self.open(run.ctx.clone(), false)?;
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

/// Settings that shape what is written by AI, shown together.
fn writing(setting: SettingDef) -> SettingDef {
    SettingDef {
        group: Some("Writing".into()),
        ..setting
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
                writing(setting(
                    "about",
                    "About you",
                    SettingControl::Text {
                        default: String::new(),
                        multiline: true,
                        placeholder: Some(
                            "Who you are and how you write, for replies by AI".into(),
                        ),
                    },
                )),
                setting(
                    "reading",
                    "Read mail with AI to sort it",
                    SettingControl::Toggle { default: true },
                ),
                setting(
                    "icons",
                    "Show senders' icons",
                    SettingControl::Toggle { default: true },
                ),
                writing(setting(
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
                )),
            ],
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![
                AiPurpose {
                    id: "reply",
                    label: "Replies",
                    light: false,
                },
                AiPurpose {
                    id: read::PURPOSE,
                    label: "Sorting mail",
                    light: true,
                },
                AiPurpose {
                    id: talk::PURPOSE,
                    label: "Questions about mail",
                    light: false,
                },
            ],
            quiet_acts: &[
                "opened",
                "check_now",
                "connect_cancel",
                "stop_writing",
                "file_get",
                // The send's own entry says what became of the mail.
                "discard_unsent",
                // Recorded once the file is there.
                "file_save",
                #[cfg(feature = "steps")]
                "test_place",
            ],
            offers: &[
                handover::OFFER,
                statements::OFFER,
                about::ABOUT,
                about::PLACED,
            ],
            takes: &[],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.stop()?;
        #[cfg(feature = "invented")]
        let fresh = !std::mem::replace(&mut self.started, true) && self.setup.invented_mailbox();
        #[cfg(feature = "invented")]
        if fresh {
            run::erase(ctx.data_dir(), false)?;
        }
        #[cfg(not(feature = "invented"))]
        let fresh = false;
        self.open(ctx, fresh)
    }

    fn stop(&mut self) -> Result<(), AppError> {
        if let Some(run) = self.run.take() {
            run.stop();
        }
        Ok(())
    }

    fn offer(&self, offer: &str, to: &str, input: Value) -> Result<OfferWork, AppError> {
        match offer {
            handover::OFFER => handover::offer(self.running()?, to, input),
            statements::OFFER => statements::offer(self.running()?, to, input),
            about::ABOUT => about::about(self.running()?, to, input),
            about::PLACED => about::placed(self.running()?, input),
            _ => Err(AppError::not_found(format!(
                "Mail has nothing to offer called {offer}."
            ))),
        }
    }

    fn offer_ready(&self, offer: &str) -> Result<(), AppError> {
        match offer {
            about::ABOUT | about::PLACED => about::ready(self.running()?),
            _ => handover::ready(self.running()?),
        }
    }

    fn check_setting(&self, _: &str, _: &SettingValue) -> Result<(), AppError> {
        // Mail refuses no value; the workers are told that one is on its way.
        if let Some(run) = &self.run {
            run.look_again();
        }
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        views::home(self.running()?)
    }

    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let run = self.running()?;
        match name {
            "overview" => output(shelf::overview(run)?),
            "inbox" => output(shelf::inbox(run)?),
            "folder" => {
                let input: MailFolderInput = read(input)?;
                output(shelf::folder(run, &input)?)
            }
            "list" => output(views::list(run, read::<MailListInput>(input)?)?),
            "search" => output(shelf::search(run, &read::<MailSearchInput>(input)?.text)?),
            "sorting" => output(shelf::sorting(run)?),
            "folder_preview" => output(talk::preview(run, read::<MailFolderPreviewInput>(input)?)?),
            "conversation" => output(views::conversation(run, &read::<MailIdInput>(input)?.id)?),
            "icon" => output(icons::get(run, &read::<MailIconInput>(input)?.domain)?),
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
        let run = self.running()?;
        let done = actions::act(run, name, input)?;
        // What the user moved may now be, or no longer be, one to hand over.
        if matches!(
            name,
            "move" | "trash" | "restore" | "archive" | "to_inbox" | "say" | "folder_merge"
        ) {
            about::news(run);
        }
        Ok(done)
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        let run = self.running()?;
        let done = actions::undo(run, token)?;
        about::news(run);
        Ok(done)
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
