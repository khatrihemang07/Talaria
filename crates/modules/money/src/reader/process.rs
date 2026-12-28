//! The real reader: `uv` sets the Python program up once, then one process reads each file.
//!
//! A statement is a stranger's file, so on a Mac the reading runs under `sandbox-exec`: no
//! network, no other process, nothing written but the unlocked copy and its temporary folder, and
//! nothing read of the user's home but the file, the reader and its Python. Setting up is not
//! held so, since it needs the internet.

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
/// The most memory a reading may hold, and how often that is looked at.
const MEMORY_LIMIT: u64 = 1_500_000_000;
const LOOK: Duration = Duration::from_millis(200);

/// What the reading may do. The paths are given as parameters, so none can change the rules.
const PROFILE: &str = r#"(version 1)
(allow default)
(deny network*)
(deny process-fork)
(deny mach-lookup)
(deny appleevent-send)
(deny file-write*)
(allow file-write*
    (literal (param "UNLOCKED")) (subpath (param "TEMPORARY")) (literal "/dev/null"))
(deny file-read-data (subpath (param "HOME")))
(allow file-read-data
    (literal (param "FILE")) (literal (param "UNLOCKED")) (subpath (param "SOURCE"))
    (subpath (param "ENVIRONMENT")) (subpath (param "PYTHON")) (subpath (param "TEMPORARY")))
"#;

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
    memory_limit: u64,
    home: Option<PathBuf>,
}

enum Ended {
    Done(Vec<u8>),
    Failed,
    TooSlow,
    TooMuch,
    TooBig,
    Stopped,
}

impl ProcessReader {
    /// The reader whose source is in `source`, set up with `uv`.
    pub fn new(source: PathBuf, uv: Option<PathBuf>) -> Self {
        Self {
            source,
            uv,
            read_limit: READ_LIMIT,
            memory_limit: MEMORY_LIMIT,
            home: std::env::var_os("HOME").map(PathBuf::from),
        }
    }

    /// Another folder to stand for the user's home, for tests.
    #[must_use]
    pub fn home(mut self, home: PathBuf) -> Self {
        self.home = Some(home);
        self
    }

    /// Another memory limit for a file, for tests.
    #[must_use]
    pub fn memory(mut self, bytes: u64) -> Self {
        self.memory_limit = bytes;
        self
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

    /// Python as the reading runs it: held by the sandbox on a Mac.
    fn python(&self, data: &Path, asked: &Ask, temporary: &Path) -> Command {
        let environment = real(&Self::environment(data));
        let python = environment.join("bin/python");
        if !cfg!(target_os = "macos") {
            return command(&python, temporary);
        }
        // With no home known, nothing anywhere is closed but what the rules name.
        let home = self.home.as_deref().map_or_else(|| "/".into(), real);
        // Where Python itself is installed: two above its program.
        let program = real(&python);
        let mut installed = program.ancestors().skip(2);
        let installed = installed
            .next()
            .filter(|p| !home.starts_with(p))
            .unwrap_or_else(|| program.parent().unwrap_or(&program));
        let mut held = command(Path::new("/usr/bin/sandbox-exec"), temporary);
        held.args(["-p", PROFILE]);
        for (name, path) in [
            ("HOME", home.as_path()),
            ("FILE", &real(asked.file)),
            ("UNLOCKED", &real(asked.unlocked)),
            ("SOURCE", &real(&self.source)),
            ("ENVIRONMENT", &environment),
            ("PYTHON", installed),
            ("TEMPORARY", temporary),
        ] {
            let mut parameter = std::ffi::OsString::from(format!("{name}="));
            parameter.push(path);
            held.arg("-D").arg(parameter);
        }
        // The interpreter is run by its own path, so that it finds its environment.
        held.arg(Self::environment(data).join("bin/python"));
        held
    }

    /// The names and contents of the reader's own sources, as one mark.
    fn mark(&self) -> String {
        let mut files = Vec::new();
        let mut folders = vec![self.source.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if path.is_dir() {
                    if !(name.starts_with('.') || name == "__pycache__" || name == "tests") {
                        folders.push(path);
                    }
                } else if [".py", ".toml", ".lock"]
                    .iter()
                    .any(|end| name.ends_with(end))
                {
                    files.push(path);
                }
            }
        }
        files.sort();
        let mut all = Sha256::new();
        for path in files {
            let name = path.strip_prefix(&self.source).unwrap_or(&path);
            all.update(name.display().to_string());
            all.update(fs::read(&path).unwrap_or_default());
        }
        hex(&all.finalize())
    }

    /// What the set-up was made from: another lock file means setting up again.
    fn made_from(&self) -> String {
        let lock = fs::read(self.source.join("uv.lock")).unwrap_or_default();
        let source = self.source.display().to_string().into();
        hex(&Sha256::digest([lock, source].concat()))
    }
}

/// The path the system knows a file by, also one not there yet: rules are matched against it.
fn real(path: &Path) -> PathBuf {
    path.canonicalize()
        .unwrap_or_else(|_| match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) => real(parent).join(name),
            _ => path.to_path_buf(),
        })
}

/// The bytes of memory a process holds now.
fn resident(id: u32) -> Option<u64> {
    let said = Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &id.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let kilobytes: u64 = String::from_utf8_lossy(&said.stdout).trim().parse().ok()?;
    Some(kilobytes * 1024)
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
fn run(
    mut command: Command,
    input: Vec<u8>,
    limit: Duration,
    memory: Option<u64>,
    stop: &AtomicBool,
) -> Ended {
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
    let mut looked = Instant::now();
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
        if let Some(most) = memory
            && looked.elapsed() >= LOOK
        {
            looked = Instant::now();
            if resident(id).is_some_and(|held| held > most) {
                break Err(Ended::TooBig);
            }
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
    fn made_of(&self) -> String {
        self.mark()
    }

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
            .ok_or("uv was not found. Install it, then restart Talaria.")?;
        let mut sync = command(uv, data);
        sync.env("UV_PROJECT_ENVIRONMENT", &environment)
            .args(["sync", "--frozen", "--no-dev", "--project"])
            .arg(&self.source);
        match run(sync, Vec::new(), SET_UP_LIMIT, None, stop) {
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
        // A folder of its own to write what it must, gone once it has ended.
        let temporary = data.join("reader-tmp");
        let _ = fs::remove_dir_all(&temporary);
        fs::create_dir_all(&temporary).map_err(|_| "There is no room to read it.")?;
        let temporary = real(&temporary);
        let mut read = self.python(data, asked, &temporary);
        read.env("HOME", &temporary)
            .env("TMPDIR", &temporary)
            .args(["-I", "-B"])
            .arg(self.source.join("run.py"));
        let ended = run(
            read,
            request.to_string().into_bytes(),
            self.read_limit,
            Some(self.memory_limit),
            stop,
        );
        let _ = fs::remove_dir_all(&temporary);
        match ended {
            Ended::Done(out) => Ok(out),
            Ended::TooSlow => Err("Reading it took too long.".into()),
            Ended::TooMuch => Err("The reader answered far more than a statement holds.".into()),
            Ended::TooBig => Err("Reading it took too much memory.".into()),
            Ended::Stopped => Err("It was stopped.".into()),
            Ended::Failed => Err("The reader could not read it.".into()),
        }
    }
}
