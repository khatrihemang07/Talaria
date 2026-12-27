//! What the host provides so the engine can reach AI. Core itself starts no process and opens no
//! connection; `talaria-ai` does.

use std::collections::BTreeMap;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::types::{AiFound, AiTarget};
use crate::{AppError, ErrorCode, ItemRef};

/// What the AI may do besides answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAccess {
    /// Nothing: no commands, no files, no web. For text written by someone else.
    Answer,
    /// Everything the user can do on the engine.
    Full,
}

/// What a run with [`AiAccess::Full`] is held to. Only a tool that can enforce it is used for
/// such a request: Claude. It then also leaves the user's own instructions, hooks and plugins
/// unloaded. The blocked commands stop mistakes, not a determined attacker (docs/adr/0007).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiBounds {
    /// The only tools it has, by the tool's own names for them, such as `Bash`.
    pub tools: Vec<String>,
    /// Commands and reads it is refused, as permission rules, such as `Bash(sudo:*)`.
    pub blocked: Vec<String>,
}

/// One thing a module uses AI for, such as writing replies. Its id is permanent: records keep it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiPurpose {
    /// Stable id, such as `reply`.
    pub id: &'static str,
    /// For the user, such as "Replies".
    pub label: &'static str,
    /// Light work, such as sorting: asked of the connection's model for that, so that much of it
    /// costs little.
    pub light: bool,
}

/// Who wanted the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiTrigger {
    /// The user asked.
    #[default]
    User,
    /// The module decided by itself.
    Module,
}

/// What became of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiFate {
    /// Used as it was.
    Used,
    /// Used after the user changed about this share of it, in percent.
    Edited(u8),
    /// Not used.
    Dropped,
}

/// Hears the text of a tool's answer as it arrives: its words, not its thinking or what it runs.
/// With [`AiListener::with_usage`] also what the run has used so far. A tool that does not stream
/// calls it never, or at the end. It is called on a thread of its own, so a slow or faulty one
/// does not harm the run.
#[derive(Clone)]
pub struct AiListener {
    words: Arc<dyn Fn(&str) + Send + Sync>,
    usage: Option<HearUsage>,
}

type HearUsage = Arc<dyn Fn(&AiUsage) + Send + Sync>;

impl AiListener {
    /// A listener that hears with `hear`.
    pub fn new(hear: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Self {
            words: Arc::new(hear),
            usage: None,
        }
    }

    /// Also hears the running total: each time the whole run so far, not what was added. The
    /// last one heard is the bill, where the tool gave one.
    #[must_use]
    pub fn with_usage(mut self, hear: impl Fn(&AiUsage) + Send + Sync + 'static) -> Self {
        self.usage = Some(Arc::new(hear));
        self
    }

    /// Hands it some words. A panic in it stays there.
    pub fn hear(&self, words: &str) {
        // Nothing of the run is left half done by a listener that fails.
        let _ = catch_unwind(AssertUnwindSafe(|| (self.words)(words)));
    }

    /// Hands it the running total. A panic in it stays there.
    pub fn hear_usage(&self, usage: &AiUsage) {
        if let Some(hear) = &self.usage {
            let _ = catch_unwind(AssertUnwindSafe(|| hear(usage)));
        }
    }
}

impl fmt::Debug for AiListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AiListener")
    }
}

/// Something to ask AI.
#[derive(Debug, Clone)]
pub struct AiRequest {
    /// What the AI may do.
    pub access: AiAccess,
    /// The id of one of the module's purposes.
    pub purpose: &'static str,
    /// Ties together several requests that make one piece of work, such as one application.
    pub job: Option<String>,
    /// Which try this is, from 1.
    pub attempt: u32,
    /// Who wanted it.
    pub trigger: AiTrigger,
    /// The item it is about.
    pub item: Option<ItemRef>,
    /// Raised when the module's wording of the request changes.
    pub prompt_version: u32,
    /// Numbers worth comparing later, such as how many mails were included. Never text.
    pub facts: BTreeMap<&'static str, f64>,
    /// What the AI is and how it should answer.
    pub instructions: String,
    /// The question, with whatever it is about.
    pub prompt: String,
    /// A JSON schema the answer must follow. The answer then has a `value`.
    pub schema: Option<Value>,
    /// The folder a command-line tool works in; the module's own when absent. Only with
    /// [`AiAccess::Full`]: to only answer, a tool gets an empty folder of its own.
    pub folder: Option<PathBuf>,
    /// How long it may take.
    pub time_limit: Duration,
    /// What it is held to. Only with [`AiAccess::Full`].
    pub bounds: Option<AiBounds>,
    /// Who hears its words as they arrive. They are no part of any record.
    pub listener: Option<AiListener>,
}

