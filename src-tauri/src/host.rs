//! Builds the engine for this device and this build.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use talaria_ai::Runner;
use talaria_core::{AiRunner, AppError, Engine, Platform};

/// From tauri.conf.json, by build.rs.
const VERSION: &str = env!("TALARIA_VERSION");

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

/// The Sandbox runs its sample modules on the device itself, on every platform. It reads no
/// statements, so it needs nothing from the app's resources. No module is started: see [`start`].
#[cfg(feature = "sandbox")]
pub fn engine(data_dir: PathBuf, _resources: PathBuf) -> Result<Engine, AppError> {
    let ai = ai(&data_dir);
    talaria_sandbox::open(data_dir, PLATFORM, VERSION, &device_name(), ai)
}

/// Starts the modules and returns when they have.
#[cfg(feature = "sandbox")]
pub fn start(engine: &Engine) {
    if let Err(e) = talaria_sandbox::start(engine) {
        eprintln!("could not fill in the invented data: {e}");
    }
}

/// The real engine, with its modules. A phone cannot be the engine, so it has none. None is
/// started: see [`start`].
#[cfg(not(feature = "sandbox"))]
pub fn engine(data_dir: PathBuf, resources: PathBuf) -> Result<Engine, AppError> {
    use talaria_core::{Device, Now};

    let device = Device {
        version: VERSION.into(),
        sandbox: false,
        device_name: device_name(),
        platform: PLATFORM,
        can_be_engine: !cfg!(target_os = "android"),
        capabilities: capabilities(),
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
    Engine::open_with_ai(data_dir, modules(&resources), device, ai)
}

/// Starts the modules and returns when they have.
#[cfg(not(feature = "sandbox"))]
pub fn start(engine: &Engine) {
    engine.start_modules();
}

/// What this device has that a module may need.
#[cfg(not(feature = "sandbox"))]
fn capabilities() -> std::collections::BTreeSet<String> {
    #[cfg(not(target_os = "android"))]
    let found = talaria_money::find_uv().map(|_| talaria_money::UV.to_string());
    #[cfg(target_os = "android")]
    let found: Option<String> = None;
    found.into_iter().collect()
}

#[cfg(all(not(feature = "sandbox"), target_os = "android"))]
fn modules(_resources: &Path) -> Vec<Box<dyn talaria_core::Module>> {
    Vec::new()
}

#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn modules(resources: &Path) -> Vec<Box<dyn talaria_core::Module>> {
    let now = || chrono::Utc::now().timestamp();
    let local = |seconds| {
        chrono::DateTime::from_timestamp(seconds, 0)
            .map(|at| {
                at.with_timezone(&chrono::Local)
                    .format("%Y-%m-%dT%H:%M")
                    .to_string()
            })
            .unwrap_or_default()
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let documents = home.join("Documents").join("Talaria");
    let mail = talaria_mail::Mail::new(talaria_mail::Setup::google(
        documents,
        talaria_mail::Clock {
            now: Arc::new(now),
            local: Arc::new(local),
        },
        Arc::new(open_in_browser),
    ));
    // This app answers to `talaria-apply` as well. Without its own path the browser is missing.
    let apply = talaria_apply::Apply::new(talaria_apply::Setup::real(
        std::env::current_exe().unwrap_or_default(),
        talaria_apply::Clock {
            now: Arc::new(now),
            local: Arc::new(local),
        },
        Arc::new(notify),
        Arc::new(read_pdf),
    ));
    let resume = talaria_resume::Resume::new(talaria_resume::Setup::real(
        talaria_resume::Clock {
            now: Arc::new(now),
            local: Arc::new(local),
        },
        Arc::new(read_pdf),
    ));
    let money = talaria_money::Money::new(talaria_money::Setup::real(
        talaria_money::Clock {
            now: Arc::new(now),
            local: Arc::new(local),
        },
        resources.join("statement-reader"),
    ));
    vec![
        Box::new(mail),
        Box::new(apply),
        Box::new(money),
        Box::new(resume),
    ]
}

/// Shows one notification. The words are arguments of a fixed script, never part of it.
#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn notify(title: &str, line: &str) {
    let script = "on run argv\n\
        display notification (item 2 of argv) with title (item 1 of argv)\n\
        end run";
    let child = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script, "--", title, line])
        .spawn();
    if let Ok(mut child) = child {
        std::thread::spawn(move || child.wait());
    }
}

/// The text of a PDF, read by macOS's own PDF library within ten seconds.
#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn read_pdf(path: &Path) -> Result<String, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let script = "ObjC.import('PDFKit'); function run(argv) { \
        const d = $.PDFDocument.alloc.initWithURL($.NSURL.fileURLWithPath(argv[0])); \
        return d.isNil() ? '' : ObjC.unwrap(d.string) || ''; }";
    let failed = || "That PDF could not be read.".to_string();
    let mut child = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", script])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| failed())?;
    let mut out = child.stdout.take().ok_or_else(failed)?;
    // Read as it comes, so that a long text cannot fill the pipe and stall.
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        out.read_to_string(&mut text).map(|_| text)
    });
    let end = Instant::now() + Duration::from_secs(10);
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Reading that PDF took too long.".into());
            }
        }
    };
    let text = reader.join().ok().and_then(Result::ok);
    text.filter(|_| done).ok_or_else(failed)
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
