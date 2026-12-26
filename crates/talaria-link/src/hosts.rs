//! What the link needs from whoever runs it, and the real versions of the parts a desktop can
//! supply itself. Tests give their own.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use talaria_core::AppError;

use crate::net::addresses;

/// One interface file.
pub struct WebFile {
    /// Its media type, such as `text/html`.
    pub content_type: String,
    /// Its bytes.
    pub body: Vec<u8>,
}

/// The built interface, served to browsers.
pub trait WebFiles: Send + Sync {
    /// The file at `path`, which starts with `/` (the front page is `/index.html`).
    fn get(&self, path: &str) -> Option<WebFile>;
}

/// The addresses a companion may try.
pub trait Addresses: Send + Sync {
    /// Hosts or `host:port`, best first. The app port is assumed where none is given.
    fn current(&self) -> Vec<String>;
}

/// This computer's private IPv4 addresses, its Tailscale address and its `.local` name.
#[derive(Debug, Default)]
pub struct SystemAddresses;

impl Addresses for SystemAddresses {
    fn current(&self) -> Vec<String> {
        addresses::system()
    }
}

/// Keeps the key of a companion's saved copy, such as in the Android Keystore.
pub trait Vault: Send + Sync {
    /// The 32-byte key, made the first time it is asked for.
    fn key(&self) -> Result<[u8; 32], AppError>;

    /// What this device calls itself when it pairs.
    fn device_name(&self) -> String {
        "Android phone".into()
    }
}

/// Why the Tailscale command gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TailscaleError {
    /// There is no such command on this computer.
    NotInstalled,
    /// It failed or took too long.
    Failed,
}

/// Runs Tailscale's command-line tool.
pub trait Tailscale: Send + Sync {
    /// Runs it with these arguments, never through a shell, and returns what it printed.
    fn run(&self, args: &[&str]) -> Result<String, TailscaleError>;
}

/// The real tool, looked for in fixed places only.
#[derive(Debug)]
pub struct TailscaleCli {
    timeout: Duration,
}

const PLACES: [&str; 4] = [
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
    "/usr/local/bin/tailscale",
    "/opt/homebrew/bin/tailscale",
    "/usr/bin/tailscale",
];

/// Far more than any status Tailscale prints.
const MOST_OUTPUT: u64 = 8 * 1024 * 1024;

impl TailscaleCli {
    /// The tool, given this long for each run.
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl Default for TailscaleCli {
    fn default() -> Self {
        Self::new(crate::Pace::default().command)
    }
}

impl Tailscale for TailscaleCli {
    fn run(&self, args: &[&str]) -> Result<String, TailscaleError> {
        let program = PLACES
            .iter()
            .find(|p| std::path::Path::new(p).is_file())
            .ok_or(TailscaleError::NotInstalled)?;
        run_limited(program, args, self.timeout)
    }
}

/// Runs `program`, killing it if it has not finished within `timeout`.
pub(crate) fn run_limited(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<String, TailscaleError> {
    let failed = |_| TailscaleError::Failed;
    let end = Instant::now() + timeout;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    let (send, received) = mpsc::channel();
    let out = child.stdout.take().ok_or(TailscaleError::Failed)?;
    std::thread::spawn(move || {
        let mut text = String::new();
        let read = out.take(MOST_OUTPUT).read_to_string(&mut text);
        let _ = send.send(read.map(|_| text));
    });
    let text = received.recv_timeout(timeout);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return text.map_err(|_| TailscaleError::Failed)?.map_err(failed);
            }
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(TailscaleError::Failed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_overruns_is_stopped() {
        let limit = Duration::from_millis(100);
        assert_eq!(
            run_limited("/bin/sleep", &["30"], limit),
            Err(TailscaleError::Failed)
        );
    }

    #[test]
    fn arguments_reach_the_program_as_they_are_with_no_shell() {
        let out = run_limited("/bin/echo", &["a;b", "$HOME"], Duration::from_secs(5));
        assert_eq!(out.as_deref(), Ok("a;b $HOME\n"));
    }

    #[test]
    fn a_failing_command_gives_nothing() {
        let out = run_limited("/usr/bin/false", &[], Duration::from_secs(5));
        assert_eq!(out, Err(TailscaleError::Failed));
    }
}
