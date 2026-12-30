//! The companion link in front of the dev server's engine, so the device screens work. Tailscale
//! is never run, and the address shown is an invented one.

use std::io;
use std::sync::Arc;

use talaria_core::Engine;
use talaria_link::{
    Addresses, Link, LinkConfig, Pace, Tailscale, TailscaleError, WebFile, WebFiles,
};

/// The Sandbox's ports: for phones, for the browser listener and for Tailscale's HTTPS.
const APP_PORT: u16 = 47421;
const BROWSER_PORT: u16 = 47422;
const HTTPS_PORT: u16 = 47423;

/// Reports that Tailscale is not installed, whatever this computer has.
struct NoTailscale;

impl Tailscale for NoTailscale {
    fn run(&self, _args: &[&str]) -> Result<String, TailscaleError> {
        Err(TailscaleError::NotInstalled)
    }
}

/// An address kept for documentation, so nothing of this computer shows on the screen.
struct Invented;

impl Addresses for Invented {
    fn current(&self) -> Vec<String> {
        vec!["192.0.2.1".into()]
    }
}

/// The browser listener never opens without Tailscale, so there is nothing to serve.
struct NoFiles;

impl WebFiles for NoFiles {
    fn get(&self, _path: &str) -> Option<WebFile> {
        None
    }
}

/// Starts the link and lets it follow the engine's changes. A server on a port the system
/// chose, as in tests, lets it choose the port for phones too.
pub(super) fn link(engine: &Arc<Engine>, own_port: bool) -> io::Result<Arc<Link>> {
    let config = LinkConfig {
        data_dir: engine.data_dir().join("link"),
        sandbox: true,
        app_port: if own_port { 0 } else { APP_PORT },
        browser_port: BROWSER_PORT,
        https_port: HTTPS_PORT,
        web: Arc::new(NoFiles),
        tailscale: Arc::new(NoTailscale),
        addresses: Arc::new(Invented),
        pace: Pace::default(),
    };
    let link = Link::start(Arc::clone(engine), config).map_err(|e| io::Error::other(e.message))?;
    let follow = Arc::downgrade(&link);
    engine.on_change(move |touched| {
        if let Some(link) = follow.upgrade() {
            link.changed(touched);
        }
    });
    Ok(link)
}
