//! `OpenAI`-compatible endpoints: `POST /chat/completions`, not streamed, and `GET /models`.
//!
//! HTTPS is `ureq` on rustls with the Mozilla roots built in, so it works the same on macOS and
//! Android. A certificate authority installed only on the device is therefore not trusted.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiReport, AiRequest, AiStop, AiUsage, AppError};
use ureq::Agent;
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::time::Duration as Wait;
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport,
};

use crate::error::Failure;
use crate::transcript;
use crate::{Config, address};

const WHO: &str = "The endpoint";
/// The largest reply read.
const REPLY_LIMIT: u64 = 16 * 1024 * 1024;
const CONNECT_LIMIT: Duration = Duration::from_secs(10);
/// Within the ten seconds a paired device waits for an answer.
const MODELS_LIMIT: Duration = Duration::from_secs(8);
/// How often a waiting request looks whether it was told to stop.
const TICK: Duration = Duration::from_millis(50);

fn fail(failure: Failure, status: Option<u16>) -> AppError {
    failure.error(WHO, "", status.map(|status| format!("HTTP {status}")))
}

/// Ends the connection's waiting when its request is given up, which closes the connection.
#[derive(Debug)]
struct Cancel(Arc<AtomicBool>);

#[derive(Debug)]
struct Cancellable<T> {
    inner: T,
    cancel: Arc<AtomicBool>,
}

impl<In: Transport> Connector<In> for Cancel {
    type Out = Cancellable<In>;

    fn connect(
        &self,
        _: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        Ok(chained.map(|inner| Cancellable {
            inner,
            cancel: self.0.clone(),
        }))
    }
}

impl<T: Transport> Transport for Cancellable<T> {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.inner.buffers()
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        self.inner.transmit_output(amount, timeout)
    }

    /// Waits in short slices.
    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        let began = Instant::now();
        loop {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(ureq::Error::Io(io::Error::other("given up")));
            }
            let left = (*timeout.after).saturating_sub(began.elapsed());
            if left.is_zero() {
                return Err(ureq::Error::Timeout(timeout.reason));
            }
            let slice = NextTimeout {
                after: Wait::Exact(left.min(TICK)),
                reason: timeout.reason,
            };
            match self.inner.await_input(slice) {
                Err(ureq::Error::Timeout(_)) => {}
                other => return other,
            }
        }
    }

    fn is_open(&mut self) -> bool {
        self.inner.is_open()
    }

    fn is_tls(&self) -> bool {
        self.inner.is_tls()
    }
}

struct Reply {
    status: u16,
    body: String,
}

/// One request. `body` makes it a POST.
struct Outgoing {
    url: String,
    key: Option<String>,
    body: Option<String>,
}

impl Outgoing {
    fn now(
        self,
        trust: Option<&[u8]>,
        limit: Duration,
        cancel: Arc<AtomicBool>,
    ) -> Result<Reply, Failure> {
        let roots = trust.map_or(RootCerts::WebPki, |der| {
            RootCerts::new_with_certs(&[Certificate::from_der(der).to_owned()])
        });
        let mut config = Agent::config_builder()
            .http_status_as_error(false)
            // Never followed, so a key is never sent on to another server.
            .max_redirects(0)
            .timeout_global(Some(limit))
            .timeout_connect(Some(limit.min(CONNECT_LIMIT)))
            .tls_config(TlsConfig::builder().root_certs(roots).build());
        // A proxy would see a plain request, key and all; and has no business with a local one.
        let direct = ureq::http::Uri::try_from(&self.url).is_ok_and(|uri| {
            uri.scheme_str() == Some("http") || uri.host().is_some_and(address::is_local)
        });
        if direct {
            config = config.proxy(None);
        }
        let agent = Agent::with_parts(
            config.build(),
            DefaultConnector::new().chain(Cancel(cancel)),
            DefaultResolver::default(),
        );
        let authorization = self.key.map(|key| format!("Bearer {key}"));
        let response = if let Some(body) = self.body {
            let mut request = agent
                .post(&self.url)
                .header("Content-Type", "application/json");
            if let Some(value) = &authorization {
                request = request.header("Authorization", value);
            }
            request.send(body)
        } else {
            let mut request = agent.get(&self.url);
            if let Some(value) = &authorization {
                request = request.header("Authorization", value);
            }
            request.call()
        };
        let response = response.map_err(|e| transport_failure(&e))?;
        let status = response.status().as_u16();
        let body = response
            .into_body()
            .with_config()
            .limit(REPLY_LIMIT)
            .read_to_string()
            .map_err(|e| match e {
                ureq::Error::Timeout(_) => Failure::TimedOut,
                _ => Failure::Unreadable,
            })?;
        Ok(Reply { status, body })
    }

