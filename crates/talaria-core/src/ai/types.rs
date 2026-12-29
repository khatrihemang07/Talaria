//! The shapes of AI connections that cross the API. A key or a token is never in any of them on
//! the way out: every paired device sees every answer.

use serde::{Deserialize, Serialize};
use specta::Type;

/// A command-line tool Talaria knows how to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AiTool {
    /// Claude Code, `claude`.
    Claude,
    /// Codex, `codex`.
    Codex,
    /// Command Code, `cmd`.
    CommandCode,
}

/// How a connection reaches AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiTarget {
    /// An OpenAI-compatible endpoint.
    Endpoint {
        /// Address up to and including the version path, such as `https://example.com/v1`.
        address: String,
        /// The model to ask.
        model: String,
    },
    /// A command-line tool on the engine.
    Tool {
        /// Which one.
        tool: AiTool,
        /// The model to ask; the tool's own choice when absent.
        model: Option<String>,
        /// Claude only: the file holding the token of a different account. Only its path is kept.
        token_file: Option<String>,
    },
}

/// How a connection did when last tried since Talaria opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AiStatus {
    /// Not tried yet.
    Untested,
    /// A test is running.
    Testing,
    /// It answered.
    Working,
    /// It did not.
    Failed {
        /// Why, for the user.
        reason: String,
    },
}

/// A connection as listed in Settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiConnection {
    /// Stable id.
    pub id: String,
    /// The name the user gave it.
    pub name: String,
    /// How it reaches AI.
    pub target: AiTarget,
    /// Whether an API key is saved for it.
    pub has_key: bool,
    /// How it did when last tried.
    pub status: AiStatus,
    /// Whether modules use it unless told otherwise.
    pub is_default: bool,
    /// The model the user named for light work; see [`crate::AiPurpose::light`].
    #[specta(optional)]
    pub light_model: Option<String>,
}

/// What a module uses.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(tag = "use", rename_all = "snake_case")]
pub enum AiChoice {
    /// The default connection.
    #[default]
    Default,
    /// No AI.
    Off,
    /// One connection.
    Connection {
        /// Its id.
        id: String,
    },
}

/// One module's choice.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiModuleChoice {
    /// The module's id.
    pub module: String,
    /// What it uses.
    pub choice: AiChoice,
}

/// Everything the AI page shows.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiView {
    /// Whether this engine can run command-line tools. A phone cannot.
    pub tools: bool,
    /// Connections, in the order they were added.
    pub connections: Vec<AiConnection>,
    /// Every module's choice, in registry order.
    pub modules: Vec<AiModuleChoice>,
}

/// A command-line tool found on the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiFound {
    /// Which one.
    pub tool: AiTool,
    /// Whether it is signed in; absent when it could not say.
    pub signed_in: Option<bool>,
}

/// A connection being added or edited.
#[derive(Clone, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct AiDraft {
    /// The one being edited; absent when adding.
    pub id: Option<String>,
    /// Its name.
    pub name: String,
    /// How it reaches AI.
    pub target: AiTarget,
    /// Endpoint only. Absent keeps the saved key, empty removes it. Required again, even if empty,
    /// when the address of a connection with a saved key changes.
    pub key: Option<String>,
    /// The model for light work. Absent keeps the saved one, empty removes it.
    #[specta(optional)]
    #[serde(default)]
    pub light_model: Option<String>,
}

/// What a set of requests came to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTotals {
    /// How many were made.
    pub requests: u32,
    /// How many ended without an answer, not counting those that were stopped.
    pub failed: u32,
    /// Tokens read, cached ones included; absent when none of them said.
    pub tokens_in: Option<f64>,
    /// Tokens written; absent when none of them said.
    pub tokens_out: Option<f64>,
    /// Of the tokens read, those at the full price; absent when none of them said, as below.
    pub fresh: Option<f64>,
    /// Of the tokens read, those from a cache.
    pub cache_read: Option<f64>,
    /// Of the tokens read, those written to a cache.
    pub cache_written: Option<f64>,
    /// Of the tokens written, those of thinking.
    pub thinking: Option<f64>,
    /// Dollars, reported or worked out by Talaria; absent when none is known.
    pub usd: Option<f64>,
    /// How much of `usd` Talaria worked out.
    pub usd_worked_out: f64,
    /// How many have a cost, reported or worked out.
    pub priced: u32,
    /// How many that ended have no cost, neither reported nor worked out.
    pub no_cost: u32,
}

/// What one module used AI for.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiUsageRow {
    /// The module's id; absent for Talaria's own connection tests.
    pub module: Option<String>,
    /// Its name.
    pub name: String,
    /// The purpose's id.
    pub purpose: String,
    /// What it is called.
    pub label: String,
    /// What it came to.
    pub total: AiTotals,
    /// How long an answer typically took.
    pub median_seconds: Option<f64>,
}

/// What `ai_usage` answers.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiUsageView {
    /// Everything in the period.
    pub total: AiTotals,
    /// One per module and purpose: modules in the order shown, Talaria's own last.
    pub rows: Vec<AiUsageRow>,
    /// One per model that answered, or else was asked for, dearest first.
    pub models: Vec<AiUsageGroup>,
    /// One per connection, by its latest name, dearest first.
    pub connections: Vec<AiUsageGroup>,
    /// One per day and module that has any, oldest first, then modules in the order shown.
    pub days: Vec<AiUsageDay>,
    /// Models that used tokens and have no known price, by name.
    pub unpriced: Vec<String>,
}

/// What one model or connection was used for.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiUsageGroup {
    /// Its name; absent for a model nobody named.
    pub name: Option<String>,
    /// What it came to.
    pub total: AiTotals,
}

/// What one module used AI for on one day.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiUsageDay {
    /// The engine's local date, `2026-12-26`.
    pub date: String,
    /// The module's id; absent for Talaria's own connection tests.
    pub module: Option<String>,
    /// Its name.
    pub name: String,
    /// What it came to.
    pub total: AiTotals,
}

/// One request, as listed.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AiRequestRow {
    /// Its number.
    pub id: u32,
    /// The engine's local date and time it was asked.
    pub at: String,
    /// The module's name.
    pub name: String,
    /// What it was for.
    pub label: String,
    /// The connection's name then.
    pub connection: String,
    /// The model that answered, or else the one asked for.
    pub model: Option<String>,
    /// `running`, `done`, `stopped`, `interrupted`, or a kind of failure.
    pub outcome: String,
    /// Tokens read.
    pub tokens_in: Option<f64>,
    /// Tokens written.
    pub tokens_out: Option<f64>,
    /// Dollars.
    pub usd: Option<f64>,
    /// `usd` was worked out by Talaria from the tokens: the service did not say it.
    pub worked_out: bool,
    /// How long it ran.
    pub seconds: Option<f64>,
    /// What became of the answer: `used`, `edited` or `dropped`, when the module said.
    pub fate: Option<String>,
    /// How much of an edited answer was changed, in percent.
    pub edited: Option<u8>,
}

/// What `ai_requests` answers.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiRequestPage {
    /// Newest first.
    pub requests: Vec<AiRequestRow>,
    /// Ask with this as `before` for the older ones; absent when there are none.
    pub next: Option<u32>,
}
