//! The engine side of the link.

use std::path::PathBuf;
use std::sync::Arc;

use talaria_core::{AppError, Engine, ErrorCode};

use crate::{Addresses, Pace, Tailscale, WebFiles};

/// What the host tells the link.
pub struct LinkConfig {
    /// Where paired devices and the link's key are kept.
    pub data_dir: PathBuf,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// Where Android companions connect. A free port is used if it is taken.
    pub app_port: u16,
    /// Where the browser listener listens, on 127.0.0.1.
    pub browser_port: u16,
    /// The port Tailscale serves browsers on.
    pub https_port: u16,
    /// The built interface.
    pub web: Arc<dyn WebFiles>,
    /// Tailscale's command-line tool.
    pub tailscale: Arc<dyn Tailscale>,
    /// The addresses to give out.
    pub addresses: Arc<dyn Addresses>,
    /// Waits and time limits.
    pub pace: Pace,
}

/// The listeners, routes and paired devices of an engine.
pub struct Link {
    _engine: Arc<Engine>,
}

impl Link {
    /// Opens the device store and starts whatever it needs.
    pub fn start(engine: Arc<Engine>, config: LinkConfig) -> Result<Arc<Self>, AppError> {
        let _ = config;
        Err(AppError::new(ErrorCode::Internal, "Not built yet."))
            .map(|()| Arc::new(Self { _engine: engine }))
    }

    /// The host calls this from the engine's change listener.
    pub fn changed(&self) {}

    /// Adds a callback for changes to devices or pairing.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        let _ = listener;
    }

    /// Closes the listeners and every connection.
    pub fn stop(&self) {}
}
