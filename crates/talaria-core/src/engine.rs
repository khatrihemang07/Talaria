//! The engine owns the modules and the settings.
//!
//! Locking, the one rule: a module's own lock is taken first, and the state lock or the Activity
//! lock only briefly inside it; neither is held while calling a module or the change listener, nor
//! while taking the other. A change is stored in Activity before the module's lock is taken, so
//! waiting for the same request number holds no lock, and is completed while it is held.
//!
//! The modules start apart from opening the engine, so that a window need not wait for them.
//! Until they have, whatever needs a module waits; settings, Activity and the AI record do not.
//!
//! AI has two locks of its own. The runs lock (`ai/hub.rs`) is taken after a module's lock and
//! before the state lock. The AI edit lock is taken before both, holds no module's lock, and lets
//! one change to the connections happen at a time. A request to AI runs on its own thread with no
//! lock held, and so does what is done with its answer.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde_json::Value;

use crate::activity::{Filter, Log};
use crate::ai::{self, Ai, Hub, NoAi, Record, SampleUse};
use crate::contracts;
use crate::launch::Launch;
use crate::offers;
use crate::settings::Store;
use crate::slot::{Listener, Running, Signal, Slot};
use crate::{
    ActivityPage, AiRunner, AppError, Caller, CoreSettings, EngineInfo, EngineStatus, ErrorCode,
    Fresh, HomeView, Manifest, Module, ModuleContext, ModuleFigures, ModuleInfo, ModuleLink,
    ModuleState, Note, Now, Offers, Platform, Prerequisite, PrerequisiteDef, SettingControl,
    SettingDef, SettingValue, SettingValues, Touched,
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
    pub(crate) slots: Arc<Vec<Slot>>,
    listener: Arc<Listener>,
    pub(crate) ai: Arc<Hub>,
    tidings: Arc<offers::Tidings>,
    first_launch: bool,
    launch: Launch,
    /// Quitting: what has not started yet stays so.
    closing: AtomicBool,
}

