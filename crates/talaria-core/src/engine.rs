//! The engine owns the modules and the settings.
//!
//! Locking, the one rule: a module's own lock is taken first, and the state lock or the Activity
//! lock only briefly inside it; neither is held while calling a module or the change listener, nor
//! while taking the other. A change is stored in Activity before the module's lock is taken, so
//! waiting for the same request number holds no lock, and is completed while it is held.

use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::{fs, io};

use serde_json::{Map, Value};

use crate::activity::{self, Begin, Draft, Filter, Log};
use crate::contracts;
use crate::settings::{Store, merge_core, table_mut};
use crate::{
    ActivityPage, AppError, Caller, Change, CoreSettings, EngineInfo, EngineStatus, ErrorCode,
    Fresh, HomeView, Manifest, Module, ModuleContext, ModuleFigures, ModuleInfo, ModuleState, Note,
    Now, Outcome, Platform, Prerequisite, PrerequisiteDef, SettingControl, SettingDef,
    SettingValue, SettingValues, UndoToken,
};

const FRESH_LIMIT: usize = 3;
const HOME_ACTIVITY: usize = 5;
/// Settings that only lay out the window: not worth remembering.
const LAYOUT: [&str; 4] = [
    "sidebarWidth",
    "sidebarCollapsed",
    "figuresCollapsed",
    "theme",
];
const TEXT_LIMIT: usize = 2000;

/// What the host knows about the device it runs on.
pub struct Device {
    /// Talaria version.
    pub version: String,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// Name of the device.
    pub device_name: String,
    /// Capability ids this device has.
    pub capabilities: BTreeSet<String>,
    /// Operating system.
    pub platform: Platform,
    /// Whether this device can be the engine at all. A phone cannot.
    pub can_be_engine: bool,
    /// What this device needs before it can be the engine.
    pub engine_prerequisites: Vec<PrerequisiteDef>,
    /// The engine's local date and time.
    pub clock: Box<dyn Fn() -> Now + Send + Sync>,
}

type Listener = OnceLock<Box<dyn Fn() + Send + Sync>>;

#[derive(Default)]
struct Flags {
    /// A call holds the module's lock.
    busy: bool,
    /// A change is waiting for that call to finish.
    pending: bool,
}

/// Delivers "something changed", holding it back while the module that said so is being called.
/// Both flags share one lock, so a change is either delivered at once or seen by the next flush.
#[derive(Default)]
struct Signal {
    flags: Mutex<Flags>,
    listener: Arc<Listener>,
}

impl Signal {
    fn flags(&self) -> MutexGuard<'_, Flags> {
        self.flags.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn raise(&self) {
        {
            let mut flags = self.flags();
            if flags.busy {
                flags.pending = true;
                return;
            }
        }
        self.notify();
    }

    fn hold(&self) -> Busy<'_> {
        self.flags().busy = true;
        Busy(self)
    }

    fn flush(&self) {
        let pending = std::mem::take(&mut self.flags().pending);
        if pending {
            self.notify();
        }
    }

    fn notify(&self) {
        if let Some(listener) = self.listener.get() {
            listener();
        }
    }
}

struct Busy<'a>(&'a Signal);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.flags().busy = false;
    }
}

struct Running {
    module: Box<dyn Module>,
    state: ModuleState,
}

