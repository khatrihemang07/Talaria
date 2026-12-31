//! The app listener's routes, over TLS with the caller's key known. An unknown key reaches only
//! `/hello` and `/pair`, and only while an Android code shows.

use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use http_body_util::{BodyExt, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::HeaderValue;
use hyper::{Method, Request, Response, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, Caller, DeviceKind, ErrorCode};
use tokio::sync::{mpsc, watch};

use super::reply::{self, Reply};
use super::serve::asked;
use super::showing::Try;
use super::{Inner, store};
use crate::net::identity::PublicKey;
use crate::net::wire::{CONTRACT_HEADER, Call, MOST_IN, STATE_HEADER};
use crate::net::{hex, random, unhex};
use crate::pair::exchange::{Exchange, Side};

/// A pairing message is small.
pub(crate) const MOST_PAIRING: usize = 4 * 1024;
const MOST_NAME: usize = 64;

/// What one connection holds.
pub(crate) struct Conn {
    key: PublicKey,
    /// An exchange waiting for the device's proof.
    pending: Mutex<Option<Pending>>,
}

struct Pending {
    serial: u64,
    exchange: Exchange,
    theirs: Vec<u8>,
}

impl Conn {
    pub(crate) fn new(key: PublicKey) -> Self {
        Self {
            key,
            pending: Mutex::new(None),
        }
    }
}

/// A try that has reached the proof. Unless settled, it counts as wrong: a message cut off or
/// garbled is a try too.
pub(crate) struct Attempt {
    inner: Arc<Inner>,
    serial: u64,
    settled: bool,
}

impl Attempt {
    pub(crate) fn new(inner: Arc<Inner>, serial: u64) -> Self {
        Self {
            inner,
            serial,
            settled: false,
        }
    }

    /// `Ok` if the try was right; otherwise what to answer.
    pub(crate) fn settle(mut self, right: bool) -> Result<(), AppError> {
        self.settled = true;
        match self.inner.settle(self.serial, right) {
            Try::Right => Ok(()),
            Try::Wrong(0) => Err(AppError::validation(
                "Three wrong tries, so that code no longer works. Choose New code on your Mac.",
            )),
            Try::Wrong(left) => {
                let tries = if left == 1 { "try" } else { "tries" };
                Err(AppError::validation(format!(
                    "That code is not right. {left} {tries} left."
                )))
            }
            Try::Gone => Err(gone()),
        }
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        if !self.settled {
            self.inner.settle(self.serial, false);
        }
    }
}

pub(crate) fn gone() -> AppError {
    AppError::validation("That code no longer works. Choose New code on your Mac.")
}

/// A device's name as it is stored: one short line.
pub(crate) fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MOST_NAME)
        .collect();
    match name.trim() {
        "" => "Unnamed device".into(),
        name => name.into(),
    }
}

/// The whole body, within the size and the time allowed.
pub(crate) async fn read(
    inner: &Inner,
    body: Incoming,
    most: usize,
) -> Result<Bytes, Response<Reply>> {
    let collected = Limited::new(body, most).collect();
    match tokio::time::timeout(inner.config.pace.request, collected).await {
        Ok(Ok(collected)) => Ok(collected.to_bytes()),
        Ok(Err(_)) => Err(reply::refused(StatusCode::PAYLOAD_TOO_LARGE)),
        Err(_) => Err(reply::refused(StatusCode::REQUEST_TIMEOUT)),
    }
}

enum Who {
    Paired { id: String, name: String },
    Removed,
    Stranger,
}

pub(crate) async fn handle(
    inner: Arc<Inner>,
    conn: Arc<Conn>,
    end: watch::Receiver<bool>,
    request: Request<Incoming>,
) -> Result<Response<Reply>, Infallible> {
    let key = conn.key;
    let response = route(inner.clone(), conn, end, request).await;
    // On this listener only a removed device is told it is not paired.
    if response.status() == StatusCode::UNAUTHORIZED {
        inner.told(&key);
    }
    Ok(response)
}

