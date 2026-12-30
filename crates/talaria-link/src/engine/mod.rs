//! The engine side of the link: listeners, routes, pairing, the device store, browser access.

mod app;
mod changed;
mod gate;
mod reply;
mod serve;
mod showing;
mod store;
mod tail;
mod unread;
mod web;

use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustls::ServerConfig;
use serde::Deserialize;
use serde_json::Value;
use talaria_core::{
    AppError, BrowserAccess, BrowserState, Caller, Changes, DeviceKind, DevicesView, Engine,
    ErrorCode, Note, PairedDevice, PairingCode, api,
};
use tokio::runtime::{Handle, Runtime};
use tokio::sync::watch;

use crate::net::identity::{DeviceIdentity, PublicKey};
use crate::net::tls::{self, Trust};
use crate::net::wire::{self, Hello};
use crate::net::{address::Address, hex, random};
use crate::pair::{code, link, qr};
use crate::{Addresses, Pace, Tailscale, WebFiles};
use gate::Gate;
use serve::{Kind, Listening};
use showing::{Codes, Try};
use store::Store;

/// What the host tells the link.
pub struct LinkConfig {
    /// Where paired devices and the link's key are kept.
    pub data_dir: PathBuf,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// Where Android companions connect. A free port is used if it is taken.
    pub app_port: u16,
    /// Where the browser listener listens, on 127.0.0.1.
    pub browser_port: u16,
    /// The port Tailscale serves browsers on.
    pub https_port: u16,
    /// The built interface.
    pub web: Arc<dyn WebFiles>,
    /// Tailscale's command-line tool.
    pub tailscale: Arc<dyn Tailscale>,
    /// The addresses to give out.
    pub addresses: Arc<dyn Addresses>,
    /// Waits and time limits.
    pub pace: Pace,
}

type Listener = Arc<dyn Fn() + Send + Sync>;
pub(crate) type Listeners = Arc<Mutex<Vec<Listener>>>;

struct State {
    store: Store,
    code: Codes,
    app: Option<Listening>,
    browser: Option<Listening>,
    browsers: BrowserState,
    /// The tailnet name browsers must ask for.
    browser_name: Option<String>,
    /// Open change streams per device.
    open: HashMap<String, usize>,
    stopped: bool,
}

/// What the listeners and the host share.
struct Inner {
    engine: Arc<Engine>,
    config: LinkConfig,
    identity: DeviceIdentity,
    trust: Trust,
    tls: Arc<ServerConfig>,
    boot: String,
    /// The engine's contract, and each module's by id. They do not change while it runs.
    contract: String,
    contracts: HashMap<String, String>,
    handle: Handle,
    state: Mutex<State>,
    /// The changes to what the engine holds.
    changes: Mutex<changed::Log>,
    /// Counts what the change streams must say besides: devices, pairing, access.
    tells: AtomicU64,
    /// Moves when the change streams have something to say.
    signal: watch::Sender<u64>,
    /// Counts removals.
    revoked: watch::Sender<u64>,
    stopping: watch::Sender<bool>,
    gate: Arc<Gate>,
    /// Connections open now.
    connections: AtomicUsize,
    /// Changes under way, by device and request number.
    running: Mutex<HashSet<(String, String)>>,
    /// Wakes the thread that calls the host back.
    notify: mpsc::Sender<()>,
    listeners: Listeners,
    /// One run of Tailscale at a time.
    tailscale: Mutex<()>,
}

/// Counts one open connection for as long as it lives.
struct Connection<'a>(&'a AtomicUsize);

impl Drop for Connection<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The listeners, routes and paired devices of an engine.
pub struct Link {
    inner: Arc<Inner>,
    runtime: Option<Runtime>,
}

fn internal(message: &str, cause: impl std::fmt::Display) -> AppError {
    AppError {
        details: Some(cause.to_string()),
        ..AppError::new(ErrorCode::Internal, message)
    }
}