    /// Sends it on another thread, so that stopping and the time limit are answered at once.
    fn wait(self, config: &Config, deadline: Instant, stop: &AiStop) -> Result<Reply, Failure> {
        if stop.stopped() {
            return Err(Failure::Stopped);
        }
        let limit = deadline.saturating_duration_since(Instant::now());
        if limit.is_zero() {
            return Err(Failure::TimedOut);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (answer, waiting) = mpsc::channel();
        let (theirs, trust) = (cancel.clone(), config.trust.clone());
        thread::spawn(move || answer.send(self.now(trust.as_deref(), limit, theirs)));
        let failure = loop {
            match waiting.recv_timeout(TICK) {
                Ok(reply) => return reply,
                Err(RecvTimeoutError::Disconnected) => break Failure::Unreachable,
                Err(RecvTimeoutError::Timeout) if stop.stopped() => break Failure::Stopped,
                Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                    break Failure::TimedOut;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        };
        cancel.store(true, Ordering::SeqCst);
        Err(failure)
    }
}

fn transport_failure(error: &ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::TimedOut,
        ureq::Error::Protocol(_) | ureq::Error::LargeResponseHeader(..) => Failure::Unreadable,
        _ => Failure::Unreachable,
    }
}

/// What a status that is not success means. The body is read for its wording only.
fn refusal(reply: &Reply, has_key: bool, asking: bool) -> Failure {
    let named = Failure::from_words(&reply.body);
    match reply.status {
        300..=399 => Failure::Redirected,
        401 | 403 if has_key => Failure::KeyRefused,
        401 | 403 => Failure::KeyMissing,
        402 | 429 => Failure::UsageLimit,
        404 if asking && reply.body.to_ascii_lowercase().contains("model") => Failure::UnknownModel,
        404 => Failure::NothingThere,
        408 | 504 => Failure::TimedOut,
        413 => Failure::TooLong,
        400 | 422 => named
            .filter(|f| matches!(f, Failure::TooLong | Failure::UnknownModel))
            .unwrap_or(Failure::Rejected),
        500..=599 => Failure::ServiceProblem,
        _ => Failure::Rejected,
    }
}

fn successful(
    reply: Reply,
    has_key: bool,
    asking: bool,
) -> Result<(u16, Value), (Failure, Option<u16>)> {
    let status = reply.status;
    if !(200..300).contains(&status) {
        return Err((refusal(&reply, has_key, asking), Some(status)));
    }
    let value =
        serde_json::from_str(&reply.body).map_err(|_| (Failure::Unreadable, Some(status)))?;
    Ok((status, value))
}

pub(crate) fn models(
    config: &Config,
    address: &str,
    key: Option<&str>,
) -> Result<Vec<String>, AppError> {
    let reply = Outgoing {
        url: format!("{address}/models"),
        key: key.map(str::to_owned),
        body: None,
    }
    .wait(config, Instant::now() + MODELS_LIMIT, &AiStop::default())
    .map_err(|failure| fail(failure, None))?;
    let (status, list) = successful(reply, key.is_some(), false)
        .map_err(|(failure, status)| fail(failure, status))?;
    let models = list["data"]
        .as_array()
        .ok_or_else(|| fail(Failure::Unreadable, Some(status)))?;
    Ok(models
        .iter()
        .filter_map(|model| model["id"].as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect())
}

fn body(model: &str, request: &AiRequest, with_format: bool) -> Value {
    let mut system = request.instructions.trim().to_owned();
    // Said in words only when the server cannot be given the schema.
    if let Some(schema) = request.schema.as_ref().filter(|_| !with_format) {
        let words = transcript::ask_for_json(schema);
        system = [system.as_str(), &words].join("\n\n").trim().into();
    }
    let mut messages = Vec::new();
    if !system.is_empty() {
        messages.push(json!({"role": "system", "content": system}));
    }
    messages.push(json!({"role": "user", "content": request.prompt}));
    let mut body = json!({"model": model, "messages": messages, "stream": false});
    if let Some(schema) = request.schema.as_ref().filter(|_| with_format) {
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": {"name": "answer", "schema": schema},
        });
    }
    body
}

