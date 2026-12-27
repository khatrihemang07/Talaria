//! What Settings does with AI connections. The `ai_*` methods of the API.

use std::hash::{BuildHasher, RandomState};
use std::sync::PoisonError;
use std::time::{Duration, SystemTime};

use toml::Table;

use super::hub::{Hub, Job};
use super::record::{Period, TEST};
use super::runner::{AiAccess, AiRequest, AiStop};
use super::store::{self, Book};
use super::types::{
    AiChoice, AiConnection, AiDraft, AiFound, AiModuleChoice, AiRequestPage, AiTarget, AiTool,
    AiUsageView, AiView,
};
use crate::engine::{Engine, lock};
use crate::{AppError, Caller, ErrorCode, Note, Outcome};

const NAME_LIMIT: usize = 60;
const TEST_LIMIT: Duration = Duration::from_mins(1);

fn note(title: &str, detail: &str) -> Note {
    Note {
        kind: "ai".into(),
        title: title.into(),
        // Cut, because it is stored before the name is checked.
        detail: detail.chars().take(NAME_LIMIT).collect(),
        ..Note::default()
    }
}

/// Whether two targets reach the same service.
fn same_service(a: &AiTarget, b: &AiTarget) -> bool {
    match (a, b) {
        (AiTarget::Endpoint { address: a, .. }, AiTarget::Endpoint { address: b, .. }) => a == b,
        (AiTarget::Tool { tool: a, .. }, AiTarget::Tool { tool: b, .. }) => a == b,
        _ => false,
    }
}

/// What a change does to a connection's saved key.
#[derive(Clone, Copy)]
enum KeyChange<'a> {
    Keep,
    Remove,
    Set(&'a str),
}

impl KeyChange<'_> {
    /// Removes the key, if there is one.
    fn remove_if(saved: bool) -> Self {
        if saved { Self::Remove } else { Self::Keep }
    }
}

fn address(target: &AiTarget) -> Option<&str> {
    match target {
        AiTarget::Endpoint { address, .. } => Some(address),
        AiTarget::Tool { .. } => None,
    }
}

impl Engine {
    /// Everything the AI page shows.
    #[must_use]
    pub fn ai_view(&self) -> AiView {
        let (mut connections, modules) = {
            let runs = self.ai.runs();
            let store = lock(&self.store);
            let book = Book::read(&store);
            let default = book.default_id();
            let connections: Vec<_> = book
                .connections
                .iter()
                .map(|c| AiConnection {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    target: c.target.clone(),
                    has_key: false,
                    status: runs.status(&c.id),
                    is_default: default == Some(c.id.as_str()),
                    light_model: c.light_model.clone(),
                })
                .collect();
            let modules = self
                .slots
                .iter()
                .map(|slot| AiModuleChoice {
                    module: slot.manifest.id.into(),
                    choice: book.choice(slot.manifest.id),
                })
                .collect();
            (connections, modules)
        };
        for c in &mut connections {
            c.has_key = address(&c.target).is_some() && self.ai.runner.has_key(&c.id);
        }
        AiView {
            tools: self.ai.runner.tools(),
            connections,
            modules,
        }
    }

    /// The command-line tools installed on the engine.
    ///
    /// # Errors
    /// When this device is not an engine.
    pub fn ai_found(&self) -> Result<Vec<AiFound>, AppError> {
        self.require_engine()?;
        Ok(self.ai.runner.found())
    }

    /// The models an endpoint offers, asked with the typed key, or with the saved key of `id` if
    /// the address is the one it was saved for.
    ///
    /// # Errors
    /// When the address is not acceptable or the endpoint does not answer.
    pub fn ai_models(
        &self,
        typed_address: &str,
        key: Option<&str>,
        id: Option<&str>,
    ) -> Result<Vec<String>, AppError> {
        self.require_engine()?;
        let wanted = self.checked_address(typed_address)?;
        let typed = key.map(str::trim).filter(|k| !k.is_empty());
        let saved = match (typed, id) {
            (None, Some(id)) => {
                // The address and the key are read as one.
                let _edit = self.ai.edits.lock().unwrap_or_else(PoisonError::into_inner);
                let target = Book::read(&lock(&self.store))
                    .get(id)
                    .map(|c| c.target.clone());
                let same = target
                    .as_ref()
                    .and_then(address)
                    .is_some_and(|saved| self.checked_address(saved).is_ok_and(|a| a == wanted));
                if same { self.ai.runner.key(id)? } else { None }
            }
            _ => None,
        };
        self.ai.runner.models(&wanted, typed.or(saved.as_deref()))
    }

