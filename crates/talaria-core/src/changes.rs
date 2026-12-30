//! Everything that changes something, each recorded in Activity. The engine's locking rule is in
//! `engine.rs`.

use std::sync::Mutex;
use std::{fs, io};

use serde_json::{Map, Value};

use crate::activity::{self, Begin, Draft};
use crate::ai::asking_from;
use crate::engine::{Engine, accepts, lock};
use crate::settings::{Store, merge_core, table_mut};
use crate::slot::{Running, Slot};
use crate::{
    AppError, Caller, Change, CoreSettings, ErrorCode, ModuleInfo, ModuleState, Note, Outcome,
    SettingValue, SettingValues, Touched, UndoToken,
};

/// Settings that only lay out the window: not worth remembering.
const LAYOUT: [&str; 5] = [
    "sidebarWidth",
    "sidebarCollapsed",
    "figuresCollapsed",
    "theme",
    "textSize",
];

impl Engine {
    /// Turns a module on or off. A module that will not start is listed as failed.
    pub fn set_enabled(
        &self,
        caller: &Caller,
        id: &str,
        enabled: bool,
    ) -> Result<Vec<ModuleInfo>, AppError> {
        let slot = self.slot(id)?;
        if enabled {
            self.require_engine()?;
        }
        self.wait_started();
        let turned = if enabled { "Turned on" } else { "Turned off" };
        let draft = draft(Some(id), "module", slot.manifest.name, turned);
        let Begin::Run(entry) = self.log.begin(&draft, caller, &self.now())? else {
            return Ok(self.modules());
        };
        let result = slot.with(|running| {
            let result = self.switch(slot, running, enabled);
            match (&result, &running.state) {
                (Err(e), _) => entry.failed(e),
                (Ok(()), ModuleState::Failed { reason }) => entry.fell_short(reason),
                (Ok(()), _) => entry.done(&draft, None, None),
            }
            result
        });
        self.changed_unless_refused(&result, Touched::Everything);
        result.map(|()| self.modules())
    }

    pub(crate) fn switch(
        &self,
        slot: &Slot,
        running: &mut Running,
        enabled: bool,
    ) -> Result<(), AppError> {
        if enabled
            && let Some(reason) = self.unmet(&slot.manifest, running.state == ModuleState::On)
        {
            return Err(AppError::new(ErrorCode::Prerequisite, reason));
        }
        self.save_enabled(slot, enabled)?;
        if !enabled {
            Self::stop(slot, running);
        } else if running.state != ModuleState::On {
            self.start(slot, running);
        }
        Ok(())
    }

    pub(crate) fn save_enabled(&self, slot: &Slot, enabled: bool) -> Result<(), AppError> {
        lock(&self.store).update(|doc| {
            if let Some(table) = table_mut(doc, slot.manifest.id) {
                table.insert("enabled".into(), enabled.into());
            }
        })
    }

    /// Turns a module off in memory; it is off whatever it says.
    fn stop(slot: &Slot, running: &mut Running) {
        slot.ai.end_session(slot.manifest.id);
        if running.state == ModuleState::On {
            let _ = slot.contained(running, |m| m.stop());
        }
        running.state = ModuleState::Off;
    }

    /// Stops a module, deletes its data, settings and Activity, and leaves it off.
    pub fn remove_data(&self, caller: &Caller, id: &str) -> Result<Outcome, AppError> {
        let slot = self.slot(id)?;
        self.wait_started();
        let draft = draft(Some(id), "data", slot.manifest.name, "Data removed");
        let entry = match self.log.begin(&draft, caller, &self.now())? {
            Begin::Run(entry) => entry,
            Begin::Made(answer) => return kept(answer),
        };
        let outcome = Outcome {
            message: format!("{} data removed.", slot.manifest.name),
            undo: None,
        };
        let removed = slot.with(|running| {
            let removed = self.delete(slot, running);
            match &removed {
                Ok(()) => entry.removed(id, &draft, answer(&outcome)),
                Err(e) => entry.failed(e),
            }
            removed
        });
        // It may be off now even if removal failed.
        self.changed(Touched::Everything);
        removed.map(|()| outcome)
    }

    fn delete(&self, slot: &Slot, running: &mut Running) -> Result<(), AppError> {
        // Off on disk first, so that a failure part way cannot bring it back at launch.
        self.save_enabled(slot, false)?;
        Self::stop(slot, running);
        slot.ai.drain(slot.manifest.id);
        slot.ai.record.unlink(slot.manifest.id);
        match fs::remove_dir_all(self.module_dir(slot.manifest.id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                let name = slot.manifest.name;
                Err(AppError::io(
                    format!("{name} is off, but its data could not be removed."),
                    e,
                ))
            }
            _ => lock(&self.store).update(|doc| {
                doc.remove(slot.manifest.id);
            }),
        }
    }

