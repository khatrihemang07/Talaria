//! The engine owns the modules and the settings.
//!
//! Locking, the one rule: a module's own lock is taken first and the state lock only briefly inside
//! it; the state lock is never held while calling a module or the change listener.

use std::any::Any;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::{fs, io};

use serde_json::{Map, Value};

use crate::settings::{Store, merge_core, table_mut};
use crate::{
    AppError, Change, CoreSettings, EngineInfo, EngineStatus, ErrorCode, Fresh, HomeView, Manifest,
    Module, ModuleContext, ModuleFigures, ModuleInfo, ModuleState, Now, Outcome, Platform,
    Prerequisite, Requirement, SettingControl, SettingDef, SettingValue, SettingValues, UndoToken,
};

const ACTIVITY_LIMIT: usize = 20;
const FRESH_LIMIT: usize = 3;
const TEXT_LIMIT: usize = 2000;

/// What the host knows about the device.
pub struct Host {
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
    pub engine_requirements: Vec<Requirement>,
    /// The engine's local date and time.
    pub clock: Box<dyn Fn() -> Now + Send + Sync>,
}

type Listener = OnceLock<Box<dyn Fn() + Send + Sync>>;

/// Delivers "something changed", holding it back while the module that said so is being called.
#[derive(Default)]
struct Signal {
    busy: AtomicBool,
    pending: AtomicBool,
    listener: Arc<Listener>,
}

impl Signal {
    fn raise(&self) {
        if self.busy.load(Ordering::SeqCst) {
            self.pending.store(true, Ordering::SeqCst);
        } else {
            self.notify();
        }
    }

    fn notify(&self) {
        if let Some(listener) = self.listener.get() {
            listener();
        }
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

    /// Runs `call` on the module, turning a panic into an error.
    fn contained<T>(
        &self,
        running: &mut Running,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.signal.busy.store(true, Ordering::SeqCst);
        let result = catch_unwind(AssertUnwindSafe(|| call(running.module.as_mut())));
        self.signal.busy.store(false, Ordering::SeqCst);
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
        self.signal.pending.store(true, Ordering::SeqCst);
    }

    /// Calls a running module. A fault of the module's own marks it failed.
    fn call<T>(
        &self,
        call: impl FnOnce(&mut dyn Module) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let result = {
            let mut running = self.lock();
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
            match self.contained(&mut running, call) {
                Err(e) if !e.is_callers() => {
                    self.fail(&mut running, e.message.clone());
                    Err(AppError {
                        code: ErrorCode::ModuleFailed,
                        ..e
                    })
                }
                other => other,
            }
        };
        self.flush();
        result
    }

    fn flush(&self) {
        if self.signal.pending.swap(false, Ordering::SeqCst) {
            self.signal.notify();
        }
    }
}

/// The only public way into Talaria's data and work.
pub struct Engine {
    data_dir: PathBuf,
    host: Host,
    store: Arc<Mutex<Store>>,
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
        host: Host,
    ) -> Result<Self, AppError> {
        let data_dir = data_dir.into();
        let store = Store::open(&data_dir)?;
        let first_launch = store.first_launch;
        let listener = Arc::new(Listener::new());
        let slots = modules
            .into_iter()
            .map(|module| Slot {
                manifest: module.manifest(),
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
        let engine = Self {
            data_dir,
            host,
            store: Arc::new(Mutex::new(store)),
            slots,
            listener,
            first_launch,
        };
        for slot in engine.slots.iter().filter(|_| engine.host.can_be_engine) {
            let enabled = lock(&engine.store)
                .table(slot.manifest.id)
                .and_then(|t| t.get("enabled"))
                .and_then(toml::Value::as_bool);
            if enabled == Some(true) {
                engine.start(slot, &mut slot.lock());
            }
        }
        Ok(engine)
    }

    /// Sets the one callback that tells the host to refresh. It must not call back synchronously
    /// from a module's own thread while that thread holds module state.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        // Only the first listener is kept.
        let _ = self.listener.set(Box::new(listener));
    }

    fn changed(&self) {
        if let Some(listener) = self.listener.get() {
            listener();
        }
    }

    /// Whether there was no settings file when this engine opened.
    pub fn first_launch(&self) -> bool {
        self.first_launch
    }

    /// Stops every running module, at quit.
    pub fn shutdown(&self) {
        for slot in &self.slots {
            let mut running = slot.lock();
            if running.state == ModuleState::On {
                // Nothing left to tell at quit.
                let _ = slot.contained(&mut running, |m| m.stop());
                running.state = ModuleState::Off;
            }
        }
    }

    fn prerequisites(&self, requirements: &[Requirement]) -> Vec<Prerequisite> {
        requirements
            .iter()
            .map(|r| Prerequisite {
                id: r.id.into(),
                label: r.label.into(),
                met: self.host.capabilities.contains(r.id),
            })
            .collect()
    }

    fn unmet(&self, manifest: &Manifest) -> Option<String> {
        let missing = manifest
            .prerequisites
            .iter()
            .find(|r| !self.host.capabilities.contains(r.id))?;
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
        let store = self.store.clone();
        let (id, defs) = (slot.manifest.id, slot.manifest.settings.clone());
        let signal = slot.signal.clone();
        let ctx = ModuleContext {
            data_dir: dir,
            settings: Arc::new(move || values(&lock(&store), id, &defs)),
            changed: Arc::new(move || signal.raise()),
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
            .prerequisites(&self.host.engine_requirements)
            .into_iter()
            .filter(|p| !p.met)
            .collect();
        EngineInfo {
            version: self.host.version.clone(),
            sandbox: self.host.sandbox,
            device_name: self.host.device_name.clone(),
            platform: self.host.platform,
            status: if !self.host.can_be_engine {
                EngineStatus::NoEngine
            } else if missing.is_empty() {
                EngineStatus::Ready
            } else {
                EngineStatus::Missing {
                    prerequisites: missing,
                }
            },
            data_folder: self.data_dir.display().to_string(),
            notice: lock(&self.store).notice.clone(),
        }
    }

    /// Refuses work that only the engine can do.
    fn require_engine(&self) -> Result<(), AppError> {
        if self.host.can_be_engine {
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
            })
            .collect()
    }

    /// Turns a module on or off. A module that will not start is listed as failed.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<Vec<ModuleInfo>, AppError> {
        let slot = self.slot(id)?;
        if enabled {
            self.require_engine()?;
        }
        {
            let mut running = slot.lock();
            if enabled && let Some(reason) = self.unmet(&slot.manifest) {
                return Err(AppError::new(ErrorCode::Prerequisite, reason));
            }
            lock(&self.store).update(|doc| {
                if let Some(table) = table_mut(doc, slot.manifest.id) {
                    table.insert("enabled".into(), enabled.into());
                }
            })?;
            if !enabled {
                if running.state == ModuleState::On {
                    // It is off either way.
                    let _ = slot.contained(&mut running, |m| m.stop());
                }
                running.state = ModuleState::Off;
            } else if running.state != ModuleState::On {
                self.start(slot, &mut running);
            }
        }
        slot.signal.pending.store(false, Ordering::SeqCst);
        self.changed();
        Ok(self.modules())
    }