const START_FAILED: &str = "Connecting other devices could not be started.";

/// Calls the host back on a thread of its own, so a callback may call anything.
pub(crate) fn caller_back(listeners: Listeners) -> mpsc::Sender<()> {
    let (send, wakes) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        while wakes.recv().is_ok() {
            // Changes that piled up are told once.
            while wakes.try_recv().is_ok() {}
            let listeners = listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            for listener in listeners {
                listener();
            }
        }
    });
    send
}

impl Link {
    /// Opens the device store and starts whatever it needs.
    pub fn start(engine: Arc<Engine>, config: LinkConfig) -> Result<Arc<Self>, AppError> {
        let store = Store::open(&config.data_dir)?;
        let identity = DeviceIdentity::load_or_create(&config.data_dir.join("link-key.pk8"))
            .map_err(|e| internal(START_FAILED, e))?;
        let trust = Trust::new();
        let tls = tls::server_config(&identity, &trust).map_err(|e| internal(START_FAILED, e))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("talaria-link")
            .enable_all()
            .build()
            .map_err(|e| internal(START_FAILED, e))?;
        let boot = random::<16>().ok_or_else(|| internal(START_FAILED, "no randomness"))?;
        let contract = engine.info().contract;
        // Not `modules`, which waits for them to start: the link must not.
        let contracts = engine
            .module_contracts()
            .into_iter()
            .map(|(id, contract)| (id.to_owned(), contract.to_owned()))
            .collect();
        let listeners = Listeners::default();
        let inner = Arc::new(Inner {
            engine,
            identity,
            trust,
            tls,
            boot: hex(&boot),
            contract,
            contracts,
            handle: runtime.handle().clone(),
            state: Mutex::new(State {
                store,
                code: Codes::default(),
                app: None,
                browser: None,
                browsers: BrowserState::Off,
                browser_name: None,
                open: HashMap::new(),
                stopped: false,
            }),
            changes: Mutex::default(),
            tells: AtomicU64::new(0),
            signal: watch::channel(0).0,
            revoked: watch::channel(0).0,
            stopping: watch::channel(false).0,
            gate: Arc::default(),
            connections: AtomicUsize::new(0),
            running: Mutex::default(),
            notify: caller_back(listeners.clone()),
            listeners,
            tailscale: Mutex::new(()),
            config,
        });
        inner.reconcile(&mut inner.state());
        // Any told just before Talaria quit still have their time.
        let grace = inner.told_grace();
        if inner.state().store.has_waiting(now_millis(), grace) {
            inner.reconcile_after_grace();
        }
        // Tailscale can take a while to answer; the app does not wait for it to open.
        let browsers = inner.clone();
        inner
            .handle
            .spawn_blocking(move || browsers.refresh_browser(false));
        Ok(Arc::new(Self {
            inner,
            runtime: Some(runtime),
        }))
    }

    /// Everything the host's own window calls: device methods are answered here, the rest by
    /// the engine.
    pub fn dispatch(
        &self,
        caller: &Caller,
        method: &str,
        params: Value,
    ) -> Result<Value, AppError> {
        self.inner.dispatch(caller, method, params)
    }

    /// What the QR code holds while one shows, for pairing without a camera. It carries the
    /// secret: show it, never keep or log it.
    pub fn pairing_link(&self) -> Option<String> {
        self.inner.pairing_text(&self.inner.state())
    }

    /// The host calls this from the engine's change listener, with what it was told. Several
    /// heard at once may be given together.
    pub fn changed(&self, changes: impl Into<Changes>) {
        // Counted before it is said, so that whoever hears it reads the new count.
        self.inner.changes().add(changes.into());
        self.inner.signal.send_modify(|n| *n += 1);
    }

