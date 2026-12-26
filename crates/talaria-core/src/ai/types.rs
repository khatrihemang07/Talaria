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
}
