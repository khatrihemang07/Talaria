//! The companion side of the link: it alone connects. It dials, calls, follows the change
//! stream and keeps a read-only saved copy.

mod backoff;
mod conn;
mod heard;
mod pairing;
mod saved;
mod state;

use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use http_body_util::BodyExt;
use hyper::body::Bytes;
use hyper::{Method, StatusCode};
use rustls::ClientConfig;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, BrowserAccess, BrowserState, Changes, DevicesView, ErrorCode};
use tokio::runtime::Runtime;
use tokio::sync::{Notify, watch};

use crate::engine::{Listeners, caller_back};
use crate::net::identity::{DeviceIdentity, PublicKey};
use crate::net::tls::{self, Trust};
use crate::net::wire::{self, Call, Hello, MOST_IN};
use crate::net::{hex, random};
use crate::{Pace, Vault};
use backoff::{Backoff, jittered};
use conn::{Answer, Conn, Failed};
use heard::{Heard, Scope};
use pairing::{Offer, Paired};
use saved::Copies;
use state::Kept;

const KEY_FILE: &str = "companion-key.pk8";

/// Methods that change nothing: they are retried once and need no number.
const READS: [&str; 13] = [
    "engine_info",
    "modules_list",
    "settings_get",
    "module_settings_get",
    "home",
    "module_query",
    "activity_page",
    "devices_list",
    "ai_view",
    "ai_usage",
    "ai_requests",
    "ai_found",
    "ai_models",
];

/// Where this device stands with its engine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionStatus {
    /// Whether it is paired.
    pub paired: bool,
    /// The engine's name, kept after removal.
    pub engine_name: Option<String>,
    /// Whether the engine answered last time.
    pub reachable: bool,
    /// Whether the engine removed this device.
    pub removed: bool,
}

/// What was last seen of one answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Saved {
    /// The answer.
    pub value: Value,
    /// When it was read, in milliseconds since 1970.
    pub at: u64,
    /// The contract it was read under: the module's for `module_query`, the engine's for the
    /// rest. A copy is kept when the engine's changes, so show only what can be read.
    pub contract: String,
    /// Whether the engine still holds what it held when this was read. False too while this
    /// device cannot hear of changes. Absent where the engine did not number what it held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<bool>,
}

/// The data of a `changed` event.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Changed {
    /// What the engine holds now; an older one does not say.
    state: Option<String>,
    /// The modules that alone changed; without it, anything may have.
    modules: Option<Vec<String>>,
}

/// How a change stream ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    NeverOpened,
    /// It was open and was lost.
    Lost,
    /// The engine said this device was removed.
    Removed,
}

/// Told to the connection tasks: they start afresh when `epoch` moves.
#[derive(Debug, Clone, Copy)]
struct Wake {
    front: bool,
    epoch: u64,
}

struct State {
    kept: Kept,
    /// TLS for this pairing.
    tls: Option<Arc<ClientConfig>>,
    reachable: bool,
    /// What the engine holds, as the open change stream last said; nothing while there is none.
    heard: Option<Heard>,
    /// Moves on each pairing, unpairing and removal, so that late answers are dropped.
    pairing: u64,
}

type ChangeListener = Arc<dyn Fn(&Changes) + Send + Sync>;
type ChangeListeners = Arc<Mutex<Vec<ChangeListener>>>;

/// As `caller_back`, saying what changed: what piled up is told once, put together.
fn told_back(listeners: ChangeListeners) -> mpsc::Sender<Changes> {
    let (send, wakes) = mpsc::channel::<Changes>();
    std::thread::spawn(move || {
        while let Ok(mut changes) = wakes.recv() {
            while let Ok(more) = wakes.try_recv() {
                changes.merge(&more);
            }
            let listeners = listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            for listener in listeners {
                listener(&changes);
            }
        }
    });
    send
}

