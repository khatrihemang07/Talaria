//! The companion side of the link.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use talaria_core::{AppError, ErrorCode};

use crate::{Pace, Vault};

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
}

/// A device that relies on an engine.
pub struct Companion {}

fn not_built() -> AppError {
    AppError::new(ErrorCode::Internal, "Not built yet.")
}

impl Companion {
    /// Opens what was kept in `data_dir` and, if paired, starts reaching the engine.
    pub fn open(data_dir: PathBuf, sandbox: bool, vault: Arc<dyn Vault>, pace: Pace) -> Self {
        let _ = (data_dir, sandbox, vault, pace);
        Self {}
    }

    /// Where it stands now.
    pub fn status(&self) -> CompanionStatus {
        CompanionStatus::default()
    }

    /// Pairs with what a scanned `talaria://pair` link describes.
    pub fn pair_link(&self, link: &str) -> Result<CompanionStatus, AppError> {
        let _ = link;
        Err(not_built())
    }

    /// Pairs with a typed address and code.
    pub fn pair_code(&self, address: &str, code: &str) -> Result<CompanionStatus, AppError> {
        let _ = (address, code);
        Err(not_built())
    }

    /// Leaves the engine and erases everything kept from it.
    pub fn unpair(&self) {}

    /// Asks the engine. Blocks; call it from a plain thread.
    pub fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        let _ = (method, params);
        Err(not_built())
    }

    /// The last answer to the same call, if one was kept.
    pub fn saved(&self, method: &str, params: Value) -> Option<Saved> {
        let _ = (method, params);
        None
    }

    /// The app came to the front or left it.
    pub fn foreground(&self, front: bool) {
        let _ = front;
    }

    /// The device moved to another network.
    pub fn network_changed(&self) {}

    /// Adds a callback for changes to the status or to what the engine holds.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        let _ = listener;
    }
}
