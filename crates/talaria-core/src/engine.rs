//! The engine owns the modules and the settings.
//!
//! Locking, the one rule: a module's own lock is taken first, and the state lock or the Activity
//! lock only briefly inside it; neither is held while calling a module or the change listener, nor
//! while taking the other. A change is stored in Activity before the module's lock is taken, so
//! waiting for the same request number holds no lock, and is completed while it is held.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::activity::{Filter, Log};
use crate::contracts;
use crate::settings::Store;
use crate::slot::{Listener, Running, Signal, Slot};
use crate::{
    ActivityPage, AppError, Caller, CoreSettings, EngineInfo, EngineStatus, ErrorCode, Fresh,
    HomeView, Manifest, Module, ModuleContext, ModuleFigures, ModuleInfo, ModuleState, Note, Now,
    Platform, Prerequisite, PrerequisiteDef, SettingControl, SettingDef, SettingValue,
    SettingValues,
};

const FRESH_LIMIT: usize = 3;
const HOME_ACTIVITY: usize = 5;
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

/// The only public way into Talaria's data and work.
pub struct Engine {
    data_dir: PathBuf,
    pub(crate) device: Arc<Device>,
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) log: Arc<Log>,
    pub(crate) slots: Vec<Slot>,
    listener: Arc<Listener>,
    first_launch: bool,
}

pub(crate) fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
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

    pub(crate) fn changed(&self) {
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

    pub(crate) fn unmet(&self, manifest: &Manifest) -> Option<String> {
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

    pub(crate) fn module_dir(&self, id: &str) -> PathBuf {
        self.data_dir.join("modules").join(id)
    }

    pub(crate) fn start(&self, slot: &Slot, running: &mut Running) {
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

    pub(crate) fn slot(&self, id: &str) -> Result<&Slot, AppError> {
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
    pub(crate) fn require_engine(&self) -> Result<(), AppError> {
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

    /// The shell's settings.
    pub fn settings(&self) -> CoreSettings {
        lock(&self.store).core()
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

    /// The name of the device the engine runs on.
    pub fn device_name(&self) -> &str {
        &self.device.device_name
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

    pub(crate) fn now(&self) -> String {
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

pub(crate) fn accepts(control: &SettingControl, value: &SettingValue) -> bool {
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
