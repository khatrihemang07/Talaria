use serde::{Deserialize, Serialize};
use specta::Type;

/// The narrowest description of what went wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The request was not acceptable.
    Validation,
    /// No such method, module or item.
    NotFound,
    /// Something this device needs is missing.
    Prerequisite,
    /// A module failed and was set aside.
    ModuleFailed,
    /// Reading or writing failed.
    Io,
    /// A fault in Talaria.
    Internal,
    /// The engine does not answer.
    Unreachable,
    /// This device is not paired with the engine.
    NotPaired,
    /// AI could not be reached or did not answer. The module that asked is still healthy.
    Ai,
    /// A change was asked for and whether it was made is not known.
    Unconfirmed,
}

/// The only error that crosses the API.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AppError {
    /// Kind of failure.
    pub code: ErrorCode,
    /// Written for the user.
    pub message: String,
    /// Technical detail.
    pub details: Option<String>,
}

impl AppError {
    /// An error with no technical detail.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    /// A rejected request.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Validation, message)
    }

    /// Something that does not exist.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    /// A failed read or write, keeping the cause as detail.
    pub fn io(message: impl Into<String>, cause: impl std::fmt::Display) -> Self {
        Self {
            details: Some(cause.to_string()),
            ..Self::new(ErrorCode::Io, message)
        }
    }

    /// Whether the caller is at fault: nothing happened, and it may be asked again.
    pub(crate) fn is_callers(&self) -> bool {
        matches!(
            self.code,
            ErrorCode::Validation | ErrorCode::NotFound | ErrorCode::Prerequisite
        )
    }

    /// Whether the module that returned it is still healthy. A failure of AI is a failure, but not
    /// the module's.
    pub(crate) fn spares_module(&self) -> bool {
        self.is_callers() || self.code == ErrorCode::Ai
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}
