//! How one module asks another for something it offers (ADR 0008). Modules never import each
//! other: the engine carries the question and the answer, and only along a link the user allowed.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::engine::{lock, values};
use crate::settings::Store;
use crate::slot::Slot;
use crate::{AppError, ErrorCode, ModuleState, SettingValue};

/// What a module asks of another, declared in its manifest.
#[derive(Debug, Clone, Copy)]
pub struct Take {
    /// The module that gives.
    pub from: &'static str,
    /// The name of what it offers, in its manifest's `offers`.
    pub offer: &'static str,
    /// The asking module's own switch that allows it. It is off until the user turns it on.
    pub setting: &'static str,
}

/// An answer to one ask.
pub struct Offered {
    pub(crate) value: Value,
    pub(crate) delivered: Box<dyn FnOnce() -> Result<(), AppError> + Send>,
}

impl Offered {
    /// `value`, for the module that asked. `delivered` runs just before it is handed over, and
    /// only if it is: what is handed over is recorded there, and if that fails nothing is.
    pub fn new(
        value: Value,
        delivered: impl FnOnce() -> Result<(), AppError> + Send + 'static,
    ) -> Self {
        Self {
            value,
            delivered: Box::new(delivered),
        }
    }
}

/// The part of answering done with no lock held, so it may use the network.
pub type OfferWork = Box<dyn FnOnce() -> Result<Offered, AppError> + Send>;

/// A module's way to what others offer, from [`crate::ModuleContext::offers`].
#[derive(Clone)]
pub struct Offers {
    pub(crate) slots: Weak<Vec<Slot>>,
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) asker: &'static str,
}

fn refused(message: String) -> AppError {
    AppError::new(ErrorCode::Prerequisite, message)
}

fn gone() -> AppError {
    AppError::validation("Talaria is closing.")
}

fn find<'a>(slots: &'a [Slot], id: &str) -> Option<&'a Slot> {
    slots.iter().find(|s| s.manifest.id == id)
}

impl Offers {
    /// Whether the user has allowed this link.
    pub fn allowed(&self, from: &str, offer: &str) -> bool {
        let Some(slots) = self.slots.upgrade() else {
            return false;
        };
        self.check(&slots, from, offer).is_ok()
    }

    /// Why the giver of a declared link could not give now, whether or not the user has allowed
    /// it. It takes the giver's lock, so it is never called while any module's is held: from a
    /// thread of the asking module's own, not from `act` or `query`.
    pub fn unavailable(&self, from: &str, offer: &str) -> Option<String> {
        let slots = self.slots.upgrade()?;
        let asker = find(&slots, self.asker)?;
        let take = asker
            .manifest
            .takes
            .iter()
            .find(|t| t.from == from && t.offer == offer)?;
        unavailable(&slots, take)
    }

    /// The asker and the giver of a link that is declared and allowed.
    fn check<'a>(
        &self,
        slots: &'a [Slot],
        from: &str,
        offer: &str,
    ) -> Result<(&'a Slot, &'a Slot), AppError> {
        let asker = find(slots, self.asker).ok_or_else(gone)?;
        let giver = find(slots, from);
        let take = asker
            .manifest
            .takes
            .iter()
            .find(|t| t.from == from && t.offer == offer);
        let (Some(take), Some(giver)) =
            (take, giver.filter(|g| g.manifest.offers.contains(&offer)))
        else {
            return Err(refused(format!(
                "There is nothing like that to get from {from}."
            )));
        };
        let settings = values(&lock(&self.store), self.asker, &asker.manifest.settings);
        if settings.get(take.setting) != Some(&SettingValue::Bool(true)) {
            return Err(refused(format!(
                "{} is not allowed to get this from {}.",
                asker.manifest.name, giver.manifest.name
            )));
        }
        Ok((asker, giver))
    }

    /// Asks `from` for what it offers, and returns at once. It is safe to call while the asking
    /// module's own lock is held, as [`crate::Ai::ask`] is.
    ///
    /// `done` is called exactly once, on another thread, with no engine lock held: with the
    /// answer, or with why there is none. An answer that takes longer than `limit` is given up,
    /// and nothing counts as handed over.
    ///
    /// # Errors
    /// `Prerequisite` when the user has not allowed it. `done` is then never called.
    pub fn ask(
        &self,
        from: &str,
        offer: &str,
        input: Value,
        limit: Duration,
        done: impl FnOnce(Result<Value, AppError>) + Send + 'static,
    ) -> Result<(), AppError> {
        let slots = self.slots.upgrade().ok_or_else(gone)?;
        let (asker, giver) = self.check(&slots, from, offer)?;
        let (to, name) = (asker.manifest.name, giver.manifest.name);
        let (offers, from, offer) = (self.clone(), from.to_owned(), offer.to_owned());
        let wait = move || {
            let (sent, answered) = mpsc::channel();
            let (weak, giver, wanted) = (offers.slots.clone(), from.clone(), offer.clone());
            let work = thread::Builder::new()
                .name("talaria-offer".into())
                .spawn(move || {
                    let _ = sent.send(make(&weak, &giver, &wanted, to, input));
                });
            let answer = match answered.recv_timeout(limit) {
                Ok(answer) => answer,
                Err(RecvTimeoutError::Timeout) => Err(AppError::new(
                    ErrorCode::Io,
                    format!("{name} took too long to answer."),
                )),
                Err(RecvTimeoutError::Disconnected) => Err(stopped(name, work.err())),
            };
            done(answer.and_then(|offered| offers.hand_over(&from, &offer, name, offered)));
        };
        thread::Builder::new()
            .name("talaria-offer-wait".into())
            .spawn(wait)
            .map(drop)
            .map_err(|e| AppError::io("That could not be asked.", e))
    }

    /// Records the answer as given, if the user still allows it.
    fn hand_over(
        &self,
        from: &str,
        offer: &str,
        name: &str,
        offered: Offered,
    ) -> Result<Value, AppError> {
        let slots = self.slots.upgrade().ok_or_else(gone)?;
        self.check(&slots, from, offer)?;
        catch_unwind(AssertUnwindSafe(offered.delivered))
            .unwrap_or_else(|_| Err(stopped(name, None)))?;
        Ok(offered.value)
    }
}

fn stopped(name: &str, cause: Option<std::io::Error>) -> AppError {
    AppError {
        details: cause.map(|e| e.to_string()),
        ..AppError::new(
            ErrorCode::ModuleFailed,
            format!("{name} stopped unexpectedly."),
        )
    }
}

/// Asks the giver under its lock, and does the rest without it.
fn make(
    slots: &Weak<Vec<Slot>>,
    from: &str,
    offer: &str,
    to: &str,
    input: Value,
) -> Result<Offered, AppError> {
    let (work, name) = {
        let slots = slots.upgrade().ok_or_else(gone)?;
        let slot = find(&slots, from).ok_or_else(gone)?;
        (
            slot.call(|m| m.offer(offer, to, input))?,
            slot.manifest.name,
        )
    };
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(stopped(name, None)))
}

/// Why the giver of a link could not give now, for the interface. It takes the giver's lock, so
/// it is never called while another module's is held.
pub(crate) fn unavailable(slots: &[Slot], take: &Take) -> Option<String> {
    let giver = find(slots, take.from)?;
    giver.with(|running| match &running.state {
        ModuleState::Off => Some(format!("{} is turned off.", giver.manifest.name)),
        ModuleState::Failed { reason } => Some(reason.clone()),
        ModuleState::On => giver
            .contained(running, |m| m.offer_ready(take.offer))
            .err()
            .map(|e| e.message),
    })
}
