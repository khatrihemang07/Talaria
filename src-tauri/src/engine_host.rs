//! The Mac's host: the engine, with the link in front of it so companions and browsers can reach
//! it.

use std::sync::Arc;

use serde_json::Value;
use talaria_core::{AppError, Caller, Engine, ErrorCode};
use talaria_link::{Link, LinkConfig, Pace, SystemAddresses, TailscaleCli};
use tauri::{AssetResolver, Runtime};

use crate::host_api::{DeviceInfo, Host};
use crate::web::Embedded;

/// Ports for companions, the browser listener and Tailscale's HTTPS. The Sandbox has its own.
const PORTS: (u16, u16, u16) = if crate::SANDBOX {
    (47421, 47422, 47423)
} else {
    (47411, 47412, 47413)
};

/// The engine and, unless it could not start, its link.
pub struct EngineHost {
    engine: Arc<Engine>,
    link: Result<Arc<Link>, AppError>,
}

impl EngineHost {
    /// Starts the link. Talaria opens without it if it cannot start.
    pub fn new<R: Runtime>(engine: Arc<Engine>, resolver: AssetResolver<R>) -> Self {
        let pace = Pace::default();
        let config = LinkConfig {
            data_dir: engine.data_dir().join("link"),
            sandbox: crate::SANDBOX,
            app_port: PORTS.0,
            browser_port: PORTS.1,
            https_port: PORTS.2,
            web: Arc::new(Embedded::new(resolver)),
            tailscale: Arc::new(TailscaleCli::new(pace.command)),
            addresses: Arc::new(SystemAddresses),
            pace,
        };
        let link = Link::start(Arc::clone(&engine), config);
        if let Err(e) = &link {
            eprintln!("companions cannot connect: {e}");
        }
        Self { engine, link }
    }

    /// The link, if it started.
    pub fn link(&self) -> Option<&Arc<Link>> {
        self.link.as_ref().ok()
    }
}

/// The methods only the link can answer.
fn is_about_devices(method: &str) -> bool {
    method.starts_with("device") || method == "browser_access_set"
}

/// Why Devices has nothing to show.
fn unavailable(why: &AppError) -> AppError {
    AppError {
        code: ErrorCode::Prerequisite,
        message: format!("Devices are not available: {}", why.message),
        details: why.details.clone(),
    }
}

impl Host for EngineHost {
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        let caller = Caller::here(&self.engine);
        match &self.link {
            Ok(link) => link.dispatch(&caller, method, params),
            Err(why) if is_about_devices(method) => Err(unavailable(why)),
            Err(_) => talaria_core::api::dispatch(&self.engine, &caller, method, params),
        }
    }

    fn device(&self) -> DeviceInfo {
        DeviceInfo {
            platform: "macos",
            name: Caller::here(&self.engine).device,
            role: "engine",
            engine_name: None,
            removed: false,
            can_pair: false,
        }
    }
}
