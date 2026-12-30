//! ego-browser: where it is, and one round of [`round.js`](round.js) in it.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode};

use crate::reach::Halt;

const ROUND: &str = include_str!("round.js");

/// Where a page at an address, with these words, leads on: see [`crate::posting::onward`].
pub(super) type Onward = fn(&str, &str) -> Option<String>;
/// How many notices of an outward link are followed in a row.
const HOPS: usize = 2;
/// What the script prints its result after; everything else on its output is the browser's.
const MARK: &str = "__TALARIA__";
/// How long one round may take.
const LIMIT: Duration = Duration::from_secs(100);
/// More output than any page makes.
const MOST: u64 = 8 * 1024 * 1024;

/// What a round found.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
// Each says something else about the page.
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Out {
    ok: bool,
    kind: String,
    error: String,
    /// Why the round did not do what was asked; the page is still given.
    pub refused: Option<String>,
    /// The label of the page worked on.
    pub page: String,
    /// And of the one that opened it, while it is open.
    pub opener: Option<String>,
    /// The labels of the job's tabs as the round ended.
    pub tabs: Vec<String>,
    pub url: String,
    pub title: String,
    pub snapshot: String,
    /// The words of the page.
    pub text: String,
    /// The words of its main part.
    pub main: String,
    /// The same without menus, lists of other jobs and offers.
    pub clean: String,
    /// The page's `JobPosting` data, when it has some.
    pub data: Value,
    /// What the snapshot leaves out about form fields.
    pub fields: Vec<String>,
    /// It shows a password box.
    pub password: bool,
    /// It takes a file, shown or not.
    pub file: bool,
    /// A picture was written where it was asked for.
    pub pictured: bool,
    /// A small picture of what shows was written.
    pub glanced: bool,
    /// What each action of a `do` did, in their order.
    pub done: Vec<Done>,
    pub notes: Vec<String>,
}

/// One action of a `do`, and the field it was done to.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub(super) struct Done {
    pub ok: bool,
    /// The field's label, and the heading of the boxes it is one of.
    pub name: String,
    pub group: String,
    /// The type of its box, `one-time` for a code; for a press `opens` when it opens a list
    /// and `option` when it picks from one.
    pub kind: String,
    /// The shown text of what was picked from a list.
    pub chosen: String,
}

#[derive(Debug, Clone)]
pub(super) struct Ego {
    program: PathBuf,
}