impl AiRequest {
    /// A request for text, with the usual ten minutes.
    pub fn new(
        access: AiAccess,
        purpose: &'static str,
        instructions: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Self {
        Self {
            access,
            purpose,
            job: None,
            attempt: 1,
            trigger: AiTrigger::User,
            item: None,
            prompt_version: 1,
            facts: BTreeMap::new(),
            instructions: instructions.into(),
            prompt: prompt.into(),
            schema: None,
            folder: None,
            time_limit: Duration::from_mins(10),
            bounds: None,
            listener: None,
        }
    }
}

/// What came back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AiAnswer {
    /// The final text.
    pub text: String,
    /// The answer as JSON, when a schema was given.
    pub value: Option<Value>,
    /// What it used, where that is reported.
    pub usage: Option<AiUsage>,
    /// The number of its record, for [`crate::Ai::fate`]. Set by the engine.
    pub record: Option<i64>,
}

/// Tokens and cost of one answer. Each is absent when the service did not say, never zero.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AiUsage {
    /// All tokens read, cached ones included.
    pub input_tokens: Option<u64>,
    /// Tokens read at the full price: neither read from nor written to a cache.
    pub fresh_input_tokens: Option<u64>,
    /// Tokens read from a cache.
    pub cache_read_tokens: Option<u64>,
    /// Tokens written to a cache.
    pub cache_write_tokens: Option<u64>,
    /// All tokens written, reasoning included.
    pub output_tokens: Option<u64>,
    /// How many of those were reasoning.
    pub reasoning_tokens: Option<u64>,
    /// Dollars.
    pub usd: Option<f64>,
    /// `usd` was worked out from the tokens and a price list: the service did not say it.
    pub estimated: bool,
    /// The service's own numbers as it gave them. Only numbers and short codes of it are kept.
    pub raw: Option<Value>,
}

/// What a run said about itself besides its answer, for the record. Also filled when it failed.
#[derive(Debug, Clone, Default)]
pub struct AiReport {
    /// The kind of failure, as a short code such as `usage_limit`.
    pub failure: Option<&'static str>,
    /// A tool's exit code, or an endpoint's HTTP status, when it failed.
    pub code: Option<i32>,
    /// The tool's version.
    pub version: Option<String>,
    /// The model that answered.
    pub model: Option<String>,
    /// What it used.
    pub usage: Option<AiUsage>,
    /// When the first of the answer arrived.
    pub first_output: Option<SystemTime>,
}

/// Asks a run to stop. Clones share one flag.
#[derive(Debug, Clone, Default)]
pub struct AiStop(Arc<AtomicBool>);

impl AiStop {
    /// Stops it.
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether it was asked to stop.
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Reaches AI, and keeps the keys. Called from several threads, never with an engine lock held.
/// Every error's `message` is for the user; neither it nor `details` holds a key, a token, the
/// prompt or text copied from the service.
pub trait AiRunner: Send + Sync {
    /// Whether command-line tools can run here.
    fn tools(&self) -> bool;

    /// The tools installed here. May take a few seconds.
    fn found(&self) -> Vec<AiFound>;

    /// Checks a target as typed and returns it tidied, or says what is wrong with it.
    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError>;

    /// The models an endpoint offers. `key` is what was typed.
    fn models(&self, address: &str, key: Option<&str>) -> Result<Vec<String>, AppError>;

    /// Whether a key is saved for a connection.
    fn has_key(&self, connection: &str) -> bool;

    /// Reads a connection's saved key.
    fn key(&self, connection: &str) -> Result<Option<String>, AppError>;

    /// Saves a connection's key, or removes it.
    fn set_key(&self, connection: &str, key: Option<&str>) -> Result<(), AppError>;

    /// Asks and waits for the whole answer. `connection` is the id its key is saved under.
    /// With [`AiAccess::Full`], `request.folder` is set and exists; with [`AiAccess::Answer`] it is
    /// absent, and a tool that cannot be held to answering is refused with `Prerequisite`, as is
    /// one that cannot be held to `request.bounds`. Returns soon after `stop` is asked for or the
    /// time limit passes, leaving nothing running.
    fn run(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError>;

    /// As [`Self::run`], also filling `report`. The engine calls this one.
    fn run_reporting(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
        report: &mut AiReport,
    ) -> Result<AiAnswer, AppError> {
        let _ = report;
        self.run(connection, target, request, stop)
    }
}

/// What a host that offers no AI provides.
pub(crate) struct NoAi;

impl NoAi {
    fn none() -> AppError {
        AppError::new(ErrorCode::Prerequisite, "This app cannot use AI.")
    }
}

impl AiRunner for NoAi {
    fn tools(&self) -> bool {
        false
    }

    fn found(&self) -> Vec<AiFound> {
        Vec::new()
    }

    fn check(&self, _target: &AiTarget) -> Result<AiTarget, AppError> {
        Err(Self::none())
    }

    fn models(&self, _address: &str, _key: Option<&str>) -> Result<Vec<String>, AppError> {
        Err(Self::none())
    }

    fn has_key(&self, _connection: &str) -> bool {
        false
    }

    fn key(&self, _connection: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    fn set_key(&self, _connection: &str, key: Option<&str>) -> Result<(), AppError> {
        key.map_or(Ok(()), |_| Err(Self::none()))
    }

    fn run(
        &self,
        _connection: &str,
        _target: &AiTarget,
        _request: &AiRequest,
        _stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        Err(Self::none())
    }
}
