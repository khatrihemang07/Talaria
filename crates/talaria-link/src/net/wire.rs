//! What crosses between the two sides, and its limits.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The header of a `/call` answer naming the contract it was made under: the module's for
/// `module_query`, the engine's for anything else.
pub const CONTRACT_HEADER: &str = "talaria-contract";
/// The header naming what the engine held: of a `/call` answer, as it was before the answer was
/// made, and of `/changes`, as it was when the stream opened. `<boot>.<count>`: it is compared,
/// never ordered. A `changed` event says the newer one as its data's `state`.
pub const STATE_HEADER: &str = "talaria-state";
/// The largest request body.
pub const MOST_IN: usize = 1024 * 1024;
/// The largest answer body.
pub const MOST_OUT: usize = 16 * 1024 * 1024;
/// The largest request head.
pub const MOST_HEAD: usize = 16 * 1024;
/// The real app's port.
pub const APP_PORT: u16 = 47411;
/// The Sandbox's app port.
pub const SANDBOX_APP_PORT: u16 = 47421;

/// The port Android companions expect.
pub fn app_port(sandbox: bool) -> u16 {
    if sandbox { SANDBOX_APP_PORT } else { APP_PORT }
}

/// `GET /hello`. This shape never changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    /// Always `talaria`.
    pub product: String,
    /// Always 1.
    pub protocol: u32,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// Talaria's version.
    pub version: String,
    /// The contract of the engine's API.
    pub contract: String,
    /// The engine's name.
    pub name: String,
    /// New at each launch.
    pub boot: String,
    /// Where else it can be reached, as `host:port`.
    pub addresses: Vec<String>,
}

/// `POST /call`.
#[derive(Debug, Serialize, Deserialize)]
pub struct Call {
    /// The companion's number for a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    /// The method.
    pub method: String,
    /// Its parameters.
    #[serde(default)]
    pub params: Value,
}