    /// Changes some of the shell's settings; all or none.
    pub fn set_settings(
        &self,
        caller: &Caller,
        patch: &Map<String, Value>,
    ) -> Result<CoreSettings, AppError> {
        let changed: Vec<_> = patch
            .keys()
            .filter(|k| !LAYOUT.contains(&k.as_str()))
            .map(|k| format!("{} changed", label(k)))
            .collect();
        if changed.is_empty() {
            let next = self.save_settings(patch)?;
            self.changed(Touched::Everything);
            return Ok(next);
        }
        // Refused before anything is stored.
        Self::merged(&lock(&self.store), patch)?;
        let draft = draft(None, "setting", "Talaria settings", &changed.join(", "));
        let Begin::Run(entry) = self.log.begin(&draft, caller, &self.now())? else {
            return Ok(self.settings());
        };
        let result = self.save_settings(patch);
        match &result {
            Ok(_) => entry.done(&draft, None, None),
            Err(e) => entry.failed(e),
        }
        self.changed(Touched::Everything);
        result
    }

    fn merged(store: &Store, patch: &Map<String, Value>) -> Result<CoreSettings, AppError> {
        patch.iter().try_fold(store.core(), |next, (key, value)| {
            merge_core(&next, key, value)
        })
    }

    fn save_settings(&self, patch: &Map<String, Value>) -> Result<CoreSettings, AppError> {
        let mut store = lock(&self.store);
        let next = Self::merged(&store, patch)?;
        let written = toml::Table::try_from(&next)
            .map_err(|e| AppError::io("Settings could not be saved.", e))?;
        store.update(|doc| {
            if let Some(table) = table_mut(doc, "core") {
                for key in patch.keys() {
                    if let Some(value) = written.get(key) {
                        table.insert(key.clone(), value.clone());
                    }
                }
            }
        })?;
        Ok(next)
    }

    /// Changes one module setting.
    pub fn set_module_setting(
        &self,
        caller: &Caller,
        id: &str,
        key: &str,
        value: SettingValue,
    ) -> Result<SettingValues, AppError> {
        let slot = self.slot(id)?;
        let def = slot
            .manifest
            .settings
            .iter()
            .find(|d| d.key == key)
            .ok_or_else(|| AppError::validation(format!("There is no setting called {key}.")))?;
        if !accepts(&def.control, &value) {
            return Err(AppError::validation(format!(
                "That is not a valid value for {}.",
                def.label
            )));
        }
        self.wait_started();
        let draft = draft(
            Some(id),
            "setting",
            &format!("{} settings", slot.manifest.name),
            &format!("{} changed", def.label),
        );
        let Begin::Run(entry) = self.log.begin(&draft, caller, &self.now())? else {
            return self.module_settings(id);
        };
        let turned_on = value == SettingValue::Bool(true);
        // Asked even when the module is off, so bad values never reach the file.
        let result = slot.with(|running| {
            let result = Self::store_setting(&self.store, slot, running, key, value);
            match &result {
                Ok(()) => entry.done(&draft, None, None),
                Err(e) => entry.failed(e),
            }
            result
        });
        self.changed_unless_refused(&result, Touched::Everything);
        result?;
        // A link that was just allowed: what is there already is news to the asker.
        for take in slot.manifest.takes.iter().filter(|t| t.setting == key) {
            if turned_on {
                self.news_for(slot, take);
            }
        }
        self.module_settings(id)
    }

    fn store_setting(
        store: &Mutex<Store>,
        slot: &Slot,
        running: &mut Running,
        key: &str,
        value: SettingValue,
    ) -> Result<(), AppError> {
        if let Err(e) = slot.contained(running, |m| m.check_setting(key, &value)) {
            if !e.spares_module() {
                slot.fail(running, e.message.clone());
            }
            return Err(e);
        }
        let stored = match value {
            SettingValue::Bool(b) => toml::Value::Boolean(b),
            SettingValue::Text(s) => toml::Value::String(s),
        };
        lock(store).update(|doc| {
            if let Some(table) = table_mut(doc, slot.manifest.id) {
                table.insert(key.into(), stored);
            }
        })
    }