    /// An endpoint's address as `check` tidies it.
    fn checked_address(&self, typed: &str) -> Result<String, AppError> {
        // Any model will do: only the address is wanted, and none may be chosen yet.
        let target = self.ai.runner.check(&AiTarget::Endpoint {
            address: typed.into(),
            model: "any".into(),
        })?;
        Ok(address(&target).unwrap_or_default().into())
    }

    /// Adds a connection or changes one.
    ///
    /// # Errors
    /// When the draft is not acceptable or cannot be saved.
    pub fn ai_connection_save(&self, caller: &Caller, draft: &AiDraft) -> Result<AiView, AppError> {
        self.require_engine()?;
        let name = draft.name.trim();
        let how = if draft.id.is_some() {
            "AI connection changed"
        } else {
            "AI connection added"
        };
        self.recorded(caller, note(how, name), || {
            self.save_connection(draft, name)
        })?;
        Ok(self.ai_view())
    }

    fn save_connection(&self, draft: &AiDraft, name: &str) -> Result<(), AppError> {
        let _edit = self.ai.edits.lock().unwrap_or_else(PoisonError::into_inner);
        let (before, taken, first, ids) = {
            let store = lock(&self.store);
            let book = Book::read(&store);
            let before = match &draft.id {
                Some(id) => {
                    let found = book.find(id)?;
                    Some((found.target.clone(), found.light_model.clone()))
                }
                None => None,
            };
            let lower = name.to_lowercase();
            let taken = book
                .connections
                .iter()
                .any(|c| Some(&c.id) != draft.id.as_ref() && c.name.to_lowercase() == lower);
            let ids: Vec<_> = book.connections.iter().map(|c| c.id.clone()).collect();
            (before, taken, book.connections.is_empty(), ids)
        };
        if name.is_empty() {
            return Err(AppError::validation("Enter a name."));
        }
        if name.chars().count() > NAME_LIMIT {
            return Err(AppError::validation(format!(
                "Use a name of at most {NAME_LIMIT} characters."
            )));
        }
        if taken {
            return Err(AppError::validation(
                "Another connection has that name. Enter a different one.",
            ));
        }
        let target = self.ai.runner.check(&draft.target)?;
        if let AiTarget::Tool {
            tool,
            token_file: Some(_),
            ..
        } = &target
            && *tool != AiTool::Claude
        {
            return Err(AppError::validation(
                "Only Claude can use a different account. Remove the token file.",
            ));
        }
        let (before, kept_light) = before.unzip();
        let light_model = match draft.light_model.as_deref().map(str::trim) {
            // Kept only while it is the same service: another one knows other models.
            None => kept_light
                .flatten()
                .filter(|_| before.as_ref().is_some_and(|b| same_service(b, &target))),
            Some("") => None,
            Some(named) => self.checked_model(&target, named)?,
        };
        let id = draft.id.clone().unwrap_or_else(|| new_id(&ids));
        let has_key = before.is_some() && self.ai.runner.has_key(&id);
        let key = match (address(&target), draft.key.as_deref().map(str::trim)) {
            (Some(new), typed) => {
                let moved = before.as_ref().is_some_and(|b| {
                    address(b).is_none_or(|old| !self.checked_address(old).is_ok_and(|a| a == new))
                });
                if has_key && moved && typed.is_none() {
                    return Err(AppError::validation(
                        "Enter the API key again, because the address changed.",
                    ));
                }
                match typed {
                    None => KeyChange::Keep,
                    Some("") => KeyChange::remove_if(has_key),
                    Some(key) => KeyChange::Set(key),
                }
            }
            (None, _) => KeyChange::remove_if(has_key),
        };
        let mut written = Table::try_from(&target)
            .map_err(|e| AppError::io("Settings could not be saved.", e))?;
        if let Some(light) = light_model {
            written.insert(store::LIGHT_MODEL.into(), light.into());
        }
        let redirected = before
            .as_ref()
            .is_some_and(|b| address(b) != address(&target));
        let save = || {
            self.with_key(&id, key, || {
                lock(&self.store).update(|doc| store::put(doc, &id, name, &written, first))
            })
        };
        if redirected {
            self.ai.holding(&id, save)?;
        } else {
            save()?;
        }
        self.ai.forget(&id);
        Ok(())
    }

