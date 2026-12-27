//! The real reader: `uv` sets the Python program up once, then one process reads each file.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use sha2::{Digest, Sha256};

use super::{Ask, Reader};
use crate::text::hex;

const READ_LIMIT: Duration = Duration::from_mins(1);
const SET_UP_LIMIT: Duration = Duration::from_mins(10);
const MOST_OUTPUT: usize = 32 << 20;
const STEP: Duration = Duration::from_millis(20);

/// Where `uv` is looked for: an app started from the Finder has no useful `PATH`.
pub fn find_uv() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let fixed = ["/opt/homebrew/bin/uv", "/usr/local/bin/uv"];
    let own = home.iter().flat_map(|h| {
        [".local/bin/uv", ".cargo/bin/uv"]
            .into_iter()
            .map(move |p| h.join(p))
    });
    fixed
        .into_iter()
        .map(PathBuf::from)
        .chain(own)
        .find(|p| p.is_file())
}

/// Runs the statement reader from its source folder.
#[derive(Debug, Clone)]
pub struct ProcessReader {
    source: PathBuf,
    uv: Option<PathBuf>,
    read_limit: Duration,
}

enum Ended {
    Done(Vec<u8>),
    Failed,
    TooSlow,
    TooMuch,
    Stopped,
}

impl ProcessReader {
    /// The reader whose source is in `source`, set up with `uv`.
    pub fn new(source: PathBuf, uv: Option<PathBuf>) -> Self {
        Self {
            source,
            uv,
            read_limit: READ_LIMIT,
        }
    }

    /// Another time limit for a file, for tests.
    #[must_use]
    pub fn limit(mut self, limit: Duration) -> Self {
        self.read_limit = limit;
        self
    }

    fn environment(data: &Path) -> PathBuf {
        data.join("reader")
    }

    /// What the set-up was made from: another lock file means setting up again.
    fn made_from(&self) -> String {
        let lock = fs::read(self.source.join("uv.lock")).unwrap_or_default();
        let source = self.source.display().to_string().into();
        hex(&Sha256::digest([lock, source].concat()))
    }
}

/// Ends the process and everything it started.
fn kill_group(id: u32) {
    let _ = Command::new("/bin/kill")
        .args(["-KILL", &format!("-{id}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Runs `command` in a process group of its own with a small environment, gives it `input` and
/// collects what it prints, up to a limit.
fn run(mut command: Command, input: Vec<u8>, limit: Duration, stop: &AtomicBool) -> Ended {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let Ok(mut child) = command.spawn() else {
        return Ended::Failed;
    };
    let id = child.id();
    if let Some(mut stdin) = child.stdin.take() {
        thread::spawn(move || drop(stdin.write_all(&input)));
    }
    let size = Arc::new(AtomicUsize::new(0));
    let Some(mut out) = child.stdout.take() else {
        kill_group(id);
        let _ = child.wait();
        return Ended::Failed;
    };
    let counted = size.clone();
    let collected = thread::spawn(move || {
        let mut all = Vec::new();
        let mut part = [0; 16 * 1024];
        while let Ok(n) = out.read(&mut part) {
            if n == 0 {
                break;
            }
            if counted.fetch_add(n, Ordering::Relaxed) + n <= MOST_OUTPUT {
                all.extend_from_slice(&part[..n]);
            }
        }
        all
    });
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status.success()),
            Ok(None) => {}
            Err(_) => break Err(Ended::Failed),
        }
        if stop.load(Ordering::Relaxed) {
            break Err(Ended::Stopped);
        }
        if size.load(Ordering::Relaxed) > MOST_OUTPUT {
            break Err(Ended::TooMuch);
        }
        if Instant::now() >= end {
            break Err(Ended::TooSlow);
        }
        thread::sleep(STEP);
    };
    // Also after a normal end: nothing it started may stay, or hold the pipe open.
    kill_group(id);
    let _ = child.wait();
    let all = collected.join().unwrap_or_default();
    match status {
        Ok(_) if size.load(Ordering::Relaxed) > MOST_OUTPUT => Ended::TooMuch,
        Ok(true) => Ended::Done(all),
        Ok(false) => Ended::Failed,
        Err(why) => why,
    }
}

/// A command that inherits nothing but where home is.
fn command(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "en_US.UTF-8")
        .current_dir(folder);
    if let Some(home) = std::env::var_os("HOME") {
        command.env("HOME", home);
    }
    command
}

impl Reader for ProcessReader {
    fn set_up(&self, data: &Path, stop: &AtomicBool) -> Result<(), String> {
        let environment = Self::environment(data);
        let ready = environment.join("talaria-ready");
        let from = self.made_from();
        if fs::read_to_string(&ready).is_ok_and(|was| was == from)
            && environment.join("bin/python").exists()
        {
            return Ok(());
        }
        let uv = self
            .uv
            .as_deref()
            .ok_or("uv was not found. Install it, then try again.")?;
        let mut sync = command(uv, data);
        sync.env("UV_PROJECT_ENVIRONMENT", &environment)
            .args(["sync", "--frozen", "--no-dev", "--project"])
            .arg(&self.source);
        match run(sync, Vec::new(), SET_UP_LIMIT, stop) {
            Ended::Done(_) => {
                fs::write(ready, from).map_err(|_| "The reader could not be kept on this Mac.")?;
                Ok(())
            }
            Ended::TooSlow => Err("Setting up the reader took too long. Try again.".into()),
            _ => {
                Err("The reader could not be set up. It needs the internet once. Try again.".into())
            }
        }
    }

    fn read(&self, data: &Path, asked: &Ask, stop: &AtomicBool) -> Result<Vec<u8>, String> {
        let request = json!({
            "version": 2,
            "file_path": asked.file,
            "passwords": asked.passwords,
            "decrypted_out": asked.unlocked,
        });
        let python = Self::environment(data).join("bin/python");
        let mut read = command(&python, data);
        read.args(["-I", "-B"]).arg(self.source.join("run.py"));
        match run(
            read,
            request.to_string().into_bytes(),
            self.read_limit,
            stop,
        ) {
            Ended::Done(out) => Ok(out),
            Ended::TooSlow => Err("Reading it took too long.".into()),
            Ended::TooMuch => Err("The reader answered far more than a statement holds.".into()),
            Ended::Stopped => Err("It was stopped.".into()),
            Ended::Failed => Err("The reader could not read it.".into()),
        }
    }
}