struct Inner {
    dir: PathBuf,
    sandbox: bool,
    vault: Arc<dyn Vault>,
    pace: Pace,
    state: Mutex<State>,
    wake: watch::Sender<Wake>,
    /// A call got an answer, so there is no point waiting to follow again.
    answered: Notify,
    /// Idle connections, each with the epoch and moment it was put back.
    idle: Mutex<Vec<(Conn, u64, Instant)>>,
    copies: Copies,
    notify: mpsc::Sender<Changes>,
    listeners: ChangeListeners,
    /// Wakes the thread that says an answer was lost.
    checking: mpsc::Sender<()>,
    checkers: Listeners,
}

/// A device that relies on an engine.
pub struct Companion {
    inner: Arc<Inner>,
    runtime: Option<Runtime>,
}

fn not_paired(removed: bool) -> AppError {
    AppError::new(
        ErrorCode::NotPaired,
        if removed {
            "This device was removed from your Mac."
        } else {
            "This device is not connected to a Mac."
        },
    )
}

fn unreachable() -> AppError {
    AppError::new(ErrorCode::Unreachable, "Your Mac cannot be reached.")
}

fn unconfirmed() -> AppError {
    AppError::new(
        ErrorCode::Unconfirmed,
        "Your Mac did not confirm this. Check before trying again.",
    )
}

fn stopped() -> AppError {
    AppError::new(ErrorCode::Internal, "Talaria could not reach for your Mac.")
}