async fn route(
    inner: Arc<Inner>,
    conn: Arc<Conn>,
    end: watch::Receiver<bool>,
    request: Request<Incoming>,
) -> Response<Reply> {
    let (who, showing) = {
        let state = inner.state();
        let who = if let Some(device) = state.store.by_key(&conn.key) {
            Who::Paired {
                id: device.id.clone(),
                name: device.name.clone(),
            }
        } else if state.store.was_removed(&conn.key) {
            Who::Removed
        } else {
            Who::Stranger
        };
        (who, state.code.current_for(DeviceKind::Android).is_some())
    };
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    match (&method, path.as_str(), who) {
        (&Method::GET, "/hello", who) => match who {
            Who::Paired { .. } => reply::json(StatusCode::OK, &inner.hello()),
            _ if showing => reply::json(StatusCode::OK, &inner.hello()),
            Who::Removed => reply::removed(),
            Who::Stranger => reply::refused(StatusCode::FORBIDDEN),
        },
        (&Method::POST, "/pair", _) => pair(inner, &conn, request.into_body()).await,
        (&Method::POST, "/call", Who::Paired { id, name }) => {
            call(inner, id, name, request.into_body()).await
        }
        (&Method::GET, "/changes", Who::Paired { id, .. }) => changes(inner, id, end),
        (_, _, Who::Removed) => reply::removed(),
        (_, _, Who::Paired { .. }) => reply::refused(StatusCode::NOT_FOUND),
        (_, _, Who::Stranger) => reply::refused(StatusCode::FORBIDDEN),
    }
}