fn runnable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The `PATH` of the user's login shell, which an app opened from the Dock does not have.
fn shell_path() -> Option<String> {
    let shell = std::env::var_os("SHELL")?;
    let (done, finished) = mpsc::channel();
    let mut child = Command::new(shell)
        .args(["-ilc", "/usr/bin/env"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    thread::spawn(move || {
        let mut said = String::new();
        let _ = stdout.read_to_string(&mut said);
        let _ = done.send(said);
    });
    let said = finished.recv_timeout(Duration::from_secs(4));
    if said.is_err() {
        end_group(child.id());
    }
    let _ = child.wait();
    said.ok()?
        .lines()
        .find_map(|line| line.strip_prefix("PATH=").map(str::to_owned))
}

/// Kills a process group. `kill` does it, since `unsafe` is denied here.
fn end_group(group: u32) {
    let _ = Command::new("/bin/kill")
        .args(["-KILL", &format!("-{group}")])
        .stderr(Stdio::null())
        .status();
}

fn failed(message: &str, details: impl Into<String>) -> AppError {
    AppError {
        details: Some(details.into()),
        ..AppError::new(ErrorCode::Io, message)
    }
}

/// Sends everything `pipe` gives, once it closes.
fn collect(pipe: impl Read + Send + 'static, done: mpsc::Sender<String>) {
    thread::spawn(move || {
        let mut said = Vec::new();
        let _ = pipe.take(MOST).read_to_end(&mut said);
        let _ = done.send(String::from_utf8_lossy(&said).into_owned());
    });
}

impl Ego {
    /// A stand-in, for tests.
    #[cfg(test)]
    pub fn at(program: PathBuf) -> Self {
        Self { program }
    }

    /// In `~/.local/bin`, where it installs itself, or on the login shell's `PATH`.
    pub fn find() -> Option<Self> {
        let usual = std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".local/bin/ego-browser"))
            .filter(|path| runnable(path));
        let program = usual.or_else(|| {
            std::env::split_paths(&shell_path()?)
                .map(|folder| folder.join("ego-browser"))
                .find(|path| runnable(path))
        })?;
        Some(Self { program })
    }

    /// [`Ego::round`], going on from a notice of an outward link to the page it names, before
    /// anyone reads it. The page is opened as the round opened its own, unfolding included.
    pub fn round_onward(
        &self,
        config: &Value,
        folder: &Path,
        halt: &Halt,
        onward: Onward,
    ) -> Result<Out, AppError> {
        let mut out = self.round(config.clone(), folder, halt)?;
        // A `do` only fills, and the rest open no page.
        let read = config["cmd"] == "read";
        if !read && config["cmd"] != "look" && config["cmd"] != "press" {
            return Ok(out);
        }
        for _ in 0..HOPS {
            let Some(link) = onward(&out.url, &out.text).filter(|_| out.refused.is_none()) else {
                break;
            };
            let mut next = config.clone();
            next["link"] = json!(link);
            // In the tab the notice is in, which a click may only just have opened.
            next["page"] = json!(out.page);
            next["opener"] = json!(out.opener);
            next["known"] = json!(out.tabs);
            if !read {
                next["cmd"] = json!("look");
                next["restart"] = json!(true);
            }
            out = self.round(next, folder, halt)?;
            out.notes.insert(
                0,
                "A notice of a link that leaves LinkedIn stood in the way; the link was opened."
                    .into(),
            );
        }
        Ok(out)
    }

    /// Runs one round as `config` says. `folder` is private to this work: the script watches it
    /// for the word to stop.
    pub fn round(&self, mut config: Value, folder: &Path, halt: &Halt) -> Result<Out, AppError> {
        let stop = folder.join("halt");
        config["halt"] = json!(stop);
        config["limit"] = json!(LIMIT.as_millis());
        let script = format!("const CFG = {config};\n{ROUND}");
        if halt.halted() {
            return Err(failed("Stopped.", ""));
        }
        let mut child = Command::new(&self.program)
            .arg("nodejs")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|e| failed("The browser could not be started.", e.to_string()))?;
        if let Some(mut stdin) = child.stdin.take() {
            thread::spawn(move || stdin.write_all(script.as_bytes()));
        }
        // ego-browser prints what a script logs on standard error; both are read, to be safe.
        let (done, printed) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            collect(stdout, done.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            collect(stderr, done);
        }
        let end = Instant::now() + LIMIT + Duration::from_secs(5);
        let late = loop {
            if child.try_wait().ok().flatten().is_some() {
                break false;
            }
            let late = Instant::now() >= end;
            if late || halt.halted() {
                // The script runs in the browser, so it is told first and given time to leave.
                let _ = std::fs::write(&stop, "");
                thread::sleep(Duration::from_millis(400));
                end_group(child.id());
                break late;
            }
            thread::sleep(Duration::from_millis(30));
        };
        let _ = child.wait();
        let mut said = String::new();
        for _ in 0..2 {
            said.push('\n');
            said.push_str(
                &printed
                    .recv_timeout(Duration::from_secs(2))
                    .unwrap_or_default(),
            );
        }
        if halt.halted() {
            return Err(failed("Stopped.", ""));
        }
        let out: Option<Out> = said
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix(MARK))
            .and_then(|json| serde_json::from_str(json).ok());
        let Some(out) = out else {
            // A page that takes too long is its own fault; a browser that says nothing is not.
            return Err(if late {
                AppError::not_found("The browser took too long over the page.")
            } else {
                failed(
                    "The browser did not answer. Open ego lite and try again.",
                    "no result from ego-browser",
                )
            });
        };
        match out.kind.as_str() {
            _ if out.ok => Ok(out),
            "user" => Err(AppError::validation(
                "The job's page is with you in the browser. Hand it back to Talaria there, or close it, then try again.",
            )),
            "gone" => Err(AppError::not_found("The page is no longer open.")),
            _ => Err(AppError {
                details: Some(out.error),
                ..AppError::validation("The browser ran into trouble with the page.")
            }),
        }
    }
}
