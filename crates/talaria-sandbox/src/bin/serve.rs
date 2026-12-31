//! The Sandbox dev server: `serve [--port N] [--data-dir DIR] [--dist DIR] [--reset] [--real-ai]`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use talaria_core::{AiRunner, Platform};
use talaria_sandbox::SampleAi;
use talaria_sandbox::serve::Server;

const PORT: u16 = 47832;
/// Where the app's version is; the crates' own stays at 0.0.0.
const APP_CONF: &str = include_str!("../../../../src-tauri/tauri.conf.json");

/// The version the apps report, which the interface compares with its own.
fn app_version() -> Result<String, String> {
    serde_json::from_str::<serde_json::Value>(APP_CONF)
        .ok()
        .and_then(|conf| conf.get("version")?.as_str().map(str::to_owned))
        .ok_or_else(|| "no version in tauri.conf.json".into())
}

struct Options {
    port: u16,
    data_dir: PathBuf,
    dist: PathBuf,
    reset: bool,
    /// Use the AI tools and endpoints of this Mac. Without it, AI is made up.
    real_ai: bool,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        port: PORT,
        data_dir: std::env::temp_dir().join("talaria-sandbox"),
        dist: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist-sandbox"),
        reset: false,
        real_ai: false,
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => options.port = value()?.parse().map_err(|_| "--port needs a number")?,
            "--data-dir" => options.data_dir = value()?.into(),
            "--dist" => options.dist = value()?.into(),
            "--reset" => options.reset = true,
            "--real-ai" => options.real_ai = true,
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    Ok(options)
}

/// Removes only what Talaria itself wrote, whatever folder was named.
fn reset(data_dir: &Path) -> std::io::Result<()> {
    let ignore_missing = |result: std::io::Result<()>| match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    ignore_missing(std::fs::remove_file(data_dir.join("settings.toml")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("modules")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("link")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("ai")))
}

fn run() -> Result<(), String> {
    let options = options(std::env::args().skip(1))?;
    if options.reset {
        reset(&options.data_dir).map_err(|e| format!("could not reset: {e}"))?;
    }
    let ai: Arc<dyn AiRunner> = if options.real_ai {
        Arc::new(talaria_ai::Runner::new(options.data_dir.join("ai/keys")))
    } else {
        Arc::new(SampleAi::new(Duration::from_millis(1500)))
    };
    let engine = talaria_sandbox::engine(
        &options.data_dir,
        if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Other
        },
        &app_version()?,
        "this Mac",
        ai,
    )
    .map_err(|e| e.message)?;
    let server = Server::bind(options.port, engine, options.dist)
        .map_err(|e| format!("could not listen on port {}: {e}", options.port))?;
    println!("Talaria Sandbox on http://127.0.0.1:{}", server.port());
    println!("Data in {}", options.data_dir.display());
    server.run();
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("talaria-apply") {
        return u8::try_from(talaria_apply::command(args))
            .map_or(ExitCode::FAILURE, ExitCode::from);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("serve: {message}");
            ExitCode::FAILURE
        }
    }
}
