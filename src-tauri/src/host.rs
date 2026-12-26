//! Builds the engine for this device and this build.

use std::path::PathBuf;

use talaria_core::{AppError, Engine, Platform};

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

/// The Sandbox runs its sample modules on the device itself, on every platform.
#[cfg(feature = "sandbox")]
pub fn engine(data_dir: PathBuf) -> Result<Engine, AppError> {
    talaria_sandbox::engine(data_dir, PLATFORM, VERSION, &device_name())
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
    Engine::new(data_dir, Vec::new(), device)
}
