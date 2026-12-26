//! Builds the engine for this device and this build.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use talaria_ai::Runner;
use talaria_core::{AiRunner, AppError, Engine, Platform};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const PLATFORM: Platform = if cfg!(target_os = "android") {
    Platform::Android
} else if cfg!(target_os = "macos") {
    Platform::Macos
} else {
    Platform::Other
};

#[cfg(target_os = "macos")]
fn device_name() -> String {
    whoami::devicename().unwrap_or_else(|_| "This Mac".into())
}

#[cfg(not(target_os = "macos"))]
fn device_name() -> String {
    "This phone".into()
}

/// Reaches AI from this device: a phone has endpoints only. Keys are kept in the data folder.
fn ai(data_dir: &Path) -> Arc<dyn AiRunner> {
    let keys = data_dir.join("ai").join("keys");
    Arc::new(if cfg!(target_os = "android") {
        Runner::endpoints_only(keys)
    } else {
        Runner::new(keys)
    })
}

/// The Sandbox runs its sample modules on the device itself, on every platform.
#[cfg(feature = "sandbox")]
pub fn engine(data_dir: PathBuf) -> Result<Engine, AppError> {
    let ai = ai(&data_dir);
    talaria_sandbox::engine(data_dir, PLATFORM, VERSION, &device_name(), ai)
}

/// The real engine: no modules yet. A phone cannot be the engine.
#[cfg(not(feature = "sandbox"))]
pub fn engine(data_dir: PathBuf) -> Result<Engine, AppError> {
    use std::collections::BTreeSet;
    use talaria_core::{Device, Now};

    let device = Device {
        version: VERSION.into(),
        sandbox: false,
        device_name: device_name(),
        platform: PLATFORM,
        can_be_engine: !cfg!(target_os = "android"),
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| {
            let now = chrono::Local::now();
            Now {
                date: now.format("%Y-%m-%d").to_string(),
                time: now.format("%H:%M").to_string(),
            }
        }),
    };
    let ai = ai(&data_dir);
    Engine::with_ai(data_dir, Vec::new(), device, ai)
}
