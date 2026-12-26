//! What can go wrong while asking, said plainly. Nothing from a service or a tool is repeated.

use talaria_core::{AppError, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    NotInstalled,
    /// The tool cannot be held to answering only, so it is not asked at all.
    CannotOnlyAnswer,
    /// The request has bounds the connection cannot be held to, so it is not asked at all.
    CannotBeBounded,
    SignedOut,
    /// The token of a different account was not accepted; holds the path as typed.
    TokenRefused(String),
    /// Holds what is wrong with the token file, already worded.
    TokenFile(String),
    Folder,
    UsageLimit,
    KeyRefused,
    KeyMissing,
    Unreachable,
    UnknownModel,
    /// The tool's own choice of model was refused; none was chosen here.
    OwnModel,
    /// Holds the command that updates the tool.
    OutOfDate(&'static str),
    NothingThere,
    Redirected,
    Rejected,
    ServiceProblem,
    TooLong,
    TimedOut,
    Stopped,
    Unreadable,
    Crashed,
}

impl Failure {
    /// Its short code, as the record keeps it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::NotInstalled => "not_installed",
            Self::CannotOnlyAnswer => "unsupported_access",
            Self::CannotBeBounded => "unsupported_bounds",
            Self::SignedOut => "signed_out",
            Self::TokenRefused(_) => "token_refused",
            Self::TokenFile(_) => "token_file",
            Self::Folder => "folder",
            Self::UsageLimit => "usage_limit",
            Self::KeyRefused => "key_refused",
            Self::KeyMissing => "key_missing",
            Self::Unreachable => "unreachable",
            Self::UnknownModel => "unknown_model",
            Self::OwnModel => "own_model",
            Self::OutOfDate(_) => "out_of_date",
            Self::NothingThere => "nothing_there",
            Self::Redirected => "redirected",
            Self::Rejected => "rejected",
            Self::ServiceProblem => "service_problem",
            Self::TooLong => "too_long",
            Self::TimedOut => "timed_out",
            Self::Stopped => "stopped",
            Self::Unreadable => "unreadable",
            Self::Crashed => "crashed",
        }
    }

    /// The error for the user. `who` names what was asked, `login` the command that signs in.
    pub(crate) fn error(self, who: &str, login: &str, details: Option<String>) -> AppError {
        let code = match self {
            Self::CannotOnlyAnswer | Self::CannotBeBounded => ErrorCode::Prerequisite,
            _ => ErrorCode::Ai,
        };
        let message = match self {
            Self::NotInstalled => format!("{who} is not installed here. Install it, then try again."),
            Self::CannotOnlyAnswer => format!(
                "{who} cannot be kept from reading files and using tools, so it is not used for this. Choose another connection for it in Settings, AI."
            ),
            Self::CannotBeBounded => format!(
                "{who} cannot be held to what this may touch, so it is not used for it. Choose a Claude connection for it in Settings, AI."
            ),
            Self::SignedOut => {
                format!("{who} is signed out. In Terminal, run: {login}")
            }
            Self::TokenRefused(file) => format!(
                "The token in {file} was not accepted. In Terminal, run: claude setup-token. Then put the new token in that file."
            ),
            Self::TokenFile(message) => message,
            Self::Folder => "The folder for this request is missing. Try again.".into(),
            Self::UsageLimit => format!(
                "{who} has reached its usage limit. Try again later or choose another connection."
            ),
            Self::KeyRefused => format!("{who}'s key was refused. Check the API key in Settings."),
            Self::KeyMissing => format!("{who} asks for a key. Add the API key in Settings."),
            Self::Unreachable if login.is_empty() => {
                format!("{who} could not be reached. Check the address and that it is running.")
            }
            Self::Unreachable => {
                format!("{who} could not reach its service. Check the internet connection.")
            }
            Self::UnknownModel => {
                format!("{who} does not know that model. Choose another model in Settings.")
            }
            Self::OwnModel => format!(
                "{who} cannot use the model it is set to. Choose a model for this connection in Settings."
            ),
            Self::OutOfDate(update) => format!(
                "{who} is out of date. In Terminal, run: {update}"
            ),
            Self::NothingThere => {
                "There is nothing at that address. Check it ends with the version path, such as /v1."
                    .into()
            }
            Self::Redirected => {
                "That address sends requests somewhere else. Enter the final address.".into()
            }
            Self::Rejected => {
                format!("{who} did not accept the request. Check the model and the address.")
            }
            Self::ServiceProblem => format!("{who} had a problem. Try again shortly."),
            Self::TooLong => {
                "This is too long for the model. Shorten it or choose another model.".into()
            }
            Self::TimedOut => format!("{who} took too long. Try again."),
            Self::Stopped => "The request was stopped. Ask again when you are ready.".into(),
            Self::Unreadable => {
                format!("{who} gave an answer Talaria could not read. Try again.")
            }
            Self::Crashed => format!(
                "{who} stopped with an error. Run it once in Terminal to see what is wrong."
            ),
        };
        AppError {
            details,
            ..AppError::new(code, message)
        }
    }

    /// Reads the wording of an error from a tool or a service. The words are not kept.
    pub(crate) fn from_words(text: &str) -> Option<Self> {
        let text = text.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
        if has(&[
            "usage limit",
            "rate limit",
            "rate_limit",
            "hit your limit",
            "quota",
            "status 429",
            "insufficient credits",
            "credit balance",
            "billing_error",
        ]) {
            Some(Self::UsageLimit)
        } else if has(&[
            "prompt is too long",
            "context window",
            "context length",
            "context_length",
            "maximum context",
            "too many tokens",
        ]) {
            Some(Self::TooLong)
        } else if has(&["model_not_found"])
            || (has(&["model"])
                && has(&[
                    "not found",
                    "not supported",
                    "does not exist",
                    "may not exist",
                    "no longer available",
                    "unknown",
                    "invalid",
                    "not available",
                ]))
        {
            Some(Self::UnknownModel)
        } else if has(&[
            "not logged in",
            "/login",
            "authentication_failed",
            "authentication_error",
            "not authenticated",
            "401 unauthorized",
            "status 401",
            "token has expired",
            "token expired",
            "invalid api key",
            "invalid bearer token",
            "codex login",
            "cmd login",
        ]) {
            Some(Self::SignedOut)
        } else if has(&[
            "connection error",
            "unable to connect",
            "network error",
            "stream disconnected",
            "error sending request",
            "enotfound",
            "econnrefused",
            "econnreset",
            "fetch failed",
        ]) {
            Some(Self::Unreachable)
        } else {
            None
        }
    }
}

/// This device cannot run command-line tools.
pub(crate) fn no_tools() -> AppError {
    AppError::new(
        ErrorCode::Prerequisite,
        "This device cannot run command-line tools. Use an endpoint instead.",
    )
}
