//! Runs a tool in its own process group, so that stopping it ends everything it started.
//!
//! `nix` signals the group: it is already in the lock file, needs no `unsafe` here (denied in this
//! workspace) and starts no extra program, unlike `/bin/kill`.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use talaria_core::AiStop;

/// A longer line is dropped, so a runaway tool cannot fill memory.
const LINE_LIMIT: usize = 16 * 1024 * 1024;
/// How much of the end of standard error is kept.
const STDERR_KEPT: usize = 16 * 1024;
/// How long the pipes are read after the tool has left, in case something else holds them open.
const DRAIN: Duration = Duration::from_millis(500);
const TICK: Duration = Duration::from_millis(20);

pub(crate) struct Spec<'a> {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// The whole environment of the child.
    pub env: &'a [(OsString, OsString)],
    pub folder: Option<PathBuf>,
    /// Written to standard input, then closed.
    pub input: String,
}

/// Takes standard output line by line.
pub(crate) trait Lines: Send + 'static {
    fn line(&mut self, line: &str);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// On its own; the code is absent when a signal ended it.
    Exited(Option<i32>),
    Stopped,
    TimedOut,
}

pub(crate) struct Finished<L> {
    pub ended: Ended,
    /// What standard output was fed to.
    pub out: L,
    pub stderr: String,
}

#[derive(Default)]
struct Tail(Vec<u8>);

pub(crate) fn run<L: Lines>(
    spec: Spec<'_>,
    out: L,
    deadline: Instant,
    stop: &AiStop,
    grace: Duration,
) -> io::Result<Finished<L>> {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .env_clear()
        .envs(spec.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if let Some(folder) = &spec.folder {
        command.current_dir(folder);
    }
    let mut child = command.spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        let input = spec.input;
        // On its own thread: a tool may print a lot before it reads, or never read.
        thread::spawn(move || stdin.write_all(input.as_bytes()));
    }
    let (done, finished) = mpsc::channel();
    let out = Arc::new(Mutex::new(Some(out)));
    let errors = Arc::new(Mutex::new(Tail::default()));
    if let Some(stdout) = child.stdout.take() {
        read_lines(stdout, out.clone(), done.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        read_tail(stderr, errors.clone(), done);
    }

    let group = i32::try_from(child.id()).map(Pid::from_raw).ok();
    let ended = loop {
        if let Some(status) = child.try_wait()? {
            break Ended::Exited(status.code());
        }
        if stop.stopped() {
            break Ended::Stopped;
        }
        if Instant::now() >= deadline {
            break Ended::TimedOut;
        }
        thread::sleep(TICK);
    };
    let mut open = 2;
    if matches!(ended, Ended::Exited(_)) {
        drain(&finished, &mut open);
    }
    // Whatever is left of the group goes, whether or not the tool itself has.
    if let Some(group) = group {
        end_group(&mut child, group, grace);
    }
    let _ = child.kill();
    child.wait()?;
    // Something that left the group may still hold a pipe; its reader is left behind.
    drain(&finished, &mut open);

    // Taken away from the reader, which may outlive this call.
    let out = out
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or_else(|| io::Error::other("output already taken"))?;
    let stderr = String::from_utf8_lossy(&errors.lock().unwrap_or_else(PoisonError::into_inner).0)
        .into_owned();
    Ok(Finished { ended, out, stderr })
}

/// SIGTERM to the group, then SIGKILL after `grace`.
fn end_group(child: &mut Child, group: Pid, grace: Duration) {
    if killpg(group, Signal::SIGTERM).is_err() {
        return;
    }
    let end = Instant::now() + grace;
    while Instant::now() < end {
        // Reaped here so that the tool itself does not count as still running.
        let _ = child.try_wait();
        if killpg(group, None).is_err() {
            return;
        }
        thread::sleep(TICK);
    }
    let _ = killpg(group, Signal::SIGKILL);
}

fn drain(finished: &Receiver<()>, open: &mut u8) {
    let end = Instant::now() + DRAIN;
    while *open > 0 {
        let left = end.saturating_duration_since(Instant::now());
        if finished.recv_timeout(left).is_err() {
            return;
        }
        *open -= 1;
    }
}

fn read_lines<L: Lines>(
    mut pipe: impl Read + Send + 'static,
    out: Arc<Mutex<Option<L>>>,
    done: Sender<()>,
) {
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        let mut line = Vec::new();
        let mut too_long = false;
        let give = |line: &mut Vec<u8>, too_long: &mut bool| {
            if !*too_long
                && !line.is_empty()
                && let Some(out) = out.lock().unwrap_or_else(PoisonError::into_inner).as_mut()
            {
                out.line(&String::from_utf8_lossy(line));
            }
            line.clear();
            *too_long = false;
        };
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            for part in chunk[..read].split_inclusive(|byte| *byte == b'\n') {
                let (text, ends) = match part.strip_suffix(b"\n") {
                    Some(text) => (text, true),
                    None => (part, false),
                };
                if line.len() + text.len() > LINE_LIMIT {
                    too_long = true;
                    line.clear();
                } else if !too_long {
                    line.extend_from_slice(text);
                }
                if ends {
                    give(&mut line, &mut too_long);
                }
            }
        }
        give(&mut line, &mut too_long);
        let _ = done.send(());
    });
}

fn read_tail(mut pipe: impl Read + Send + 'static, tail: Arc<Mutex<Tail>>, done: Sender<()>) {
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
            tail.0.extend_from_slice(&chunk[..read]);
            let extra = tail.0.len().saturating_sub(STDERR_KEPT);
            tail.0.drain(..extra);
        }
        let _ = done.send(());
    });
}