#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "lowercase")]
enum Step {
    Start {
        by: By,
        sandbox: bool,
        spake: String,
    },
    Finish {
        proof: String,
        name: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum By {
    Qr,
    Code,
}

async fn pair(inner: Arc<Inner>, conn: &Conn, body: Incoming) -> Response<Reply> {
    let pending = conn
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    // With an exchange under way this request is its proof, whatever it turns out to hold.
    let pending = pending.map(|p| (Attempt::new(inner.clone(), p.serial), p));
    let body = match read(&inner, body, MOST_PAIRING).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let step = serde_json::from_slice::<Step>(&body);
    let answer = match (pending, step) {
        (Some((attempt, p)), Ok(Step::Finish { proof, name })) => {
            finish(&inner, conn, attempt, p, &proof, &name).await
        }
        (Some((attempt, _)), _) => attempt.settle(false).map(|()| Value::Null).and(Err(gone())),
        (None, Ok(Step::Start { by, sandbox, spake })) => start(&inner, conn, &by, sandbox, &spake),
        (None, _) => Err(gone()),
    };
    match answer {
        Ok(value) => reply::json(StatusCode::OK, &value),
        Err(e) => reply::error(&e),
    }
}

fn start(
    inner: &Inner,
    conn: &Conn,
    by: &By,
    sandbox: bool,
    spake: &str,
) -> Result<Value, AppError> {
    if sandbox != inner.config.sandbox {
        return Err(AppError::validation(if inner.config.sandbox {
            "That is Talaria Sandbox, and this is your real Talaria. They cannot be paired."
        } else {
            "That is your real Talaria, and this is the Sandbox. They cannot be paired."
        }));
    }
    let (serial, password) = {
        let state = inner.state();
        let showing = state
            .code
            .current_for(DeviceKind::Android)
            .ok_or_else(gone)?;
        let password = match by {
            By::Qr => showing.secret.clone(),
            By::Code => showing.digits.clone(),
        };
        (showing.serial, password)
    };
    let theirs = unhex(spake).ok_or_else(gone)?;
    let exchange = Exchange::start(Side::Engine, &password);
    let mine = hex(exchange.message());
    *conn.pending.lock().unwrap_or_else(PoisonError::into_inner) = Some(Pending {
        serial,
        exchange,
        theirs,
    });
    Ok(json!({ "spake": mine }))
}

async fn finish(
    inner: &Arc<Inner>,
    conn: &Conn,
    attempt: Attempt,
    pending: Pending,
    proof: &str,
    name: &str,
) -> Result<Value, AppError> {
    let shared = pending
        .exchange
        .finish(&pending.theirs, &conn.key, &inner.identity.public_key());
    let right = shared.as_ref().zip(unhex(proof));
    let right = right.is_some_and(|(shared, proof)| shared.check(Side::Companion, &proof));
    attempt.settle(right)?;
    let shared = shared.ok_or_else(gone)?;
    let id = random::<16>().ok_or_else(gone)?;
    let device = store::Device {
        id: hex(&id),
        name: clean_name(name),
        kind: DeviceKind::Android,
        key: Some(conn.key.to_hex()),
        token: None,
        last_seen: None,
        seen_at: 0,
    };
    let paired_id = device.id.clone();
    let inner = inner.clone();
    let stored = tokio::task::spawn_blocking(move || inner.add(device).map(|()| inner.hello()));
    let hello = stored.await.map_err(failed)??;
    Ok(json!({
        "proof": hex(&shared.proof(Side::Engine)),
        "id": paired_id,
        "name": hello.name,
        "addresses": hello.addresses,
    }))
}

fn failed(cause: impl std::fmt::Display) -> AppError {
    AppError {
        details: Some(cause.to_string()),
        ..AppError::new(ErrorCode::Internal, "Talaria could not do that.")
    }
}

/// A change under way, listed until it has finished.
struct Running {
    inner: Arc<Inner>,
    change: (String, String),
}

impl Running {
    /// `None` if the same change is under way already.
    fn begin(inner: &Arc<Inner>, device: &str, request: &str) -> Option<Self> {
        let change = (device.to_owned(), request.to_owned());
        let new = inner
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(change.clone());
        new.then(|| Self {
            inner: inner.clone(),
            change,
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.inner
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.change);
    }
}

/// Runs one call for the paired device `id`.
pub(crate) async fn call(
    inner: Arc<Inner>,
    id: String,
    name: String,
    body: Incoming,
) -> Response<Reply> {
    let body = match read(&inner, body, MOST_IN).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let understood = |c: &Call| {
        c.request.as_ref().is_none_or(|r| {
            !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_hexdigit())
        })
    };
    let Some(call) = serde_json::from_slice::<Call>(&body)
        .ok()
        .filter(understood)
    else {
        return reply::error(&AppError::validation("The request was not understood."));
    };
    inner.seen(&id);
    let running = match &call.request {
        Some(request) => match Running::begin(&inner, &id, request) {
            Some(running) => Some(running),
            // Asked again while it runs: say so, and be asked later.
            None => return reply::json(StatusCode::ACCEPTED, &json!({})),
        },
        None => None,
    };
    let caller = Caller {
        device_id: Some(id.clone()),
        device: name,
        request: call.request,
    };
    let contract = match call.params["module"].as_str() {
        Some(module) if call.method == "module_query" => inner.contracts.get(module),
        _ => Some(&inner.contract),
    }
    .cloned();
    // Read before the answer is made: what it holds is at least this new.
    let state = inner.data_state();
    let run = inner.clone();
    // On a thread of its own, so it finishes even if the connection is lost.
    let result = tokio::task::spawn_blocking(move || {
        let _running = running;
        run.dispatch(&caller, &call.method, call.params)
    })
    .await;
    if inner.state().store.get(&id).is_none() {
        return reply::removed();
    }
    match result.map_err(failed).and_then(|r| r) {
        Ok(value) => {
            let mut response = reply::json(StatusCode::OK, &value);
            if let Some(contract) = contract.and_then(|c| HeaderValue::from_str(&c).ok()) {
                response.headers_mut().insert(CONTRACT_HEADER, contract);
            }
            name_state(&mut response, &state);
            response
        }
        Err(e) => reply::error(&e),
    }
}

fn name_state(response: &mut Response<Reply>, state: &str) {
    if let Ok(state) = HeaderValue::from_str(state) {
        response.headers_mut().insert(STATE_HEADER, state);
    }
}

/// `modules` names what alone changed; without it, anything may have.
fn changed(state: &str, modules: Option<Vec<String>>) -> Bytes {
    let mut data = json!({ "state": state });
    if let Some(modules) = modules {
        data["modules"] = json!(modules);
    }
    format!("event: changed\ndata: {data}\n\n").into()
}

/// What one change stream has said so far.
struct Said {
    count: u64,
    tells: u64,
}

impl Said {
    fn now(inner: &Inner) -> Self {
        Self {
            tells: inner.tells.load(Ordering::SeqCst),
            count: inner.changes().count(),
        }
    }

    /// The event for what has happened since, if anything has.
    fn next(&mut self, inner: &Inner) -> Option<Bytes> {
        let tells = inner.tells.load(Ordering::SeqCst);
        let (count, since) = {
            let log = inner.changes();
            (log.count(), log.since(self.count))
        };
        if (count, tells) == (self.count, self.tells) {
            return None;
        }
        // What the streams are told besides is in no list of modules.
        let modules = since
            .modules()
            .filter(|_| tells == self.tells && count != self.count);
        *self = Self { count, tells };
        Some(changed(&inner.state_at(count), modules))
    }
}

const REMOVED: &[u8] = b"event: removed\ndata: {}\n\n";
const ALIVE: &[u8] = b": alive\n\n";

/// Counts an open stream for as long as it lives.
struct Open {
    inner: Arc<Inner>,
    id: String,
}

impl Drop for Open {
    fn drop(&mut self) {
        {
            let mut state = self.inner.state();
            if let Some(count) = state.open.get_mut(&self.id) {
                *count -= 1;
                if *count == 0 {
                    state.open.remove(&self.id);
                }
            }
        }
        self.inner.tell();
    }
}

/// The change stream of the paired device `id`.
pub(crate) fn changes(
    inner: Arc<Inner>,
    id: String,
    mut end: watch::Receiver<bool>,
) -> Response<Reply> {
    *inner.state().open.entry(id.clone()).or_default() += 1;
    let open = Open {
        inner: inner.clone(),
        id: id.clone(),
    };
    inner.seen(&id);
    inner.tell();
    let mut signal = inner.signal.subscribe();
    let mut revoked = inner.revoked.subscribe();
    let mut stopping = inner.stopping.subscribe();
    // Read once subscribed, so that no change falls between.
    let mut said = Said::now(&inner);
    let state = inner.state_at(said.count);
    let (out, events) = mpsc::channel::<Bytes>(8);
    tokio::spawn(async move {
        let _open = open;
        let mut event = Bytes::from_static(ALIVE);
        loop {
            if inner.state().store.get(&id).is_none() {
                event = Bytes::from_static(REMOVED);
            }
            let last = event == REMOVED;
            // A reader that has stopped reading is let go.
            let sent = out.send_timeout(event, inner.config.pace.silence);
            if sent.await.is_err() || last {
                return;
            }
            event = tokio::select! {
                Ok(()) = signal.changed() => said
                    .next(&inner)
                    .unwrap_or_else(|| Bytes::from_static(ALIVE)),
                Ok(()) = revoked.changed() => Bytes::from_static(ALIVE),
                () = tokio::time::sleep(inner.config.pace.heartbeat) => {
                    inner.seen(&id);
                    Bytes::from_static(ALIVE)
                }
                () = out.closed() => return,
                () = asked(&mut end) => return,
                () = asked(&mut stopping) => return,
            };
        }
    });
    let mut response = reply::stream(events);
    name_state(&mut response, &state);
    response
}