    /// Adds a callback for changes to devices or pairing.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.inner
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::new(listener));
    }

    /// Closes the listeners and every connection.
    pub fn stop(&self) {
        let (app, browser) = {
            let mut state = self.inner.state();
            state.stopped = true;
            state.code.clear();
            (state.app.take(), state.browser.take())
        };
        let _ = self.inner.stopping.send(true);
        for listening in [app, browser].into_iter().flatten() {
            listening.close(true, true);
        }
        // Wait for the connections to let go, so the engine can be opened again.
        let end = Instant::now() + Duration::from_secs(2);
        while self.inner.connections.load(Ordering::SeqCst) > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop();
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartPairing {
    kind: DeviceKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetAccess {
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Seconds since 1970 as `2026-12-26T10:20:00Z`.
fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // The civil date from a day count, with the year starting in March.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// Why browsers cannot connect, if they cannot.
fn unready(state: BrowserState) -> Option<&'static str> {
    match state {
        BrowserState::Off | BrowserState::Ready => None,
        BrowserState::NotInstalled => Some("Tailscale is not installed on this Mac."),
        BrowserState::SignedOut => Some("Tailscale is signed out on this Mac."),
        BrowserState::NoCertificates => {
            Some("HTTPS certificates are off for your Tailscale network.")
        }
        BrowserState::PortInUse => Some("The port Talaria serves browsers on is already in use."),
        BrowserState::Failed => Some("Tailscale could not serve Talaria."),
    }
}

fn note(kind: &str, title: &str, detail: &str) -> Note {
    Note {
        kind: kind.into(),
        title: title.into(),
        detail: detail.into(),
        item: None,
        failed: false,
    }
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changes(&self) -> MutexGuard<'_, changed::Log> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the engine holds now: this start of it, and the changes counted since.
    fn data_state(&self) -> String {
        self.state_at(self.changes().count())
    }

    fn state_at(&self, count: u64) -> String {
        format!("{}.{count}", self.boot)
    }

    fn connection(&self) -> Connection<'_> {
        self.connections.fetch_add(1, Ordering::SeqCst);
        Connection(&self.connections)
    }

    /// A removed device has been sent the answer saying so.
    fn told(self: &Arc<Self>, key: &PublicKey) {
        let first = self.state().store.told(key, now_millis());
        if first {
            self.reconcile_after_grace();
        }
    }

    /// How long after being told a removed device may still ask, in milliseconds.
    fn told_grace(&self) -> u64 {
        u64::try_from(self.config.pace.told_grace.as_millis()).unwrap_or(u64::MAX)
    }

    /// Looks again, once those just told have had their time to ask again.
    fn reconcile_after_grace(self: &Arc<Self>) {
        // A little over, so the clock has surely passed the moment.
        let wait = self.config.pace.told_grace + Duration::from_millis(100);
        let inner = self.clone();
        self.handle.spawn(async move {
            tokio::time::sleep(wait).await;
            let _ = tokio::task::spawn_blocking(move || {
                inner.reconcile(&mut inner.state());
                inner.tell();
            })
            .await;
        });
    }

    /// Tells the change streams and the host.
    fn tell(&self) {
        self.tells.fetch_add(1, Ordering::SeqCst);
        self.signal.send_modify(|n| *n += 1);
        let _ = self.notify.send(());
    }

    /// Makes TLS trust and the app listener match the store and the code. The listener runs
    /// only while an Android device is paired, a removed one has yet to hear of it, or an
    /// Android code shows.
    fn reconcile(self: &Arc<Self>, state: &mut State) {
        self.reconcile_then(state, true);
    }

    /// With `wait`, a closed listener's port is free on return; a task of the link's own
    /// runtime cannot wait for that.
    fn reconcile_then(self: &Arc<Self>, state: &mut State, wait: bool) {
        let showing = state.code.current_for(DeviceKind::Android).is_some();
        self.trust.replace(state.store.keys());
        self.trust.set_open(showing);
        let waiting =
            state.store.has_android() || state.store.has_waiting(now_millis(), self.told_grace());
        let wanted = !state.stopped && (showing || waiting);
        if !wanted {
            if let Some(listening) = state.app.take() {
                listening.close(false, wait);
            }
        } else if state.app.is_none() {
            // The configured port, else the one used last, else any.
            let ports: Vec<u16> = Some(self.config.app_port)
                .filter(|&p| p != 0)
                .into_iter()
                .chain(state.store.app_port())
                .chain([0])
                .collect();
            state.app = serve::bind(Ipv4Addr::UNSPECIFIED, &ports)
                .and_then(|l| serve::listen(self, l, Kind::App));
        }
        // A port other than the usual one is worth keeping only while a device knows of it.
        let kept = state.app.as_ref().map(|a| a.port).filter(|_| waiting);
        if !state.stopped {
            state.store.set_app_port(kept);
        }
    }

    /// Runs Tailscale and the browser listener to match what was chosen.
    fn refresh_browser(self: &Arc<Self>, turned_off: bool) {
        let _one = self
            .tailscale
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (wanted, port, before) = {
            let state = self.state();
            (
                state.store.browser_access() && !state.stopped,
                state.browser.as_ref().map(|b| b.port),
                (state.browsers, state.browser_name.clone()),
            )
        };
        let tailscale = self.config.tailscale.as_ref();
        let https = self.config.https_port;
        let (status, name) = if wanted {
            match tail::name(tailscale).and_then(|name| self.serve_browsers(port).map(|()| name)) {
                Ok(name) => (BrowserState::Ready, Some(name)),
                Err(status) => (status, None),
            }
        } else {
            (BrowserState::Off, None)
        };
        let closed = {
            let mut state = self.state();
            state.browsers = status;
            state.browser_name.clone_from(&name);
            if status == BrowserState::Ready {
                None
            } else {
                state.browser.take()
            }
        };
        let local = port.unwrap_or(self.config.browser_port);
        if let Some(listening) = closed {
            listening.close(true, true);
        }
        if turned_off {
            tail::unserve(tailscale, https, local);
        }
        if before != (status, name) {
            self.tell();
        }
    }

    /// Opens the browser listener, if it is not open, and points Tailscale at it. The port is
    /// taken first, so Tailscale is never pointed at somebody else's.
    fn serve_browsers(self: &Arc<Self>, open: Option<u16>) -> Result<(), BrowserState> {
        let port = if let Some(port) = open {
            port
        } else {
            let listening = serve::bind(Ipv4Addr::LOCALHOST, &[self.config.browser_port])
                .and_then(|l| serve::listen(self, l, Kind::Browser))
                .ok_or(BrowserState::Failed)?;
            let port = listening.port;
            let mut state = self.state();
            if state.stopped {
                return Err(BrowserState::Off);
            }
            state.browser = Some(listening);
            port
        };
        tail::serve(self.config.tailscale.as_ref(), self.config.https_port, port)
    }

    /// `https://name` as browsers write it, without the port HTTPS implies.
    fn browser_host(&self, name: &str) -> String {
        match self.config.https_port {
            443 => name.into(),
            port => format!("{name}:{port}"),
        }
    }

    fn app_port(&self, state: &State) -> u16 {
        state.app.as_ref().map_or(self.config.app_port, |a| a.port)
    }

    /// The addresses given out, each with the app port.
    fn addresses(&self, port: u16) -> Vec<String> {
        let given = self.config.addresses.current();
        given
            .into_iter()
            .map(|a| match Address::parse(&a).map(|parsed| parsed.port()) {
                Ok(None) => format!("{a}:{port}"),
                _ => a,
            })
            .collect()
    }

    fn hello(&self) -> Hello {
        let info = self.engine.info();
        let port = self.app_port(&self.state());
        Hello {
            product: "talaria".into(),
            protocol: 1,
            sandbox: self.config.sandbox,
            version: info.version,
            contract: info.contract,
            name: info.device_name,
            boot: self.boot.clone(),
            addresses: self.addresses(port),
        }
    }

    /// Settles a try at code `serial` and tidies up after it.
    fn settle(self: &Arc<Self>, serial: u64, right: bool) -> Try {
        let result = {
            let mut state = self.state();
            let result = state.code.settle(serial, right);
            // A right code keeps the listener until the device is stored.
            if result == Try::Wrong(0) {
                self.reconcile_then(&mut state, false);
            }
            result
        };
        if result != Try::Gone {
            self.tell();
        }
        result
    }

    fn seen(&self, id: &str) {
        let every = self.config.pace.last_seen_every.as_secs();
        let now = now_secs();
        self.state().store.seen(id, now, every, || utc(now));
    }

    /// Stores a newly paired device, with its entry in Activity.
    fn add(self: &Arc<Self>, device: store::Device) -> Result<(), AppError> {
        let caller = Caller {
            device_id: Some(device.id.clone()),
            device: device.name.clone(),
            request: None,
        };
        let paired = note("device_paired", &device.name, "Paired");
        let id = device.id.clone();
        let added = self
            .engine
            .recorded(&caller, paired, || self.state().store.add(device));
        self.reconcile(&mut self.state());
        added?;
        self.seen(&id);
        self.tell();
        Ok(())
    }

    fn dispatch(
        self: &Arc<Self>,
        caller: &Caller,
        method: &str,
        params: Value,
    ) -> Result<Value, AppError> {
        match method {
            "devices_list" => {
                api::read::<Nothing>(params)?;
                self.refresh_browser(false);
            }
            "device_pair_start" => {
                let p: StartPairing = api::read(params)?;
                self.start_pairing(p.kind)?;
            }
            "device_pair_cancel" => {
                api::read::<Nothing>(params)?;
                let mut state = self.state();
                state.code.clear();
                self.reconcile(&mut state);
                drop(state);
                self.tell();
            }
            "device_remove" => {
                let p: Remove = api::read(params)?;
                self.remove(caller, &p.id)?;
            }
            "browser_access_set" => {
                let p: SetAccess = api::read(params)?;
                self.set_access(caller, p.enabled)?;
            }
            _ => return api::dispatch(&self.engine, caller, method, params),
        }
        serde_json::to_value(self.view(caller))
            .map_err(|e| internal("The reply could not be written.", e))
    }

    fn start_pairing(self: &Arc<Self>, kind: DeviceKind) -> Result<(), AppError> {
        if kind == DeviceKind::Browser {
            self.refresh_browser(false);
        }
        let random = || internal("A code could not be made.", "no randomness");
        let secret = link::secret().ok_or_else(random)?;
        let digits = code::generate().ok_or_else(random)?;
        let life = self.config.pace.code_life;
        let serial = {
            let mut state = self.state();
            if kind == DeviceKind::Browser && state.browsers != BrowserState::Ready {
                return Err(AppError::new(
                    ErrorCode::Prerequisite,
                    "Turn on access from browsers first.",
                ));
            }
            let serial = state.code.show(kind, secret, digits, Instant::now() + life);
            self.reconcile(&mut state);
            if kind == DeviceKind::Android && state.app.is_none() {
                state.code.clear();
                self.reconcile(&mut state);
                return Err(AppError::new(
                    ErrorCode::Io,
                    "Talaria could not open a port for your phone.",
                ));
            }
            serial
        };
        let inner = self.clone();
        self.handle.spawn(async move {
            tokio::time::sleep(life).await;
            let _ = tokio::task::spawn_blocking(move || inner.expire(serial)).await;
        });
        self.tell();
        Ok(())
    }

    fn expire(self: &Arc<Self>, serial: u64) {
        let mut state = self.state();
        if state.code.expire(serial) {
            self.reconcile(&mut state);
            drop(state);
            self.tell();
        }
    }

    fn remove(self: &Arc<Self>, caller: &Caller, id: &str) -> Result<(), AppError> {
        let name = self.state().store.get(id).map(|d| d.name.clone());
        let removed = note(
            "device_removed",
            name.as_deref().unwrap_or("Device"),
            "Removed",
        );
        let result = self.engine.recorded(caller, removed, || {
            let mut state = self.state();
            let result = state.store.remove(id);
            self.reconcile(&mut state);
            result
        });
        // Also after a failed save: the device is gone from memory.
        self.revoked.send_modify(|n| *n += 1);
        self.tell();
        result
    }

    /// The choice is stored whatever happens next; its entry says whether browsers can
    /// connect.
    fn set_access(self: &Arc<Self>, caller: &Caller, enabled: bool) -> Result<(), AppError> {
        let detail = if enabled { "Turned on" } else { "Turned off" };
        let changed = note("browser_access", "Browser access", detail);
        let result = self.engine.recorded(caller, changed, || {
            self.state().store.set_browser_access(enabled)?;
            self.refresh_browser(!enabled);
            let state = self.state().browsers;
            match unready(state).filter(|_| enabled) {
                // Not the caller's doing, so the entry is kept as failed.
                Some(why) => Err(AppError::new(ErrorCode::Io, why)),
                None => Ok(()),
            }
        });
        self.tell();
        // Browsers not being served is in the view; only a choice not stored is an error.
        if self.state().store.browser_access() == enabled {
            Ok(())
        } else {
            result
        }
    }

    fn pairing_text(&self, state: &State) -> Option<String> {
        let showing = state.code.current()?;
        let secret = showing.secret.clone();
        Some(match showing.kind {
            DeviceKind::Android => link::PairLink {
                sandbox: self.config.sandbox,
                key: self.identity.public_key(),
                port: self.app_port(state),
                addresses: self.config.addresses.current(),
                secret,
            }
            .write(),
            DeviceKind::Browser => {
                let host = self.browser_host(state.browser_name.as_deref()?);
                format!("https://{host}/pair#{secret}")
            }
        })
    }

    fn view(&self, caller: &Caller) -> DevicesView {
        let state = self.state();
        let devices = state
            .store
            .devices()
            .iter()
            .map(|d| PairedDevice {
                id: d.id.clone(),
                name: d.name.clone(),
                kind: d.kind,
                connected: state.open.contains_key(&d.id),
                last_seen: d.last_seen.clone(),
                current: caller.device_id.as_ref() == Some(&d.id),
            })
            .collect();
        let browser_host = state
            .browser_name
            .as_deref()
            .map(|name| self.browser_host(name));
        let pairing = state.code.current().and_then(|showing| {
            let port = self.app_port(&state);
            let address = match showing.kind {
                DeviceKind::Android => {
                    let first = self.config.addresses.current().into_iter().next()?;
                    // The port is typed only when it is not the one the phone assumes.
                    let plain = Address::parse(&first).is_ok_and(|a| a.port().is_none());
                    if plain && port != wire::app_port(self.config.sandbox) {
                        format!("{first}:{port}")
                    } else {
                        first
                    }
                }
                DeviceKind::Browser => format!("https://{}/pair", browser_host.as_deref()?),
            };
            let text = self.pairing_text(&state)?;
            let (qr, qr_size) = qr::path(&text)?;
            let left = showing.ends.saturating_duration_since(Instant::now());
            Some(PairingCode {
                kind: showing.kind,
                qr,
                qr_size,
                address,
                code: code::display(&showing.digits),
                seconds_left: u32::try_from(left.as_millis().div_ceil(1000)).unwrap_or(u32::MAX),
            })
        });
        DevicesView {
            devices,
            pairing,
            browser: BrowserAccess {
                enabled: state.store.browser_access(),
                state: state.browsers,
                address: browser_host.map(|host| format!("https://{host}")),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_are_written_in_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_798_280_400), "2026-12-26T10:20:00Z");
        assert_eq!(utc(951_827_696), "2000-02-29T12:34:56Z");
    }
}