    /// A model's name as `check` tidies it.
    fn checked_model(&self, target: &AiTarget, typed: &str) -> Result<Option<String>, AppError> {
        let mut asked = target.clone();
        match &mut asked {
            AiTarget::Endpoint { model, .. } => *model = typed.into(),
            AiTarget::Tool { model, .. } => *model = Some(typed.into()),
        }
        Ok(match self.ai.runner.check(&asked)? {
            AiTarget::Endpoint { model, .. } => Some(model),
            AiTarget::Tool { model, .. } => model,
        })
    }

    /// Changes a connection's key, then `settings`; the key is put back if they cannot be saved.
    fn with_key(
        &self,
        id: &str,
        key: KeyChange<'_>,
        settings: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let key = match key {
            KeyChange::Keep => return settings(),
            KeyChange::Remove => None,
            KeyChange::Set(key) => Some(key),
        };
        // A key that cannot be read must not stop a new one replacing it.
        let old = self.ai.runner.key(id).unwrap_or_default();
        self.ai.runner.set_key(id, key)?;
        settings().inspect_err(|_| {
            // Best effort: the failure to report is the settings'.
            let _ = self.ai.runner.set_key(id, old.as_deref());
        })
    }

    fn connection_name(&self, id: &str) -> String {
        Book::read(&lock(&self.store))
            .get(id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    }

    /// Removes a connection and its key. Modules using it return to the default.
    ///
    /// # Errors
    /// When there is no such connection or it cannot be removed.
    pub fn ai_connection_remove(&self, caller: &Caller, id: &str) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let name = self.connection_name(id);
        self.recorded_answering(caller, note("AI connection removed", &name), || {
            let _edit = self.ai.edits.lock().unwrap_or_else(PoisonError::into_inner);
            let (name, next) = {
                let store = lock(&self.store);
                let book = Book::read(&store);
                let name = book.find(id)?.name.clone();
                let next = (book.default_id() == Some(id))
                    .then(|| book.connections.iter().find(|c| c.id != id))
                    .flatten()
                    .map(|c| (c.id.clone(), c.name.clone()));
                (name, next)
            };
            let key = KeyChange::remove_if(self.ai.runner.has_key(id));
            self.with_key(id, key, || {
                let next = next.as_ref().map(|(id, _)| id.as_str());
                lock(&self.store).update(|doc| store::remove(doc, id, next))
            })?;
            self.ai.forget(id);
            self.ai.stop_connection(id);
            let message = match &next {
                Some((_, next)) => format!("{name} removed. {next} is now the default."),
                None => format!("{name} removed."),
            };
            Ok(Outcome {
                message,
                undo: None,
            })
        })
    }

    /// Asks a connection one very short question, and returns while it is being asked.
    ///
    /// Not kept in Activity: nothing lasting changes. A companion that repeats the request
    /// therefore runs it again, which is harmless: a test already running is left to finish, and
    /// otherwise the worst is one more tiny question.
    ///
    /// # Errors
    /// When there is no such connection or the test cannot be started.
    pub fn ai_connection_test(&self, id: &str) -> Result<AiView, AppError> {
        self.require_engine()?;
        if self.start_test(id)? {
            self.changed();
        }
        Ok(self.ai_view())
    }

    /// Whether a test was started; not when one is running.
    fn start_test(&self, id: &str) -> Result<bool, AppError> {
        let mut runs = self.ai.runs();
        let (name, target) = {
            let store = lock(&self.store);
            let book = Book::read(&store);
            let found = book.find(id)?;
            (found.name.clone(), found.target.clone())
        };
        runs.settled(id)?;
        if *runs.testing(id) {
            return Ok(false);
        }
        let generation = runs.generation(id);
        // Only to answer, as modules ask of text from others. Command Code cannot be held to that,
        // and here it is asked nothing but Talaria's own words, in an empty folder of Talaria's.
        let access = match target {
            AiTarget::Tool {
                tool: AiTool::CommandCode,
                ..
            } => AiAccess::Full,
            _ => AiAccess::Answer,
        };
        let mut request = AiRequest::new(
            access,
            TEST,
            "You are checking that a connection works.",
            "Reply with the single word: ready",
        );
        if access == AiAccess::Full {
            request.folder = Some(Hub::test_folder(self.data_dir()));
        }
        request.time_limit = TEST_LIMIT;
        let job = Job {
            module: None,
            connection: id.into(),
            name,
            target,
            request,
            asked: self.now(),
        };
        let (hub, tested) = (self.ai.clone(), id.to_string());
        self.ai
            .submit(&mut runs, job, move |result, stop: &AiStop| {
                let result = result.and_then(|answer| {
                    if answer.text.trim().is_empty() {
                        Err(AppError::new(ErrorCode::Ai, "It gave an empty answer."))
                    } else {
                        Ok(answer)
                    }
                });
                hub.tested(&tested, generation, &result, stop);
            })?;
        *runs.testing(id) = true;
        Ok(true)
    }

