//! Transactions. What it does and why is in `docs/modules/money.md`.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{
    AppError, Change, ErrorCode, HomeContribution, Manifest, Module, ModuleContext,
    PrerequisiteDef, SettingControl, SettingDef, SettingValue, Take,
};

mod actions;
mod book;
mod categories;
mod contracts;
mod count;
mod derive;
mod from_mail;
mod guess;
mod ids;
mod intake;
#[cfg(feature = "invented")]
mod invented;
mod mask;
mod model;
mod monthly;
mod passwords;
mod reader;
mod run;
mod same;
mod setup;
mod statements;
mod store;
mod text;
#[allow(clippy::doc_markdown)] // Its comments go into the TypeScript as they are.
mod types;
mod undo;
mod views;

pub use contracts::MONEY as CONTRACT;
pub use reader::process::{ProcessReader, find_uv};
pub use reader::{Ask, Reader};
pub use setup::{Clock, Setup};
pub use types::{ACTS, QUERIES, types};

use run::Run;
use types::{MoneyIdInput, MoneyReaderState};
use views::{account, analysis, balances, list, more, overview};

/// The capability the host reports where `uv` is.
pub const UV: &str = "uv";

/// The Transactions module.
pub struct Money {
    setup: Setup,
    run: Option<Arc<Run>>,
    /// The invented statements start over with the app.
    #[cfg(feature = "invented")]
    started: bool,
}

impl Money {
    /// Transactions as the host sets it up.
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
            .ok_or_else(|| AppError::validation("Transactions is turned off."))
    }
}

/// A module that is dropped writes nothing more, as after a crash.
impl Drop for Money {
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

/// An action that is not worth an entry: its result is recorded when there is one.
fn quiet(message: &str, title: &str) -> Change {
    Change {
        message: message.into(),
        undo: None,
        title: title.into(),
        detail: String::new(),
        item: None,
    }
}

fn set_up_again(run: &Run) -> Result<Change, AppError> {
    run.with(|inner| {
        if inner.reader.state != MoneyReaderState::Failed {
            return Err(AppError::validation("The reader does not need setting up."));
        }
        inner.reader.state = MoneyReaderState::SettingUp;
        inner.reader.reason = None;
        Ok(())
    })?;
    run.wake();
    Ok(quiet("Setting it up.", "Reader set up again"))
}

impl Module for Money {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "money",
            name: "Transactions",
            description: "Shows where your money goes, from statement files",
            prerequisites: if self.setup.needs_uv {
                vec![PrerequisiteDef {
                    id: UV,
                    label: "The uv tool, which sets up the statement reader",
                }]
            } else {
                Vec::new()
            },
            settings: vec![
                SettingDef {
                    key: from_mail::SETTING.into(),
                    label: "Get statements from Mail".into(),
                    help: Some(
                        "Mail hands over the files of statement mails from senders you approve, \
                         and nothing else of them."
                            .into(),
                    ),
                    group: Some("Statements from Mail".into()),
                    control: SettingControl::Toggle { default: false },
                },
                SettingDef {
                    key: guess::SETTING.into(),
                    label: "Guess categories with AI".into(),
                    help: Some(
                        "AI is sent the names of shops nobody placed and your category names, \
                         but for Family and People. Never people, amounts or statements."
                            .into(),
                    ),
                    group: Some("Categories".into()),
                    control: SettingControl::Toggle { default: false },
                },
            ],
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![guess::PURPOSE],
            // What a look brings is recorded when it does.
            quiet_acts: &["add_file", "mail_find", "mail_check"],
            offers: &[],
            takes: &[Take {
                from: from_mail::FROM,
                offer: from_mail::OFFER,
                setting: from_mail::SETTING,
            }],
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
        intake::clear_old(ctx.data_dir());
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

    fn check_setting(&self, key: &str, value: &SettingValue) -> Result<(), AppError> {
        // Turned on or off: the threads that ask Mail see it at once.
        if key == from_mail::SETTING
            && let Some(run) = &self.run
        {
            from_mail::link(run, *value == SettingValue::Bool(true));
            run.post_wake();
        }
        if key == guess::SETTING
            && let Some(run) = &self.run
        {
            run.guess.turn(*value == SettingValue::Bool(true));
        }
        Ok(())
    }

    fn news(&mut self, from: &str, offer: &str) {
        if (from, offer) == (from_mail::FROM, from_mail::OFFER)
            && let Some(run) = &self.run
        {
            from_mail::news(run);
        }
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        overview::home(self.running()?)
    }

    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let run = self.running()?;
        let id = |input| read::<MoneyIdInput>(input).map(|i| i.id);
        match name {
            "overview" => output(overview::overview(run)?),
            "transactions" => output(list::list(run, read(input)?)?),
            "transaction" => output(list::transaction(run, &id(input)?)?),
            "payee" => output(list::payee(run, &id(input)?)?),
            "monthly" => output(more::monthly(run)?),
            "balances" => output(balances::balances(run, read(input)?)?),
            "analysis" => output(analysis::analysis(run, read(input)?)?),
            "account" => output(account::account(run, read(input)?)?),
            "who" => output(more::who(run)?),
            "stop" => output(more::stop(run, &id(input)?)?),
            "holdings" => output(more::holdings(run)?),
            "mail" => output(from_mail::mail(run)?),
            _ => Err(AppError::not_found(format!(
                "Transactions has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        let run = self.running()?;
        let id = |input| read::<MoneyIdInput>(input).map(|i| i.id);
        let changed = match name {
            "add_file" => {
                intake::add(run, read(input)?)?;
                quiet("Added.", "Statement added")
            }
            "set_up_again" => set_up_again(run)?,
            "mail_find" => {
                from_mail::ask_again(run, from_mail::Job::Find { then_fetch: false })?;
                // The page shows what is under way: nothing more is said.
                quiet("", "Looked for senders")
            }
            "mail_check" => {
                from_mail::ask_again(run, from_mail::Job::All)?;
                quiet("", "Checked Mail")
            }
            "mail_sender" => from_mail::sender(run, read(input)?)?,
            "password" => statements::password(run, read(input)?)?,
            "accept_account" => statements::accept(run, read(input)?)?,
            "count_anyway" => statements::count_anyway(run, &id(input)?)?,
            "leave_out" => statements::leave_out(run, &id(input)?)?,
            "statement_remove" => statements::remove(run, &id(input)?)?,
            "categorise" => actions::categorise(run, read(input)?)?,
            "place" => actions::place(run, read(input)?)?,
            "rename_payee" => actions::rename_payee(run, read(input)?)?,
            "note" => actions::note(run, read(input)?)?,
            "not_transfer" => actions::not_transfer(run, &id(input)?)?,
            "category_save" => actions::category_save(run, read(input)?)?,
            "category_remove" => actions::category_remove(run, read(input)?)?,
            "rename_account" => actions::rename_account(run, read(input)?)?,
            "rename_group" => actions::rename_group(run, read(input)?)?,
            "password_save" => {
                let saved = actions::password_save(run, read(input)?)?;
                run.wake();
                saved
            }
            "password_remove" => actions::password_remove(run, &id(input)?)?,
            _ => {
                return Err(AppError::not_found(format!("Transactions cannot {name}.")));
            }
        };
        run.ctx.changed();
        // A file may have counted, or a shop may have become one to ask about.
        run.guess.wake();
        Ok(changed)
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        undo::undo(self.running()?, token)
    }
}
