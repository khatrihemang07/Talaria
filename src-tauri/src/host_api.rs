//! What the interface can ask of whichever device it runs on: the Mac as the engine, or a phone as
//! its companion.

use serde::Serialize;
use serde_json::Value;
use talaria_core::{AppError, ErrorCode};
use talaria_link::Saved;

/// The device the interface is running on, which need not be the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// `macos` or `android`.
    pub platform: &'static str,
    /// What the device calls itself.
    pub name: String,
    /// `engine`, `companion`, `samples` or `none`.
    pub role: &'static str,
    /// The engine a companion is paired with, or was until it was removed.
    pub engine_name: Option<String>,
    /// Whether the engine removed this device.
    pub removed: bool,
    /// Whether this device can be paired with an engine.
    pub can_pair: bool,
}

/// One device's side of the commands. Every method may block.
pub trait Host: Send + Sync {
    /// The interface's `call`.
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError>;
    /// About this device.
    fn device(&self) -> DeviceInfo;
    /// What was last seen of one answer.
    fn saved(&self, _method: &str, _params: Value) -> Option<Saved> {
        None
    }
    /// Pairs by scanning the code the engine shows.
    fn pair_scan(&self) -> Result<DeviceInfo, AppError> {
        Err(cannot_pair())
    }
    /// Pairs with a typed address and code.
    fn pair_code(&self, _address: Option<&str>, _code: &str) -> Result<DeviceInfo, AppError> {
        Err(cannot_pair())
    }
    /// Pairs with a `talaria://pair` link the Sandbox's test hook handed over.
    #[cfg(any(test, all(target_os = "android", feature = "sandbox")))]
    fn pair_link(&self, _link: &str) -> Result<DeviceInfo, AppError> {
        Err(cannot_pair())
    }
    /// Stops being a companion.
    fn pair_leave(&self) -> Result<DeviceInfo, AppError> {
        Err(cannot_pair())
    }
}

fn cannot_pair() -> AppError {
    AppError::new(
        ErrorCode::Prerequisite,
        "This device is the engine, so it cannot be paired with another.",
    )
}