    /// Makes a connection the one modules use unless told otherwise.
    ///
    /// # Errors
    /// When there is no such connection or it cannot be saved.
    pub fn ai_default_set(&self, caller: &Caller, id: &str) -> Result<AiView, AppError> {
        self.require_engine()?;
        let name = self.connection_name(id);
        self.recorded(caller, note("Default AI connection changed", &name), || {
            let _edit = self.ai.edits.lock().unwrap_or_else(PoisonError::into_inner);
            let mut store = lock(&self.store);
            Book::read(&store).find(id)?;
            store.update(|doc| store::set_default(doc, id))
        })?;
        Ok(self.ai_view())
    }

    /// Chooses what a module uses.
    ///
    /// # Errors
    /// When there is no such module or connection, or it cannot be saved.
    pub fn ai_module_set(
        &self,
        caller: &Caller,
        module: &str,
        choice: &AiChoice,
    ) -> Result<AiView, AppError> {
        self.require_engine()?;
        let slot = self.slot(module)?;
        let title = format!("{} settings", slot.manifest.name);
        self.recorded(caller, note(&title, "AI changed"), || {
            let _edit = self.ai.edits.lock().unwrap_or_else(PoisonError::into_inner);
            let mut store = lock(&self.store);
            if let AiChoice::Connection { id } = choice {
                Book::read(&store).find(id)?;
            }
            let written = match choice {
                AiChoice::Default => None,
                other => Some(
                    toml::Value::try_from(other)
                        .map_err(|e| AppError::io("Settings could not be saved.", e))?,
                ),
            };
            store.update(|doc| store::set_choice(doc, slot.manifest.id, written))
        })?;
        if *choice == AiChoice::Off {
            self.ai.stop_module(slot.manifest.id);
        }
        Ok(self.ai_view())
    }
}

impl Engine {
    /// What the requests to AI came to: this month by the engine's clock, or all time.
    ///
    /// # Errors
    /// When the period is neither, or the record cannot be read.
    pub(crate) fn ai_usage(&self, period: &str) -> Result<AiUsageView, AppError> {
        let now = self.now();
        let period = match period {
            "month" => Period::Month(now.get(..7).unwrap_or_default()),
            "all" => Period::All,
            _ => return Err(AppError::validation("Choose this month or all time.")),
        };
        self.ai.record.usage(&period, &self.ai_names())
    }

    /// A page of the requests made to AI, newest first.
    ///
    /// # Errors
    /// When the record cannot be read.
    pub(crate) fn ai_requests(&self, before: Option<u32>) -> Result<AiRequestPage, AppError> {
        self.ai.record.requests(before, &self.ai_names())
    }

    /// A module's place, name and a purpose's label; ids for what is no longer there.
    fn ai_names(&self) -> impl Fn(Option<&str>, &str) -> (usize, String, String) + '_ {
        |module, purpose| {
            let Some(id) = module else {
                let label = if purpose == TEST {
                    "Connection tests"
                } else {
                    purpose
                };
                return (usize::MAX, "Talaria".into(), label.into());
            };
            let found = self
                .slots
                .iter()
                .enumerate()
                .find(|s| s.1.manifest.id == id);
            let Some((place, slot)) = found else {
                return (self.slots.len(), id.into(), purpose.into());
            };
            let label = slot
                .manifest
                .ai_purposes
                .iter()
                .find(|p| p.id == purpose)
                .map_or(purpose, |p| p.label);
            (place, slot.manifest.name.into(), label.into())
        }
    }
}

/// An id that will not come round again after its connection is gone.
fn new_id(taken: &[String]) -> String {
    loop {
        // Randomly keyed by the standard library, afresh each time.
        let id = format!("ai-{:016x}", RandomState::new().hash_one(SystemTime::now()));
        if !taken.contains(&id) {
            return id;
        }
    }
}