    /// Changes something in a module.
    pub fn act(
        &self,
        caller: &Caller,
        module: &str,
        name: &str,
        input: Value,
    ) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let slot = self.slot(module)?;
        self.wait_started();
        if slot.manifest.quiet_acts.contains(&name) {
            let result =
                asking_from(caller, || slot.call(|m| m.act(name, input))).map(|c| outcome(slot, c));
            self.changed_unless_refused(&result, Touched::Module(slot.manifest.id));
            return result;
        }
        // Named after the action until the module says what it did.
        let mut entry_draft = draft(Some(module), "action", &spoken(name), slot.manifest.name);
        let entry = match self.log.begin(&entry_draft, caller, &self.now())? {
            Begin::Run(entry) => entry,
            Begin::Made(answer) => return kept(answer),
        };
        let result = slot.call_then(
            |m| asking_from(caller, || m.act(name, input)),
            |result| match result {
                Ok(change) => {
                    entry_draft.title.clone_from(&change.title);
                    entry_draft.detail.clone_from(&change.detail);
                    entry_draft.item.clone_from(&change.item);
                    let undo = change.undo.clone();
                    let outcome = outcome(slot, change);
                    entry.done(&entry_draft, undo.as_deref(), answer(&outcome));
                    Ok(outcome)
                }
                Err(e) => {
                    entry.failed(&e);
                    Err(e)
                }
            },
        );
        self.changed_unless_refused(&result, Touched::Module(slot.manifest.id));
        result
    }

    /// Takes an action back.
    pub fn undo(&self, caller: &Caller, undo: &UndoToken) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let slot = self.slot(&undo.module)?;
        self.wait_started();
        let original = self.log.title_of(undo);
        let draft = draft(
            Some(&undo.module),
            "undo",
            "Undo",
            original.as_deref().unwrap_or(slot.manifest.name),
        );
        let entry = match self.log.begin(&draft, caller, &self.now())? {
            Begin::Run(entry) => entry,
            Begin::Made(answer) => return kept(answer),
        };
        let result = slot.call_then(
            |m| m.undo(&undo.token),
            |result| match result {
                Ok(change) => {
                    let outcome = outcome(slot, change);
                    entry.undid(undo, &self.now(), answer(&outcome));
                    Ok(outcome)
                }
                Err(e) => {
                    if e.code == ErrorCode::NotFound {
                        self.log.forget_tokens(&undo.module, Some(&undo.token));
                    }
                    entry.failed(&e);
                    Err(e)
                }
            },
        );
        self.changed(Touched::Module(slot.manifest.id));
        result
    }

    /// Keeps in Activity something that did not come through the API, such as a device
    /// paired or removed. A repeated failure updates its entry instead of adding one.
    pub fn note(&self, caller: &Caller, note: Note) -> Result<(), AppError> {
        self.log.note(None, note, None, caller, &self.now())?;
        self.changed(Touched::Everything);
        Ok(())
    }

    /// Makes a change the engine does not make itself, such as removing a paired device,
    /// and records it: stored before `work` runs, run at most once per request number, and
    /// not run at all if it cannot be stored. A refusal from `work` leaves no entry.
    pub fn recorded(
        &self,
        caller: &Caller,
        note: Note,
        work: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let mut draft = draft(None, &note.kind, &note.title, &note.detail);
        draft.item = note.item;
        let Begin::Run(entry) = self.log.begin(&draft, caller, &self.now())? else {
            return Ok(());
        };
        let result = work();
        match &result {
            Ok(()) => entry.done(&draft, None, None),
            Err(e) => entry.failed(e),
        }
        self.changed_unless_refused(&result, Touched::Everything);
        result
    }

    /// As [`Self::recorded`], for a change that answers: asked again, it gives the same answer.
    pub(crate) fn recorded_answering(
        &self,
        caller: &Caller,
        note: Note,
        work: impl FnOnce() -> Result<Outcome, AppError>,
    ) -> Result<Outcome, AppError> {
        let draft = draft(None, &note.kind, &note.title, &note.detail);
        let entry = match self.log.begin(&draft, caller, &self.now())? {
            Begin::Run(entry) => entry,
            Begin::Made(made) => return kept(made),
        };
        let result = work();
        match &result {
            Ok(outcome) => entry.done(&draft, None, answer(outcome)),
            Err(e) => entry.failed(e),
        }
        self.changed_unless_refused(&result, Touched::Everything);
        result
    }

    /// Tells the host after a change or a failure, which is in Activity; a refusal left nothing.
    fn changed_unless_refused<T>(&self, result: &Result<T, AppError>, touched: Touched) {
        if result.as_ref().map_or_else(|e| !e.is_callers(), |_| true) {
            self.changed(touched);
        }
    }
}

fn draft(module: Option<&str>, kind: &str, title: &str, detail: &str) -> Draft {
    Draft {
        module: module.map(Into::into),
        kind: kind.into(),
        title: title.into(),
        detail: detail.into(),
        item: None,
    }
}

/// An action's name as words: `no_reply_needed` reads "No reply needed".
fn spoken(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut letters = words.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// What a shell setting is called.
fn label(key: &str) -> &str {
    match key {
        "scene" => "Landscape",
        "figuresOrder" => "Figures order",
        "figuresHidden" => "Shown figures",
        "menuBarIcon" => "Menu bar icon",
        "openAtLogin" => "Open at login",
        other => other,
    }
}

fn answer(outcome: &Outcome) -> Option<Value> {
    serde_json::to_value(outcome).ok()
}

/// The answer given before. Without it, whether it was made cannot be told any more.
fn kept(answer: Option<Value>) -> Result<Outcome, AppError> {
    answer
        .and_then(|a| serde_json::from_value(a).ok())
        .ok_or_else(activity::unconfirmed)
}

fn outcome(slot: &Slot, change: Change) -> Outcome {
    Outcome {
        message: change.message,
        undo: change.undo.map(|token| UndoToken {
            module: slot.manifest.id.into(),
            token,
        }),
    }
}
