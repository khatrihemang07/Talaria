//! The contract every module implements. Modules never import each other.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::asking;
use crate::{
    Ai, AiPurpose, AppError, ComingUp, Figure, FreshRow, ItemRef, Note, SettingDef, SettingValue,
    SettingValues, WaitingItem,
};
use crate::{OfferWork, Offers, Take};

/// A capability a module needs from the device.
#[derive(Debug, Clone)]
pub struct PrerequisiteDef {
    /// Capability id the host reports.
    pub id: &'static str,
    /// What it is, for the user, such as "A mail account".
    pub label: &'static str,
}

/// What a module is. Constant for the life of the module.
#[derive(Debug, Clone)]
pub struct Manifest {
    /// Stable id, also its settings table and data folder.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// One line about it.
    pub description: &'static str,
    /// What the device must have before it can be turned on.
    pub prerequisites: Vec<PrerequisiteDef>,
    /// Settings the shell draws for it.
    pub settings: Vec<SettingDef>,
    /// The hash of its TypeScript, from its generated `contracts.rs`.
    pub contract: &'static str,
    /// Whether its undo tokens still work after it starts again.
    pub undo_survives_restart: bool,
    /// What it uses AI for. A request must name one of these.
    pub ai_purposes: Vec<AiPurpose>,
    /// Actions Activity does not record, because they change nothing worth reading later or the
    /// module records their result itself. They must be safe to run twice.
    pub quiet_acts: &'static [&'static str],
    /// What it gives other modules the user allows, through [`Module::offer`].
    pub offers: &'static [&'static str],
    /// What it asks of other modules, each allowed by a switch of its own settings.
    pub takes: &'static [Take],
}

/// Rewords an entry by its undo token.
pub(crate) type Amend =
    Arc<dyn Fn(&str, Option<&str>, bool) -> Result<bool, AppError> + Send + Sync>;

/// The device that asked for a change. A module keeps it, with what it has still to do, and hands
/// it back to [`ModuleContext::record_for`]; it reads nothing of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asker {
    device_id: Option<String>,
    device: String,
}

impl Asker {
    /// Its id, absent for the engine's own device, and its name.
    pub(crate) fn parts(&self) -> (Option<String>, String) {
        (self.device_id.clone(), self.device.clone())
    }
}

/// Keeps an entry, with the token of its undo if it has one, as the engine's own or a device's.
pub(crate) type Record =
    Arc<dyn Fn(Note, Option<&str>, Option<&Asker>) -> Result<(), AppError> + Send + Sync>;

/// What the engine gives a running module.
#[derive(Clone)]
pub struct ModuleContext {
    pub(crate) data_dir: PathBuf,
    pub(crate) settings: Arc<dyn Fn() -> SettingValues + Send + Sync>,
    pub(crate) changed: Arc<dyn Fn() + Send + Sync>,
    pub(crate) record: Record,
    pub(crate) amend: Amend,
    pub(crate) ai: Ai,
    pub(crate) offers: Offers,
}

impl ModuleContext {
    /// The module's own data folder.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Its settings as they are now, defaults filled in.
    pub fn settings(&self) -> SettingValues {
        (self.settings)()
    }

    /// Tells the interface that something changed.
    pub fn changed(&self) {
        (self.changed)();
    }

    /// Keeps in Activity something the module did by itself. What the user asks for is
    /// recorded by the engine and must not be recorded here.
    pub fn record(&self, note: Note) -> Result<(), AppError> {
        (self.record)(note, None, None)
    }

    /// As [`Self::record`], for something done by itself that the user can take back: the entry
    /// offers Undo, which calls [`Module::undo`] with `token`, like that of an action.
    pub fn record_undoable(&self, note: Note, token: &str) -> Result<(), AppError> {
        (self.record)(note, Some(token), None)
    }

    /// Who asked for the action under way on this thread, to say later that what follows from it
    /// was theirs. `None` outside [`Module::act`].
    pub fn asker(&self) -> Option<Asker> {
        asking().map(|(device_id, device)| Asker { device_id, device })
    }

