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

/// The real engine, with its modules. A phone cannot be the engine, so it has none.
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
    Engine::with_ai(data_dir, modules(), device, ai)
}

#[cfg(all(not(feature = "sandbox"), target_os = "android"))]
fn modules() -> Vec<Box<dyn talaria_core::Module>> {
    Vec::new()
}

#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn modules() -> Vec<Box<dyn talaria_core::Module>> {
    use talaria_mail::{Clock, Mail, Setup};

    let clock = Clock {
        now: Arc::new(|| chrono::Utc::now().timestamp()),
        local: Arc::new(|seconds| {
            chrono::DateTime::from_timestamp(seconds, 0)
                .map(|at| {
                    at.with_timezone(&chrono::Local)
                        .format("%Y-%m-%dT%H:%M")
                        .to_string()
                })
                .unwrap_or_default()
        }),
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let documents = home.join("Documents").join("Talaria");
    vec![Box::new(Mail::new(Setup::google(
        documents,
        clock,
        Arc::new(open_in_browser),
    )))]
}

/// Opens a web page in the browser. Only `http` and `https`: nothing else is handed to the system.
#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn open_in_browser(address: &str) -> bool {
    if !(address.starts_with("https://") || address.starts_with("http://")) {
        return false;
    }
    let child = std::process::Command::new("/usr/bin/open")
        .arg(address)
        .spawn();
    // Waited for elsewhere: a call must not stand still for it.
    child
        .map(|mut child| std::thread::spawn(move || child.wait()))
        .is_ok()
}