/// What a device that has just left sees of the engine's devices: nothing.
fn no_devices() -> DevicesView {
    DevicesView {
        devices: Vec::new(),
        pairing: None,
        browser: BrowserAccess {
            enabled: false,
            state: BrowserState::Off,
            address: None,
        },
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn client_tls(identity: &DeviceIdentity, engine: PublicKey) -> Option<Arc<ClientConfig>> {
    let trust = Trust::new();
    trust.pin(engine);
    tls::client_config(identity, &trust).ok()
}

/// What it takes to reach the engine of one pairing.
struct Reach {
    tls: Arc<ClientConfig>,
    addresses: Vec<String>,
    port: u16,
    pairing: u64,
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn idle(&self) -> MutexGuard<'_, Vec<(Conn, u64, Instant)>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells of a change in where this device stands: anything may look different.
    fn tell(&self) {
        let _ = self.notify.send(Changes::everything());
    }

    fn epoch(&self) -> u64 {
        self.wake.borrow().epoch
    }

    /// Drops every kept connection and starts the change stream afresh.
    fn afresh(&self, front: Option<bool>) {
        self.wake.send_modify(|w| {
            w.front = front.unwrap_or(w.front);
            w.epoch += 1;
        });
        self.idle().clear();
        // Nothing is heard until a new stream is open.
        self.state().heard = None;
    }

    fn status(&self) -> CompanionStatus {
        let state = self.state();
        let paired = state.kept.engine_key.is_some();
        CompanionStatus {
            paired,
            engine_name: state.kept.engine_name.clone(),
            reachable: paired && state.reachable,
            removed: state.kept.removed,
        }
    }

    fn reach(&self) -> Result<Reach, AppError> {
        let state = self.state();
        match &state.tls {
            Some(tls) if state.kept.engine_key.is_some() => Ok(Reach {
                tls: tls.clone(),
                addresses: state.kept.addresses.clone(),
                port: state.kept.port,
                pairing: state.pairing,
            }),
            _ => Err(not_paired(state.kept.removed)),
        }
    }

    async fn dial(&self, reach: &Reach) -> Option<Conn> {
        let usual = wire::app_port(self.sandbox);
        let candidates = conn::candidates(&reach.addresses, reach.port, usual);
        let found = conn::dial(candidates, &reach.tls, self.pace.connect).await;
        found.map(|(conn, _)| conn)
    }

    /// A kept connection, or a new one.
    async fn connection(&self, reach: &Reach) -> Option<Conn> {
        let epoch = self.epoch();
        loop {
            let kept = self.idle().pop();
            match kept {
                Some((conn, at, since))
                    if at == epoch && since.elapsed() < self.pace.idle && conn.is_open() =>
                {
                    return Some(conn);
                }
                Some(_) => {}
                None => return self.dial(reach).await,
            }
        }
    }

    fn put_back(&self, conn: Conn, epoch: u64) {
        let mut idle = self.idle();
        if epoch == self.epoch() && idle.len() < 4 {
            idle.push((conn, epoch, Instant::now()));
        }
    }

    /// Notes whether the engine answered.
    fn reached(&self, pairing: u64, reachable: bool) {
        let changed = {
            let mut state = self.state();
            if state.pairing != pairing || state.reachable == reachable {
                false
            } else {
                state.reachable = reachable;
                true
            }
        };
        if changed {
            self.tell();
        }
    }

    /// Forgets the engine and everything kept from it.
    fn forget(&self, state: &mut State, kept: Kept) {
        state.pairing += 1;
        state.kept = kept;
        state.tls = None;
        state.reachable = false;
        state.heard = None;
        self.copies.erase();
        let _ = std::fs::remove_file(self.dir.join(KEY_FILE));
        if state.kept.save(&self.dir).is_err() {
            // Without the file it still comes back unpaired.
            let _ = std::fs::remove_file(self.dir.join("companion.json"));
        }
    }

    /// Remembers that the removal to come is one this device asked for, also over a restart.
    fn set_leaving(&self, leaving: bool) {
        let mut state = self.state();
        if state.kept.engine_key.is_some() {
            state.kept.leaving = leaving;
            let _ = state.kept.save(&self.dir);
        }
    }

    /// The engine said this device was removed.
    fn removed(&self, pairing: u64) {
        {
            let mut state = self.state();
            if state.pairing != pairing {
                return;
            }
            // Only a removal made elsewhere is something to tell the person.
            let kept = if state.kept.leaving {
                Kept::default()
            } else {
                Kept {
                    engine_name: state.kept.engine_name.clone(),
                    removed: true,
                    ..Kept::default()
                }
            };
            self.forget(&mut state, kept);
        }
        self.idle().clear();
        self.wake.send_modify(|w| w.epoch += 1);
        self.tell();
    }

    /// Keeps an answer the interface asked for, in place of any read before.
    fn keep(&self, pairing: u64, method: &str, params: &Value, read: &Saved, held: Option<String>) {
        if !saved::kept(method, params) {
            return;
        }
        // Under the lock, so nothing is written after a removal has erased the copies.
        let state = self.state();
        if state.pairing == pairing {
            self.copies.put(method, params, read, held);
        }
    }

    /// One request and its answer. A new start drops the wait: the connection may be dead.
    async fn once(&self, reach: &Reach, body: Bytes) -> Result<Answer, Failed> {
        let mut wake = self.wake.subscribe();
        let epoch = wake.borrow_and_update().epoch;
        let Some(mut conn) = self.connection(reach).await else {
            return Err(Failed::NotSent);
        };
        let answer = tokio::select! {
            answer = tokio::time::timeout(
                self.pace.answer,
                conn.send(Method::POST, "/call", body),
            ) => answer.unwrap_or(Err(Failed::Slow)),
            _ = wake.wait_for(|w| w.epoch != epoch) => Err(Failed::Slow),
        };
        if answer.is_ok() {
            self.put_back(conn, epoch);
        }
        answer
    }

    /// A call from the host. One asking for this device's own removal is answered by being
    /// turned away, which is then success.
    async fn call(&self, method: String, params: Value) -> Result<Value, AppError> {
        let id = self.state().kept.device_id.clone();
        let own =
            method == "device_remove" && id.is_some() && params["id"].as_str() == id.as_deref();
        if !own {
            return self.ask_engine(method, params).await;
        }
        self.set_leaving(true);
        match self.ask_engine(method, params).await {
            Err(e) if e.code == ErrorCode::NotPaired => {
                serde_json::to_value(no_devices()).map_err(|_| stopped())
            }
            Err(e) => {
                if e.code != ErrorCode::Unconfirmed {
                    self.set_leaving(false);
                }
                Err(e)
            }
            answered => answered,
        }
    }

    async fn ask_engine(&self, method: String, params: Value) -> Result<Value, AppError> {
        let first = self.reach()?;
        let changing = !READS.contains(&method.as_str());
        let request = if changing {
            Some(hex(&random::<16>().ok_or_else(stopped)?))
        } else {
            None
        };
        let body = serde_json::to_vec(&Call {
            request,
            method: method.clone(),
            params: params.clone(),
        })
        .map_err(|_| stopped())?;
        if body.len() > MOST_IN {
            return Err(AppError::validation("That is too large to send."));
        }
        let body = Bytes::from(body);
        let mut reach = first;
        let pairing = reach.pairing;
        let (mut sent, mut failures, mut until) = (false, 0, None);
        // Given up on once, without yet knowing whether the answer is lost or only slow.
        let (mut slow, mut said) = (false, false);
        loop {
            match self.once(&reach, body.clone()).await {
                // Still running there: ask again for as long as it says so.
                Ok(Answer {
                    status: StatusCode::ACCEPTED,
                    ..
                }) if changing => {
                    (sent, slow, until) = (true, false, None);
                    self.reached(pairing, true);
                    tokio::time::sleep(self.pace.retry_gap).await;
                    reach = self.reach()?;
                    if reach.pairing != pairing {
                        return Err(not_paired(false));
                    }
                    continue;
                }
                Ok(answer) => return self.answer(pairing, &method, &params, answer),
                Err(failed) => {
                    sent |= failed != Failed::NotSent;
                    // Lost with its connection, or slow and then not reached either.
                    if changing && sent && !said && (failed == Failed::Lost || slow) {
                        said = true;
                        let _ = self.checking.send(());
                    }
                    slow |= failed == Failed::Slow;
                }
            }
            failures += 1;
            if !changing || !sent {
                // Nothing happened, or nothing could: one more go, then give up.
                if failures > 1 {
                    self.reached(pairing, false);
                    return Err(unreachable());
                }
            } else {
                let end = *until.get_or_insert_with(|| Instant::now() + self.pace.retry_for);
                if Instant::now() >= end {
                    self.reached(pairing, false);
                    return Err(unconfirmed());
                }
                tokio::time::sleep(self.pace.retry_gap).await;
            }
            reach = self.reach()?;
            if reach.pairing != pairing {
                return Err(not_paired(false));
            }
        }
    }

    fn answer(
        &self,
        pairing: u64,
        method: &str,
        params: &Value,
        answer: Answer,
    ) -> Result<Value, AppError> {
        let Answer {
            status,
            contract,
            state: held,
            body,
        } = answer;
        if status == StatusCode::OK {
            let value: Value = serde_json::from_slice(&body).map_err(|_| stopped())?;
            self.reached(pairing, true);
            self.answered.notify_waiters();
            let read = Saved {
                value: value.clone(),
                at: now_millis(),
                contract,
                current: None,
            };
            self.keep(pairing, method, params, &read, held);
            return Ok(value);
        }
        // Turned away without a word: an engine that does not know this device.
        let error = serde_json::from_slice::<AppError>(&body).map_err(|_| unreachable())?;
        if error.code == ErrorCode::NotPaired {
            self.removed(pairing);
        } else {
            self.reached(pairing, true);
        }
        Err(error)
    }

    /// Follows the engine for as long as the app is in front.
    async fn follow(self: Arc<Self>) {
        let mut wake = self.wake.subscribe();
        let mut backoff = Backoff::new(self.pace.backoff.clone(), self.pace.backoff_steady);
        let mut seen = 0;
        loop {
            let now = *wake.borrow_and_update();
            if now.epoch != seen {
                seen = now.epoch;
                backoff.reset();
            }
            let reach = self.reach().ok().filter(|_| now.front);
            let Some(reach) = reach else {
                if wake.changed().await.is_err() {
                    return;
                }
                continue;
            };
            let ended = tokio::select! {
                ended = self.stream(&reach) => Some(ended),
                _ = wake.wait_for(|w| w.epoch != seen) => None,
            };
            // Without a stream, changes go unheard.
            self.state().heard = None;
            let Some(ended) = ended else {
                continue;
            };
            // Whatever was kept is as dead as the stream.
            self.idle().clear();
            // Removed: asking again at once gets the answer that says so.
            if ended == Ended::Removed {
                backoff.reset();
                continue;
            }
            self.reached(reach.pairing, false);
            if ended == Ended::Lost {
                backoff.reset();
            }
            let chance = random::<1>().map_or(128, |[byte]| byte);
            tokio::select! {
                () = tokio::time::sleep(jittered(backoff.next_delay(), chance)) => {}
                () = self.answered.notified() => backoff.reset(),
                _ = wake.wait_for(|w| w.epoch != seen) => {}
            }
        }
    }

    /// One change stream, until it ends or goes silent.
    async fn stream(&self, reach: &Reach) -> Ended {
        let Some(mut conn) = self.dial(reach).await else {
            return Ended::NeverOpened;
        };
        let ask = async {
            self.greet(&mut conn, reach).await?;
            let response = conn
                .open(Method::GET, "/changes", Bytes::new())
                .await
                .ok()?;
            Some(response)
        };
        let Ok(Some(response)) = tokio::time::timeout(self.pace.answer, ask).await else {
            return Ended::NeverOpened;
        };
        if response.status() == StatusCode::UNAUTHORIZED {
            self.removed(reach.pairing);
            return Ended::NeverOpened;
        }
        if response.status() != StatusCode::OK {
            return Ended::NeverOpened;
        }
        self.hear(reach.pairing, conn::state_of(&response).map(Heard::opened));
        self.reached(reach.pairing, true);
        // Anything may have changed while nothing was followed.
        self.tell();
        let mut body = response.into_body();
        let mut text = Vec::new();
        let mut changed = false;
        while let Ok(Some(Ok(frame))) = tokio::time::timeout(self.pace.silence, body.frame()).await
        {
            let Ok(data) = frame.into_data() else {
                continue;
            };
            text.extend_from_slice(&data);
            while let Some(end) = text.iter().position(|&b| b == b'\n') {
                match text.drain(..=end).as_slice() {
                    b"event: changed\n" => changed = true,
                    // Not acted on until the engine has said it to a request of ours,
                    // which is how it knows this device heard.
                    b"event: removed\n" => return Ended::Removed,
                    line => {
                        if let Some(data) = line.strip_prefix(b"data: ")
                            && std::mem::take(&mut changed)
                        {
                            let data: Changed = serde_json::from_slice(data).unwrap_or_default();
                            let touched = Changes::of(data.modules.clone());
                            self.followed(reach.pairing, data);
                            let _ = self.notify.send(touched);
                        }
                    }
                }
            }
            // The engine sends short lines only.
            if text.len() > 1024 {
                break;
            }
        }
        Ended::Lost
    }

    /// Notes what the engine says it holds, on a new stream.
    fn hear(&self, pairing: u64, heard: Option<Heard>) {
        let mut state = self.state();
        if state.pairing == pairing {
            state.heard = heard;
        }
    }

    /// Notes what the engine says has changed since.
    fn followed(&self, pairing: u64, said: Changed) {
        let mut state = self.state();
        if state.pairing != pairing {
            return;
        }
        state.heard = match (state.heard.take(), said.state) {
            (Some(heard), Some(next)) => Some(heard.moved(next, said.modules)),
            (None, Some(next)) => Some(Heard::opened(next)),
            (_, None) => None,
        };
    }

    /// On each connect: the engine's name and addresses. Nothing asked here is kept, since the
    /// interface did not ask.
    async fn greet(&self, conn: &mut Conn, reach: &Reach) -> Option<()> {
        let Answer { status, body, .. } =
            conn.send(Method::GET, "/hello", Bytes::new()).await.ok()?;
        if status == StatusCode::UNAUTHORIZED {
            self.removed(reach.pairing);
            return None;
        }
        let hello: Hello = serde_json::from_slice(&body).ok()?;
        {
            let mut state = self.state();
            if state.pairing != reach.pairing {
                return None;
            }
            let mut kept = state.kept.clone();
            kept.engine_name = Some(hello.name);
            if !hello.addresses.is_empty() {
                kept.addresses = hello.addresses;
            }
            if kept != state.kept {
                let _ = kept.save(&self.dir);
                state.kept = kept;
            }
        }
        Some(())
    }

    /// Takes on a new engine.
    fn paired(&self, identity: &DeviceIdentity, paired: Paired) -> Result<(), AppError> {
        let tls = client_tls(identity, paired.key).ok_or_else(stopped)?;
        {
            let mut state = self.state();
            let kept = Kept {
                engine_key: Some(paired.key.to_hex()),
                device_id: paired.id,
                engine_name: Some(paired.name),
                addresses: paired.addresses,
                port: paired.port,
                ..Kept::default()
            };
            // What another engine said is not this one's.
            if state.kept.engine_key != kept.engine_key {
                self.copies.erase();
            }
            kept.save(&self.dir)
                .map_err(|e| AppError::io("The pairing could not be saved.", e))?;
            state.pairing += 1;
            state.kept = kept;
            state.tls = Some(tls);
            state.reachable = true;
        }
        self.afresh(None);
        self.tell();
        Ok(())
    }
}

impl Companion {
    /// Opens what was kept in `data_dir` and, if paired, starts reaching the engine.
    pub fn open(data_dir: PathBuf, sandbox: bool, vault: Arc<dyn Vault>, pace: Pace) -> Self {
        let kept = Kept::load(&data_dir);
        let engine = kept.engine_key.as_deref().and_then(PublicKey::from_hex);
        let identity = engine.and_then(|_| {
            let path = data_dir.join(KEY_FILE);
            // A lost key cannot be replaced without pairing again.
            path.is_file()
                .then(|| DeviceIdentity::load_or_create(&path).ok())
                .flatten()
        });
        let tls = identity.zip(engine).and_then(|(i, e)| client_tls(&i, e));
        let kept = if engine.is_some() && tls.is_none() {
            Kept::default()
        } else {
            kept
        };
        let listeners = ChangeListeners::default();
        let checkers = Listeners::default();
        let inner = Arc::new(Inner {
            copies: Copies::new(&data_dir, vault.clone()),
            dir: data_dir,
            sandbox,
            vault,
            pace,
            state: Mutex::new(State {
                kept,
                tls,
                reachable: false,
                heard: None,
                pairing: 0,
            }),
            wake: watch::channel(Wake {
                front: true,
                epoch: 1,
            })
            .0,
            answered: Notify::new(),
            idle: Mutex::default(),
            notify: told_back(Arc::clone(&listeners)),
            listeners,
            checking: caller_back(Arc::clone(&checkers)),
            checkers,
        });
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("talaria-companion")
            .enable_all()
            .build()
            .ok();
        if let Some(runtime) = &runtime {
            runtime.spawn(inner.clone().follow());
        }
        Self { inner, runtime }
    }

    /// Runs `work` on the link's own runtime and waits, from whatever thread this is.
    fn wait<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> Result<T, AppError> {
        let runtime = self.runtime.as_ref().ok_or_else(stopped)?;
        let (send, done) = mpsc::channel();
        runtime.spawn(async move {
            let _ = send.send(work.await);
        });
        done.recv().map_err(|_| stopped())
    }

    /// Where it stands now.
    pub fn status(&self) -> CompanionStatus {
        self.inner.status()
    }

    /// Pairs with what a scanned `talaria://pair` link describes.
    pub fn pair_link(&self, link: &str) -> Result<CompanionStatus, AppError> {
        let link = link.to_owned();
        self.pair(None, link)
    }

    /// Pairs with a typed address and code.
    pub fn pair_code(&self, address: &str, code: &str) -> Result<CompanionStatus, AppError> {
        self.pair(Some(address.to_owned()), code.to_owned())
    }

    fn pair(&self, address: Option<String>, secret: String) -> Result<CompanionStatus, AppError> {
        let inner = self.inner.clone();
        self.wait(async move {
            let path = inner.dir.join(KEY_FILE);
            // The key of a current pairing is kept, so the engine replaces that entry.
            let had_key = path.is_file();
            let identity = DeviceIdentity::load_or_create(&path)
                .map_err(|e| AppError::io("This device's key could not be made.", e))?;
            let offer = Offer {
                identity: &identity,
                sandbox: inner.sandbox,
                name: inner.vault.device_name(),
                pace: &inner.pace,
            };
            let paired = match &address {
                Some(address) => offer.typed(address, &secret).await,
                None => offer.link(&secret).await,
            };
            match paired {
                Ok(paired) => inner.paired(&identity, paired)?,
                Err(e) => {
                    if !had_key {
                        let _ = std::fs::remove_file(&path);
                    }
                    return Err(e);
                }
            }
            Ok(inner.status())
        })?
    }

    /// Leaves the engine and erases everything kept from it. The engine is told if it answers.
    pub fn unpair(&self) {
        let status = self.status();
        if status.paired && status.reachable {
            let devices = self.call("devices_list", Value::Null).ok();
            let id = devices.and_then(|view| {
                let all = view["devices"].as_array()?;
                let me = all.iter().find(|d| d["current"] == true)?;
                me["id"].as_str().map(str::to_owned)
            });
            if let Some(id) = id {
                self.inner.set_leaving(true);
                let inner = self.inner.clone();
                let _ = self.wait(async move {
                    let call = json!({ "method": "device_remove", "params": { "id": id } });
                    let reach = inner.reach().ok()?;
                    inner.once(&reach, Bytes::from(call.to_string())).await.ok()
                });
            }
        }
        {
            let mut state = self.inner.state();
            self.inner.forget(&mut state, Kept::default());
        }
        self.inner.afresh(None);
        self.inner.tell();
    }

    /// Asks the engine. Blocks; call it from a plain thread.
    pub fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        let (inner, method) = (self.inner.clone(), method.to_owned());
        self.wait(async move { inner.call(method, params).await })?
    }

    /// The last answer to the same call, if one was kept.
    pub fn saved(&self, method: &str, params: Value) -> Option<Saved> {
        if !self.status().paired {
            return None;
        }
        let (mut saved, read) = self.inner.copies.get(method, &params)?;
        saved.current = heard::current(
            read.as_deref(),
            self.inner.state().heard.as_ref(),
            Scope::of(method, &params),
        );
        Some(saved)
    }

    /// The app came to the front or left it.
    pub fn foreground(&self, front: bool) {
        self.inner.afresh(Some(front));
    }

    /// The device moved to another network.
    pub fn network_changed(&self) {
        self.inner.afresh(None);
    }

    /// Adds a callback for when a change's answer was lost and it is being asked for again
    /// under the same number; once per change. A change that is only slow is not told of.
    pub fn on_checking(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.inner
            .checkers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::new(listener));
    }

    /// Adds a callback for changes to the status or to what the engine holds, told whose data
    /// changed; a change of status is told as everything.
    pub fn on_change(&self, listener: impl Fn(&Changes) + Send + Sync + 'static) {
        self.inner
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::new(listener));
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every method that changes something. A method is here or in `READS`, so that a new one
    /// cannot be sent as the wrong kind without anyone deciding.
    const CHANGES: [&str; 15] = [
        "module_set_enabled",
        "settings_set",
        "module_setting_set",
        "module_data_remove",
        "module_act",
        "undo",
        "device_pair_start",
        "device_pair_cancel",
        "device_remove",
        "browser_access_set",
        "ai_connection_save",
        "ai_connection_remove",
        "ai_connection_test",
        "ai_default_set",
        "ai_module_set",
    ];

    #[test]
    fn a_copy_is_judged_only_where_the_engine_numbered_it() {
        let judged = |read, said: Option<&str>| {
            let heard = said.map(|state| Heard::opened(state.into()));
            heard::current(read, heard.as_ref(), Scope::Any)
        };
        assert_eq!(judged(Some("a.1"), Some("a.1")), Some(true));
        assert_eq!(judged(Some("a.1"), Some("a.2")), Some(false));
        assert_eq!(judged(Some("a.1"), Some("b.1")), Some(false));
        assert_eq!(judged(Some("a.1"), None), Some(false));
        // An older engine says nothing of what it holds.
        assert_eq!(judged(None, None), None);
    }

    #[test]
    fn an_older_engines_events_are_still_changes() {
        let said: Changed = serde_json::from_slice(b"{}\n").unwrap_or_default();
        assert_eq!(said.state, None);
    }

    #[test]
    fn every_method_of_the_api_is_known_to_read_or_to_change() {
        for (method, ..) in talaria_core::api::METHODS {
            assert!(
                READS.contains(method) != CHANGES.contains(method),
                "{method} must be in exactly one of READS and CHANGES"
            );
        }
    }
}