/// Why there is no answer, and the status if the server gave one.
type Unanswered = (Failure, Option<u16>);

pub(crate) fn ask(
    config: &Config,
    address: &str,
    model: &str,
    key: Option<&str>,
    request: &AiRequest,
    stop: &AiStop,
    report: &mut AiReport,
) -> Result<AiAnswer, AppError> {
    asked(config, address, model, key, request, stop, report).map_err(|(failure, status)| {
        report.failure = Some(failure.kind());
        report.code = status.map(i32::from);
        fail(failure, status)
    })
}

fn asked(
    config: &Config,
    address: &str,
    model: &str,
    key: Option<&str>,
    request: &AiRequest,
    stop: &AiStop,
    report: &mut AiReport,
) -> Result<AiAnswer, Unanswered> {
    let deadline = Instant::now() + request.time_limit;
    let post = |with_format| {
        Outgoing {
            url: format!("{address}/chat/completions"),
            key: key.map(str::to_owned),
            body: Some(body(model, request, with_format).to_string()),
        }
        .wait(config, deadline, stop)
        .map_err(|failure| (failure, None))
    };
    let mut reply = post(true)?;
    let words = reply.body.to_ascii_lowercase();
    if request.schema.is_some()
        && matches!(reply.status, 400 | 422)
        && (words.contains("response_format") || words.contains("json_schema"))
    {
        reply = post(false)?;
    }
    let (status, reply) = successful(reply, key.is_some(), true)?;
    report.model = reply["model"].as_str().map(str::to_owned);
    report.usage = usage(&reply["usage"]);
    let unreadable = || (Failure::Unreadable, Some(status));
    let choice = &reply["choices"][0];
    let text = choice["message"]["content"].as_str().unwrap_or_default();
    if text.trim().is_empty() {
        return Err(if choice["finish_reason"] == "length" {
            (Failure::TooLong, Some(status))
        } else {
            unreadable()
        });
    }
    let value = match request.schema {
        Some(_) => Some(transcript::json(text).ok_or_else(unreadable)?),
        None => None,
    };
    Ok(AiAnswer {
        record: None,
        text: text.to_owned(),
        value,
        usage: report.usage.clone(),
    })
}

/// The usual fields, where the server gives them.
fn usage(usage: &Value) -> Option<AiUsage> {
    let details = &usage["prompt_tokens_details"];
    usage.is_object().then(|| AiUsage {
        output_tokens: usage["completion_tokens"].as_u64(),
        reasoning_tokens: usage["completion_tokens_details"]["reasoning_tokens"].as_u64(),
        raw: Some(usage.clone()),
        ..transcript::usage_of_a_total(
            usage["prompt_tokens"].as_u64(),
            details["cached_tokens"].as_u64(),
            details["cache_write_tokens"].as_u64(),
        )
    })
}