    /// Stops a module, deletes its data and settings, and leaves it off.
    pub fn remove_data(&self, id: &str) -> Result<Outcome, AppError> {
        let slot = self.slot(id)?;
        {
            let mut running = slot.lock();
            if lock(&self.store).frozen() {
                // Fail before anything is deleted.
                lock(&self.store).update(|_| {})?;
            }
            if running.state == ModuleState::On {
                // Its data goes next, whatever it says.
                let _ = slot.contained(&mut running, |m| m.stop());
            }
            running.state = ModuleState::Off;
            match fs::remove_dir_all(self.module_dir(slot.manifest.id)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    return Err(AppError::io("The module's data could not be removed.", e));
                }
                _ => {}
            }
            lock(&self.store).update(|doc| {
                doc.remove(slot.manifest.id);
            })?;
        }
        self.changed();
        Ok(Outcome {
            message: format!("{} data removed.", slot.manifest.name),
            undo: None,
        })
    }

    /// The shell's settings.
    pub fn settings(&self) -> CoreSettings {
        lock(&self.store).core()
    }

    /// Changes some of the shell's settings; all or none.
    pub fn set_settings(&self, patch: &Map<String, Value>) -> Result<CoreSettings, AppError> {
        let next = {
            let mut store = lock(&self.store);
            let mut next = store.core();
            for (key, value) in patch {
                next = merge_core(&next, key, value)?;
            }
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
            next
        };
        self.changed();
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
        {
            // Asked even when the module is off, so bad values never reach the file.
            let mut running = slot.lock();
            let checked = slot.contained(&mut running, |m| m.check_setting(key, &value));
            if let Err(e) = checked {
                if !e.is_callers() {
                    slot.fail(&mut running, e.message.clone());
                }
                drop(running);
                slot.flush();
                return Err(e);
            }
            let stored = match value {
                SettingValue::Bool(b) => toml::Value::Boolean(b),
                SettingValue::Text(s) => toml::Value::String(s),
            };
            lock(&self.store).update(|doc| {
                if let Some(table) = table_mut(doc, slot.manifest.id) {
                    table.insert(key.into(), stored);
                }
            })?;
        }
        self.changed();
        self.module_settings(id)
    }

    /// What running modules offer Home, merged.
    pub fn home(&self) -> HomeView {
        let core = self.settings();
        let (mut waiting, mut figures, mut activity) = (Vec::new(), Vec::new(), Vec::new());
        let (mut fresh, mut coming_up) = (Vec::new(), Vec::new());
        // Without an engine every module is off, so Home comes out empty.
        for slot in &self.slots {
            // A module that is off or failed offers nothing.
            let Ok(offer) = slot.call(|m| m.home()) else {
                continue;
            };
            let module = slot.manifest.id.to_string();
            waiting.extend(offer.waiting);
            activity.extend(offer.activity);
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
        activity.sort_by(|a, b| b.at.cmp(&a.at));
        coming_up.sort_by(|a, b| a.date.cmp(&b.date));
        figures.sort_by_key(|f| {
            core.figures_order
                .iter()
                .position(|id| *id == f.module)
                .unwrap_or(usize::MAX)
        });
        HomeView {
            now: (self.host.clock)(),
            waiting: waiting.into_iter().map(|t| t.value).collect(),
            figures,
            fresh,
            coming_up,
            activity: activity
                .into_iter()
                .take(ACTIVITY_LIMIT)
                .map(|t| t.value)
                .collect(),
        }
    }

    /// Reads from a module.
    pub fn query(&self, module: &str, name: &str, input: Value) -> Result<Value, AppError> {
        self.require_engine()?;
        self.slot(module)?.call(|m| m.query(name, input))
    }

    /// Changes something in a module.
    pub fn act(&self, module: &str, name: &str, input: Value) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let slot = self.slot(module)?;
        let change = slot.call(|m| m.act(name, input))?;
        self.changed();
        Ok(outcome(slot, change))
    }

    /// Takes an action back.
    pub fn undo(&self, undo: &UndoToken) -> Result<Outcome, AppError> {
        self.require_engine()?;
        let slot = self.slot(&undo.module)?;
        let change = slot.call(|m| m.undo(&undo.token))?;
        self.changed();
        Ok(outcome(slot, change))
    }

    /// Where this engine keeps its data.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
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