pub(crate) fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// Opens the data folder and starts the modules that were on.
    /// `modules` is the registry: its order is the order shown. It offers no AI.
    pub fn new(
        data_dir: impl Into<PathBuf>,
        modules: Vec<Box<dyn Module>>,
        device: Device,
    ) -> Result<Self, AppError> {
        Self::with_ai(data_dir, modules, device, Arc::new(NoAi))
    }

    /// As [`Self::new`], reaching AI through `runner`.
    pub fn with_ai(
        data_dir: impl Into<PathBuf>,
        modules: Vec<Box<dyn Module>>,
        device: Device,
        runner: Arc<dyn AiRunner>,
    ) -> Result<Self, AppError> {
        let engine = Self::open_with_ai(data_dir, modules, device, runner)?;
        engine.start_modules();
        Ok(engine)
    }

    /// As [`Self::open_with_ai`], offering no AI.
    pub fn open(
        data_dir: impl Into<PathBuf>,
        modules: Vec<Box<dyn Module>>,
        device: Device,
    ) -> Result<Self, AppError> {
        Self::open_with_ai(data_dir, modules, device, Arc::new(NoAi))
    }

    /// Opens the data folder, its settings, Activity and AI record, and starts no module.
    /// Whoever opens it this way must call [`Self::start_modules`]: what needs a module waits
    /// until that is done.
    pub fn open_with_ai(
        data_dir: impl Into<PathBuf>,
        modules: Vec<Box<dyn Module>>,
        device: Device,
        runner: Arc<dyn AiRunner>,
    ) -> Result<Self, AppError> {
        let data_dir = data_dir.into();
        let manifests: Vec<_> = modules.into_iter().map(|m| (m.manifest(), m)).collect();
        let sections: Vec<_> = ["core", "ai"]
            .into_iter()
            .chain(manifests.iter().map(|(m, _)| m.id))
            .collect();
        let store = Store::open(&data_dir, &sections)?;
        let first_launch = store.first_launch;
        let listener = Arc::new(Listener::new());
        let store = Arc::new(Mutex::new(store));
        let record = Record::open(&data_dir);
        let hub = Arc::new(Hub::new(runner, store.clone(), record, listener.clone()));
        let slots = manifests
            .into_iter()
            .map(|(manifest, module)| Slot {
                signal: Arc::new(Signal {
                    module: manifest.id,
                    flags: Mutex::default(),
                    listener: listener.clone(),
                }),
                manifest,
                running: Mutex::new(Running {
                    module,
                    state: ModuleState::Off,
                }),
                ai: hub.clone(),
            })
            .collect();
        let slots = Arc::new(slots);
        let log = Arc::new(Log::open(&data_dir));
        Ok(Self {
            log,
            data_dir,
            device: Arc::new(device),
            store,
            slots,
            listener,
            ai: hub,
            tidings: Arc::default(),
            first_launch,
            launch: Launch::default(),
            closing: AtomicBool::new(false),
        })
    }

    /// Starts the modules that were on, side by side, and returns when all have. It does so
    /// once; then the listener is told that everything may have changed.
    pub fn start_modules(&self) {
        self.start_modules_then(|| {});
    }

    /// As [`Self::start_modules`], running `last` once they have started and before anything
    /// that waits for them goes on.
    pub fn start_modules_then(&self, last: impl FnOnce()) {
        if !self.launch.begin() {
            return;
        }
        {
            let _finishing = self.launch.finishing();
            self.start_enabled();
            last();
        }
        self.changed(Touched::Everything);
    }

    /// Whether the modules have started.
    #[must_use]
    pub fn started(&self) -> bool {
        self.launch.is_over()
    }

    fn start_enabled(&self) {
        if !self.device.can_be_engine {
            return;
        }
        let enabled = |slot: &&Slot| {
            lock(&self.store)
                .table(slot.manifest.id)
                .and_then(|t| t.get("enabled"))
                .and_then(toml::Value::as_bool)
                == Some(true)
        };
        let mut order: Vec<_> = self.slots.iter().filter(enabled).collect();
        // Those that offer something first: one that asks may ask as soon as it starts.
        order.sort_by_key(|slot| slot.manifest.offers.is_empty());
        thread::scope(|scope| {
            for (at, &slot) in order.iter().enumerate() {
                // Only ever those before it, so that no two wait for each other.
                let givers: Vec<_> = order[..at]
                    .iter()
                    .map(|giver| giver.manifest.id)
                    .filter(|id| slot.manifest.takes.iter().any(|take| take.from == *id))
                    .collect();
                scope.spawn(move || {
                    let _ending = self.launch.ending(slot.manifest.id);
                    for giver in givers {
                        self.launch.wait_for(giver);
                    }
                    slot.with(|running| {
                        if !self.closing.load(Ordering::SeqCst) {
                            self.start(slot, running);
                        }
                    });
                });
            }
        });
    }

    /// Sets the one callback that tells the host to refresh. The engine holds none of its locks
    /// while calling it, so it may call back.
    pub fn on_change(&self, listener: impl Fn(Touched) + Send + Sync + 'static) {
        // Only the first listener is kept.
        let _ = self.listener.set(Box::new(listener));
    }

    pub(crate) fn changed(&self, touched: Touched) {
        if let Some(listener) = self.listener.get() {
            listener(touched);
        }
    }

    /// Whether there was no settings file when this engine opened.
    pub fn first_launch(&self) -> bool {
        self.first_launch
    }

    /// Stops every running module and request to AI, at quit.
    pub fn shutdown(&self) {
        // Before any lock is taken, so that a module not yet started is left so.
        self.closing.store(true, Ordering::SeqCst);
        self.ai.close();
        for slot in self.slots.iter() {
            slot.with(|running| {
                if running.state == ModuleState::On {
                    // Nothing left to tell at quit.
                    let _ = slot.contained(running, |m| m.stop());
                    running.state = ModuleState::Off;
                }
            });
        }
        self.ai.finish();
        // Whoever still waits for a start finds its module off.
        self.launch.finish();
    }

    fn prerequisites(&self, defs: &[PrerequisiteDef], module: Option<&str>) -> Vec<Prerequisite> {
        defs.iter()
            .map(|r| Prerequisite {
                id: r.id.into(),
                label: r.label.into(),
                met: self.meets(r.id, module),
            })
            .collect()
    }

    /// Whether the device has `id`, or `module` has an AI connection when that is what it is.
    fn meets(&self, id: &str, module: Option<&str>) -> bool {
        self.device.capabilities.contains(id)
            || (id == ai::PREREQUISITE
                && module.is_some_and(|module| ai::usable(&lock(&self.store), module)))
    }

    /// Why a module cannot be turned on. `starting` is for one already on, which losing its AI
    /// connection does not turn off.
    pub(crate) fn unmet(&self, manifest: &Manifest, starting: bool) -> Option<String> {
        let missing = manifest.prerequisites.iter().find(|r| {
            !(self.meets(r.id, Some(manifest.id)) || starting && r.id == ai::PREREQUISITE)
        })?;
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
        if let Some(reason) = self.unmet(&slot.manifest, true) {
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
        let (rewords, rewritten) = (self.log.clone(), slot.signal.clone());
        let (id, defs) = (slot.manifest.id, slot.manifest.settings.clone());
        let signal = slot.signal.clone();
        let ai = Ai {
            hub: self.ai.clone(),
            module: id,
            name: slot.manifest.name,
            folder: dir.clone(),
            session: self.ai.begin_session(id),
            purposes: slot.manifest.ai_purposes.clone().into(),
            device: self.device.clone(),
        };
        let offers = Offers {
            slots: Arc::downgrade(&self.slots),
            store: self.store.clone(),
            asker: id,
            tidings: self.tidings.clone(),
        };
        let ctx = ModuleContext {
            data_dir: dir,
            ai,
            offers,
            settings: Arc::new(move || values(&lock(&store), id, &defs)),
            changed: Arc::new(move || signal.raise()),
            record: Arc::new(move |note, undo, asker| {
                let (device_id, name) =
                    asker.map_or_else(|| (None, device.device_name.clone()), crate::Asker::parts);
                let caller = Caller {
                    device_id,
                    device: name,
                    request: None,
                };
                log.note(Some(id), note, undo, &caller, &moment(&device))?;
                recorder.raise();
                Ok(())
            }),
            amend: Arc::new(move |token, title, undoable| {
                let found = rewords.amend(id, token, title, undoable)?;
                if found {
                    rewritten.raise();
                }
                Ok(found)
            }),
        };
        match slot.contained(running, |m| m.start(ctx)) {
            Ok(()) => {
                running.state = ModuleState::On;
                // What it may take could have come while it was not running.
                for take in slot.manifest.takes {
                    self.news_for(slot, take);
                }
            }
            Err(e) => slot.fail(running, e.message),
        }
    }

    /// Tells the one asker of a link to look, if the user allows the link.
    pub(crate) fn news_for(&self, asker: &Slot, take: &offers::Take) {
        self.tidings.raise(
            Arc::downgrade(&self.slots),
            self.store.clone(),
            take.from,
            take.offer,
            Some(asker.manifest.id),
        );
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
            .prerequisites(&self.device.engine_prerequisites, None)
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
        let notices: Vec<_> = [
            lock(&self.store).notice.clone(),
            self.log.notice.clone(),
            self.ai.record.notice.clone(),
        ]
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

    /// Every registered module's id and contract, which need no module to have started.
    #[must_use]
    pub fn module_contracts(&self) -> Vec<(&'static str, &'static str)> {
        self.slots
            .iter()
            .map(|s| (s.manifest.id, s.manifest.contract))
            .collect()
    }

    /// Waits until the modules have started.
    pub(crate) fn wait_started(&self) {
        self.launch.wait();
    }

    /// Every registered module.
    pub fn modules(&self) -> Vec<ModuleInfo> {
        self.wait_started();
        self.slots
            .iter()
            .map(|slot| ModuleInfo {
                id: slot.manifest.id.into(),
                name: slot.manifest.name.into(),
                description: slot.manifest.description.into(),
                prerequisites: self
                    .prerequisites(&slot.manifest.prerequisites, Some(slot.manifest.id)),
                status: slot.lock().state.clone(),
                settings: slot.manifest.settings.clone(),
                contract: slot.manifest.contract.into(),
                links: slot
                    .manifest
                    .takes
                    .iter()
                    .map(|take| ModuleLink {
                        from: take.from.into(),
                        setting: take.setting.into(),
                        unavailable: offers::unavailable(&self.slots, take),
                    })
                    .collect(),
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
        self.wait_started();
        let core = self.settings();
        let (mut waiting, mut figures) = (Vec::new(), Vec::new());
        let (mut fresh, mut coming_up) = (Vec::new(), Vec::new());
        // Without an engine every module is off, so Home comes out empty.
        for slot in self.slots.iter() {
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
        self.wait_started();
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
        if !self.launch.begun() {
            // `start_modules` starts it with the others.
            return self.save_enabled(slot, true);
        }
        self.wait_started();
        slot.with(|running| self.switch(slot, running, true))
    }

    /// Starts Activity afresh with a sample past, as (module, local date and time, what).
    /// Only in the Sandbox.
    pub fn sample_activity(&self, past: Vec<(&str, &str, Note)>) -> Result<(), AppError> {
        self.require_sandbox()?;
        self.log.clear()?;
        let here = Caller::here(self);
        for (module, at, note) in past {
            self.log.note(Some(module), note, None, &here, at)?;
        }
        Ok(())
    }

    /// Starts the AI record afresh with invented use. Only in the Sandbox.
    pub fn sample_ai_use(&self, past: &[SampleUse]) -> Result<(), AppError> {
        self.require_sandbox()?;
        self.ai.record.sample(past)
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

/// The engine's local date and time, as Activity and the AI record keep it.
pub(crate) fn moment(device: &Device) -> String {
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

pub(crate) fn values(store: &Store, id: &str, defs: &[SettingDef]) -> SettingValues {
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