struct Slot {
    manifest: Manifest,
    running: Mutex<Running>,
    signal: Arc<Signal>,
}

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does `work` holding the module's lock, then delivers any change signalled meanwhile.
    fn with<T>(&self, work: impl FnOnce(&mut Running) -> T) -> T {
        let result = {
            let mut running = self.lock();
            // Declared after the lock, so cleared before it is released.
            let _busy = self.signal.hold();
            work(&mut running)
        };
        self.signal.flush();
        result
    }

    /// Runs `call` on the module, turning a panic into an error.
    fn contained<T>(
        &self,
        running: &mut Running,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let result = catch_unwind(AssertUnwindSafe(|| call(running.module.as_mut())));
        result.unwrap_or_else(|panic| {
            Err(AppError {
                details: Some(panic_text(panic.as_ref())),
                ..AppError::new(
                    ErrorCode::ModuleFailed,
                    format!("{} stopped unexpectedly.", self.manifest.name),
                )
            })
        })
    }

    /// Stops the module and records why.
    fn fail(&self, running: &mut Running, reason: String) {
        // Best effort: the module is already broken.
        let _ = self.contained(running, |m| m.stop());
        running.state = ModuleState::Failed { reason };
        self.signal.raise();
    }

    /// Calls a running module. A fault of the module's own marks it failed.
    fn call<T>(
        &self,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.call_then(call, |result| result)
    }

    /// As `call`, handing the result to `then` before the module's lock is let go.
    fn call_then<T, U>(
        &self,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
        then: impl FnOnce(Result<T, AppError>) -> U,
    ) -> U {
        self.with(|running| then(self.call_locked(running, call)))
    }

    fn call_locked<T>(
        &self,
        running: &mut Running,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        match &running.state {
            ModuleState::On => {}
            ModuleState::Off => {
                return Err(AppError::validation(format!(
                    "{} is turned off.",
                    self.manifest.name
                )));
            }
            ModuleState::Failed { reason } => {
                return Err(AppError::new(ErrorCode::ModuleFailed, reason.clone()));
            }
        }
        match self.contained(running, call) {
            Err(e) if !e.is_callers() => {
                self.fail(running, e.message.clone());
                Err(AppError {
                    code: ErrorCode::ModuleFailed,
                    ..e
                })
            }
            other => other,
        }
    }
}

/// The only public way into Talaria's data and work.
pub struct Engine {
    data_dir: PathBuf,
    device: Arc<Device>,
    store: Arc<Mutex<Store>>,
    log: Arc<Log>,
    slots: Vec<Slot>,
    listener: Arc<Listener>,
    first_launch: bool,
}

fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// Opens the data folder and starts the modules that were on.
    /// `modules` is the registry: its order is the order shown.
    pub fn new(
        data_dir: impl Into<PathBuf>,
        modules: Vec<Box<dyn Module>>,
        device: Device,
    ) -> Result<Self, AppError> {
        let data_dir = data_dir.into();
        let manifests: Vec<_> = modules.into_iter().map(|m| (m.manifest(), m)).collect();
        let sections: Vec<_> = std::iter::once("core")
            .chain(manifests.iter().map(|(m, _)| m.id))
            .collect();
        let store = Store::open(&data_dir, &sections)?;
        let first_launch = store.first_launch;
        let listener = Arc::new(Listener::new());
        let slots = manifests
            .into_iter()
            .map(|(manifest, module)| Slot {
                manifest,
                running: Mutex::new(Running {
                    module,
                    state: ModuleState::Off,
                }),
                signal: Arc::new(Signal {
                    listener: listener.clone(),
                    ..Signal::default()
                }),
            })
            .collect();
        let log = Arc::new(Log::open(&data_dir));
        let engine = Self {
            log,
            data_dir,
            device: Arc::new(device),
            store: Arc::new(Mutex::new(store)),
            slots,
            listener,
            first_launch,
        };
        for slot in engine.slots.iter().filter(|_| engine.device.can_be_engine) {
            let enabled = lock(&engine.store)
                .table(slot.manifest.id)
                .and_then(|t| t.get("enabled"))
                .and_then(toml::Value::as_bool);
            if enabled == Some(true) {
                slot.with(|running| engine.start(slot, running));
            }
        }
        Ok(engine)
    }

    /// Sets the one callback that tells the host to refresh. The engine holds none of its locks
    /// while calling it, so it may call back.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        // Only the first listener is kept.
        let _ = self.listener.set(Box::new(listener));
    }

    fn changed(&self) {
        if let Some(listener) = self.listener.get() {
            listener();
        }
    }

    /// Tells the host after a change or a failure, which is in Activity; a refusal left nothing.
    fn changed_unless_refused<T>(&self, result: &Result<T, AppError>) {
        if result.as_ref().map_or_else(|e| !e.is_callers(), |_| true) {
            self.changed();
        }
    }

    /// Whether there was no settings file when this engine opened.
    pub fn first_launch(&self) -> bool {
        self.first_launch
    }

    /// Stops every running module, at quit.
    pub fn shutdown(&self) {
        for slot in &self.slots {
            slot.with(|running| {
                if running.state == ModuleState::On {
                    // Nothing left to tell at quit.
                    let _ = slot.contained(running, |m| m.stop());
                    running.state = ModuleState::Off;
                }
            });
        }
    }

    fn prerequisites(&self, defs: &[PrerequisiteDef]) -> Vec<Prerequisite> {
        defs.iter()
            .map(|r| Prerequisite {
                id: r.id.into(),
                label: r.label.into(),
                met: self.device.capabilities.contains(r.id),
            })
            .collect()
    }

    fn unmet(&self, manifest: &Manifest) -> Option<String> {
        let missing = manifest
            .prerequisites
            .iter()
            .find(|r| !self.device.capabilities.contains(r.id))?;
        let mut label = missing.label.chars();
        let first = label
            .next()
            .map(|c| c.to_lowercase().to_string())
            .unwrap_or_default();
        Some(format!(
            "{} needs {first}{}.",
            manifest.name,
            label.as_str()
        ))
    }

    fn module_dir(&self, id: &str) -> PathBuf {
        self.data_dir.join("modules").join(id)
    }

    fn start(&self, slot: &Slot, running: &mut Running) {
        if let Some(reason) = self.unmet(&slot.manifest) {
            running.state = ModuleState::Failed { reason };
            return;
        }
        let dir = self.module_dir(slot.manifest.id);
        if let Err(e) = fs::create_dir_all(&dir) {
            running.state = ModuleState::Failed {
                reason: format!("{} could not create its folder: {e}", slot.manifest.name),
            };
            return;
        }
        if !slot.manifest.undo_survives_restart {
            self.log.forget_tokens(slot.manifest.id, None);
        }
        let store = self.store.clone();
        let (log, device) = (self.log.clone(), self.device.clone());
        let recorder = slot.signal.clone();
        let (id, defs) = (slot.manifest.id, slot.manifest.settings.clone());
        let signal = slot.signal.clone();
        let ctx = ModuleContext {
            data_dir: dir,
            settings: Arc::new(move || values(&lock(&store), id, &defs)),
            changed: Arc::new(move || signal.raise()),
            record: Arc::new(move |note| {
                let caller = Caller {
                    device_id: None,
                    device: device.device_name.clone(),
                    request: None,
                };
                log.note(Some(id), note, &caller, &moment(&device))?;
                recorder.raise();
                Ok(())
            }),
        };
        match slot.contained(running, |m| m.start(ctx)) {
            Ok(()) => running.state = ModuleState::On,
            Err(e) => slot.fail(running, e.message),
        }
    }

    fn slot(&self, id: &str) -> Result<&Slot, AppError> {
        self.slots
            .iter()
            .find(|s| s.manifest.id == id)
            .ok_or_else(|| AppError::not_found(format!("There is no module called {id}.")))
    }

    /// About this engine.
    pub fn info(&self) -> EngineInfo {
        let missing: Vec<_> = self
            .prerequisites(&self.device.engine_prerequisites)
            .into_iter()
            .filter(|p| !p.met)
            .collect();
        EngineInfo {
            version: self.device.version.clone(),
            sandbox: self.device.sandbox,
            device_name: self.device.device_name.clone(),
            platform: self.device.platform,
            status: if !self.device.can_be_engine {
                EngineStatus::NoEngine
            } else if missing.is_empty() {
                EngineStatus::Ready
            } else {
                EngineStatus::Missing {
                    prerequisites: missing,
                }
            },
            data_folder: self.data_dir.display().to_string(),
            notice: self.notice(),
            contract: contracts::API.into(),
        }
    }

    fn notice(&self) -> Option<String> {
        let notices: Vec<_> = [lock(&self.store).notice.clone(), self.log.notice.clone()]
            .into_iter()
            .flatten()
            .collect();
        (!notices.is_empty()).then(|| notices.join(" "))
    }

    /// Refuses work that only the engine can do.
    fn require_engine(&self) -> Result<(), AppError> {
        if self.device.can_be_engine {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::Prerequisite,
                "This device is not connected to an engine, so modules cannot run here.",
            ))
        }
    }

    /// Every registered module.
    pub fn modules(&self) -> Vec<ModuleInfo> {
        self.slots
            .iter()
            .map(|slot| ModuleInfo {
                id: slot.manifest.id.into(),
                name: slot.manifest.name.into(),
                description: slot.manifest.description.into(),
                prerequisites: self.prerequisites(&slot.manifest.prerequisites),
                status: slot.lock().state.clone(),
                settings: slot.manifest.settings.clone(),
                contract: slot.manifest.contract.into(),
            })
            .collect()
    }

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
        self.changed_unless_refused(&result);
        result.map(|()| self.modules())
    }

    fn switch(&self, slot: &Slot, running: &mut Running, enabled: bool) -> Result<(), AppError> {
        if enabled && let Some(reason) = self.unmet(&slot.manifest) {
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

    fn save_enabled(&self, slot: &Slot, enabled: bool) -> Result<(), AppError> {
        lock(&self.store).update(|doc| {
            if let Some(table) = table_mut(doc, slot.manifest.id) {
                table.insert("enabled".into(), enabled.into());
            }
        })
    }

    /// Turns a module off in memory; it is off whatever it says.
    fn stop(slot: &Slot, running: &mut Running) {
        if running.state == ModuleState::On {
            let _ = slot.contained(running, |m| m.stop());
        }
        running.state = ModuleState::Off;
    }

    /// Stops a module, deletes its data, settings and Activity, and leaves it off.
    pub fn remove_data(&self, caller: &Caller, id: &str) -> Result<Outcome, AppError> {
        let slot = self.slot(id)?;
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
        self.changed();
        removed.map(|()| outcome)
    }

    fn delete(&self, slot: &Slot, running: &mut Running) -> Result<(), AppError> {
        // Off on disk first, so that a failure part way cannot bring it back at launch.
        self.save_enabled(slot, false)?;
        Self::stop(slot, running);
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

    /// The shell's settings.
    pub fn settings(&self) -> CoreSettings {
        lock(&self.store).core()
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
            self.changed();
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
        self.changed();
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

    /// A module's settings, defaults filled in.
    pub fn module_settings(&self, id: &str) -> Result<SettingValues, AppError> {
        let slot = self.slot(id)?;
        Ok(values(
            &lock(&self.store),
            slot.manifest.id,
            &slot.manifest.settings,
        ))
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
        let draft = draft(
            Some(id),
            "setting",
            &format!("{} settings", slot.manifest.name),
            &format!("{} changed", def.label),
        );
        let Begin::Run(entry) = self.log.begin(&draft, caller, &self.now())? else {
            return self.module_settings(id);
        };
        // Asked even when the module is off, so bad values never reach the file.
        let result = slot.with(|running| {
            let result = Self::store_setting(&self.store, slot, running, key, value);
            match &result {
                Ok(()) => entry.done(&draft, None, None),
                Err(e) => entry.failed(e),
            }
            result
        });
        self.changed_unless_refused(&result);
        result?;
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
            if !e.is_callers() {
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

    /// What running modules offer Home, merged.
    pub fn home(&self) -> HomeView {
        let core = self.settings();
        let (mut waiting, mut figures) = (Vec::new(), Vec::new());
        let (mut fresh, mut coming_up) = (Vec::new(), Vec::new());
        // Without an engine every module is off, so Home comes out empty.
        for slot in &self.slots {
            // A module that is off or failed offers nothing.
            let Ok(offer) = slot.call(|m| m.home()) else {
                continue;
            };
            let module = slot.manifest.id.to_string();
            waiting.extend(offer.waiting);
            coming_up.extend(offer.coming_up);
            figures.extend(offer.figures.into_iter().map(|figure| ModuleFigures {
                module: module.clone(),
                figure,
            }));
            if let Some((heading, mut rows)) = offer.fresh {
                rows.truncate(FRESH_LIMIT);
                fresh.push(Fresh {
                    module,
                    heading,
                    rows,
                });
            }
        }
        // Stable sorts, so equal moments keep registry order.
        waiting.sort_by(|a, b| a.at.cmp(&b.at));
        coming_up.sort_by(|a, b| a.date.cmp(&b.date));
        figures.sort_by_key(|f| {
            core.figures_order
                .iter()
                .position(|id| *id == f.module)
                .unwrap_or(usize::MAX)
        });
        HomeView {
            now: (self.device.clock)(),
            waiting: waiting.into_iter().map(|t| t.value).collect(),
            figures,
            fresh,
            coming_up,
            activity: self.log.recent(HOME_ACTIVITY),
        }
    }

    /// Reads from a module.
    pub fn query(&self, module: &str, name: &str, input: Value) -> Result<Value, AppError> {
        self.require_engine()?;
        self.slot(module)?.call(|m| m.query(name, input))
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
        // Named after the action until the module says what it did.
        let mut entry_draft = draft(Some(module), "action", &spoken(name), slot.manifest.name);
        let entry = match self.log.begin(&entry_draft, caller, &self.now())? {
            Begin::Run(entry) => entry,
            Begin::Made(answer) => return kept(answer),
        };
        let result = slot.call_then(
            |m| m.act(name, input),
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
        self.changed_unless_refused(&result);
        result
    }

    /// Takes an action back.
    pub fn undo(&self, caller: &Caller, undo: &UndoToken) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let slot = self.slot(&undo.module)?;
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
        self.changed();
        result
    }

    /// The name of the device the engine runs on.
    pub fn device_name(&self) -> &str {
        &self.device.device_name
    }

    /// Keeps in Activity something that did not come through the API, such as a device
    /// paired or removed. A repeated failure updates its entry instead of adding one.
    pub fn note(&self, caller: &Caller, note: Note) -> Result<(), AppError> {
        self.log.note(None, note, caller, &self.now())?;
        self.changed();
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
        self.changed_unless_refused(&result);
        result
    }

    /// One page of Activity.
    pub(crate) fn activity_page(&self, filter: &Filter) -> Result<ActivityPage, AppError> {
        let modules: Vec<_> = self
            .slots
            .iter()
            .map(|s| (s.manifest.id, s.manifest.name))
            .collect();
        self.log.page(filter, &modules)
    }

    /// Turns a sample module on without recording it. Only in the Sandbox.
    pub fn sample_enable(&self, id: &str) -> Result<(), AppError> {
        self.require_sandbox()?;
        let slot = self.slot(id)?;
        slot.with(|running| self.switch(slot, running, true))
    }

    /// Starts Activity afresh with a sample past, as (module, local date and time, what).
    /// Only in the Sandbox.
    pub fn sample_activity(&self, past: Vec<(&str, &str, Note)>) -> Result<(), AppError> {
        self.require_sandbox()?;
        self.log.clear()?;
        let here = Caller::here(self);
        for (module, at, note) in past {
            self.log.note(Some(module), note, &here, at)?;
        }
        Ok(())
    }

    fn require_sandbox(&self) -> Result<(), AppError> {
        if self.device.sandbox {
            Ok(())
        } else {
            Err(AppError::validation("Sample data belongs to the Sandbox."))
        }
    }

    fn now(&self) -> String {
        moment(&self.device)
    }

    /// Where this engine keeps its data.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}

/// The engine's local date and time, as Activity keeps it.
fn moment(device: &Device) -> String {
    let now = (device.clock)();
    format!("{}T{}", now.date, now.time)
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

fn accepts(control: &SettingControl, value: &SettingValue) -> bool {
    match (control, value) {
        (SettingControl::Toggle { .. }, SettingValue::Bool(_)) => true,
        (SettingControl::Choice { options, .. }, SettingValue::Text(s)) => {
            options.iter().any(|o| o.value == *s)
        }
        (SettingControl::Text { multiline, .. }, SettingValue::Text(s)) => {
            s.chars().count() <= TEXT_LIMIT && (*multiline || !s.contains(['\n', '\r']))
        }
        _ => false,
    }
}

fn values(store: &Store, id: &str, defs: &[SettingDef]) -> SettingValues {
    let table = store.table(id);
    defs.iter()
        .map(|def| {
            let stored = table.and_then(|t| t.get(&def.key)).and_then(|v| match v {
                toml::Value::Boolean(b) => Some(SettingValue::Bool(*b)),
                toml::Value::String(s) => Some(SettingValue::Text(s.clone())),
                _ => None,
            });
            let value = stored
                .filter(|v| accepts(&def.control, v))
                .unwrap_or_else(|| match &def.control {
                    SettingControl::Toggle { default } => SettingValue::Bool(*default),
                    SettingControl::Choice { default, .. }
                    | SettingControl::Text { default, .. } => SettingValue::Text(default.clone()),
                });
            (def.key.clone(), value)
        })
        .collect()
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "The module panicked.".into())
}