    /// As [`Self::record`], or with a `token` as [`Self::record_undoable`], for what follows from
    /// something `asker` asked for: the entry says it came from their device.
    pub fn record_for(
        &self,
        asker: &Asker,
        note: Note,
        token: Option<&str>,
    ) -> Result<(), AppError> {
        (self.record)(note, token, Some(asker))
    }

    /// Rewords the module's own newest entry whose action offered the undo `token`, and offers
    /// that undo or withdraws it, for an action whose outcome is only known later: what it says
    /// stays true. An entry already undone is left as it is. `false` when there is no such entry,
    /// which includes an action that has not returned yet.
    pub fn amend(
        &self,
        token: &str,
        title: Option<&str>,
        undoable: bool,
    ) -> Result<bool, AppError> {
        (self.amend)(token, title, undoable)
    }

    /// The way to what other modules offer.
    pub fn offers(&self) -> Offers {
        self.offers.clone()
    }

    /// The way to AI, for as long as the module runs.
    pub fn ai(&self) -> Ai {
        self.ai.clone()
    }
}

/// An entry with the moment it belongs to, used to merge modules' lists.
#[derive(Debug, Clone)]
pub struct Timed<T> {
    /// Sortable moment, such as `2026-12-26T10:20`.
    pub at: String,
    /// The entry.
    pub value: T,
}

/// What a module offers Home.
#[derive(Debug, Default)]
pub struct HomeContribution {
    /// Waiting items, timed by when they started waiting.
    pub waiting: Vec<Timed<WaitingItem>>,
    /// Figures.
    pub figures: Vec<Figure>,
    /// A heading and new things under it.
    pub fresh: Option<(String, Vec<FreshRow>)>,
    /// Dated things ahead.
    pub coming_up: Vec<ComingUp>,
}

/// The result of an action inside a module.
#[derive(Debug, Clone)]
pub struct Change {
    /// What happened, for the user.
    pub message: String,
    /// Token for [`Module::undo`].
    pub undo: Option<String>,
    /// Its title in Activity.
    pub title: String,
    /// Its second line in Activity. Never a message body, a setting's value or a secret.
    pub detail: String,
    /// The item it was about.
    pub item: Option<ItemRef>,
}

/// A self-contained area of Talaria.
pub trait Module: Send {
    /// Identity, prerequisites and settings.
    fn manifest(&self) -> Manifest;

    /// Called when turned on, and at launch. Must cope with being called again after a failure.
    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError>;

    /// Called when turned off, and at quit. Data is kept.
    fn stop(&mut self) -> Result<(), AppError>;

    /// What it offers Home.
    fn home(&self) -> Result<HomeContribution, AppError> {
        Ok(HomeContribution::default())
    }

    /// Reads its own data.
    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let _ = input;
        Err(AppError::not_found(format!(
            "There is nothing called {name} to read."
        )))
    }

    /// Changes something.
    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        let _ = input;
        Err(AppError::not_found(format!(
            "There is no action called {name}."
        )))
    }

    /// Takes an action back.
    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        let _ = token;
        Err(AppError::not_found("That can no longer be undone."))
    }

    /// Something new came at `from` for its offer `offer`, which the user allowed this module to
    /// take. Also once when it starts, and when the link is turned on. Nothing slow is done
    /// here: the module asks for it by itself.
    fn news(&mut self, from: &str, offer: &str) {
        let _ = (from, offer);
    }

    /// Answers a module the user allowed to ask, named `to`, for an offer in the manifest.
    /// Called with the module's lock held, so it only takes what the work needs: the work then
    /// runs with no lock held and may use the network.
    fn offer(&self, offer: &str, to: &str, input: Value) -> Result<OfferWork, AppError> {
        let _ = (to, input);
        Err(AppError::not_found(format!(
            "There is no offer called {offer}."
        )))
    }

    /// Whether an offer could be answered now, or why not.
    fn offer_ready(&self, offer: &str) -> Result<(), AppError> {
        let _ = offer;
        Ok(())
    }

    /// Rules a setting must meet beyond its definition.
    fn check_setting(&self, key: &str, value: &SettingValue) -> Result<(), AppError> {
        let _ = (key, value);
        Ok(())
    }
}
