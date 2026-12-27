//! A repository: which folders may be read, what a run is held to, and what Talaria itself looks
//! up in one. See docs/modules/resume.md.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use talaria_core::{AiBounds, AppError};

use crate::number::{self, Num};

/// Files that hold keys, wherever they lie.
const SECRETS: [&str; 16] = [
    "**/.env*",
    "**/*.pem",
    "**/*.key",
    "**/*.p12",
    "**/*.pfx",
    "**/id_*",
    "**/.ssh/**",
    "**/.aws/**",
    "**/.gnupg/**",
    "**/*credentials*",
    "**/*secret*",
    "**/*.keychain*",
    "**/.npmrc",
    "**/.netrc",
    "**/.pypirc",
    "**/.git/config",
];

/// The repository's folder for what the user typed, such as `~/Code/orchard`.
pub(crate) fn folder(typed: &str, home: &Path, data: &Path) -> Result<PathBuf, AppError> {
    let typed = typed.trim();
    let refused = |why: &str| Err(AppError::validation(why.to_string()));
    let path = match typed.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if typed == "~" => home.to_path_buf(),
        None => PathBuf::from(typed),
    };
    if !path.is_absolute() {
        return refused("Give the folder's full path, or one starting with ~/.");
    }
    let (Ok(path), Ok(home)) = (path.canonicalize(), home.canonicalize()) else {
        return refused("There is no folder there.");
    };
    if !path.is_dir() {
        return refused("That is not a folder.");
    }
    let Ok(inside) = path.strip_prefix(&home) else {
        return refused("Choose a folder inside your home folder.");
    };
    let mut parts = inside.components().filter_map(|c| match c {
        Component::Normal(name) => name.to_str(),
        _ => None,
    });
    let Some(first) = parts.next() else {
        return refused("Choose the repository's own folder, not your whole home folder.");
    };
    let hidden = first.starts_with('.') || parts.any(|p| p.starts_with('.'));
    let system = ["Library", "Applications"].contains(&first);
    let own = data.canonicalize().is_ok_and(|d| {
        // Neither Talaria's own data nor a folder that holds it.
        let d = d.parent().map_or(d.clone(), Path::to_path_buf);
        path.starts_with(&d) || d.starts_with(&path)
    });
    if hidden || system || own {
        return refused("That folder is not one Resume reads. Choose a folder with your work.");
    }
    Ok(path)
}

/// One refused place. Signs that mean something in a rule stand for any one letter.
fn rule(path: &Path, dir: bool) -> String {
    let path: String = path
        .display()
        .to_string()
        .chars()
        .map(|c| if "()[]{}*?".contains(c) { '?' } else { c })
        .collect();
    let all = if dir { "/**" } else { "" };
    // A second slash makes it a path from the root.
    format!("Read(/{path}{all})")
}

/// What a run that reads `repo` is held to: it reads and searches, and nothing else. Rules can
/// only refuse, so everything beside the repository, from the root down, is refused by name, as
/// it stands now. Files that hold keys are refused inside it too.
pub fn bounds(repo: &Path, data: &Path) -> AiBounds {
    let mut blocked: Vec<String> = SECRETS.iter().map(|s| format!("Read({s})")).collect();
    blocked.push(rule(data, true));
    let mut inside = repo;
    while let Some(parent) = inside.parent() {
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            let path = entry.path();
            // A link that leads to the repository must not refuse it.
            let target = path.canonicalize().unwrap_or_else(|_| path.clone());
            if path != inside && !repo.starts_with(&target) {
                blocked.push(rule(&path, path.is_dir()));
            }
        }
        inside = parent;
    }
    AiBounds {
        tools: ["Read", "Glob", "Grep"].map(Into::into).into(),
        blocked,
    }
}

/// Runs `git` in `repo` with these arguments and no shell, for at most ten seconds. Nothing of the
/// repository's own settings may make it run a program.
fn git(repo: &Path, arguments: &[&str]) -> Option<String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "--no-pager",
            "-c",
            "log.showSignature=false",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut text = Vec::new();
        out.read_to_end(&mut text).map(|_| text)
    });
    let end = Instant::now() + Duration::from_secs(10);
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let text = reader.join().ok()?.ok()?;
    done.then(|| String::from_utf8_lossy(&text).into_owned())
}

/// Who wrote it and when, as far as git says.
pub(crate) fn history(repo: &Path) -> String {
    let log = git(
        repo,
        &["log", "-n", "30", "--date=short", "--format=%ad %an: %s"],
    );
    let first = git(repo, &["log", "--date=short", "--format=%ad"]);
    let Some(log) = log else {
        return String::new();
    };
    let first = first.unwrap_or_default();
    format!(
        "First commit {}, {} commits. The latest:\n{log}",
        first.lines().last().unwrap_or("unknown"),
        first.lines().count()
    )
}

/// The numbers standing in the repository's own files, within limits. Files with keys, links and
/// what was built or fetched are passed over.
pub(crate) fn numbers(repo: &Path) -> Vec<Num> {
    let mut found = Vec::new();
    let mut folders = vec![repo.to_path_buf()];
    let mut room = 4_000_000_u64;
    let mut files = 2_000_u32;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let secret = name.starts_with('.')
                || name.starts_with("id_")
                || ["secret", "credentials", ".pem", ".key", ".lock", "-lock."]
                    .iter()
                    .any(|s| name.contains(s));
            if secret || ["node_modules", "target", "vendor", "dist", "build"].contains(&&*name) {
                continue;
            }
            if kind.is_dir() {
                folders.push(entry.path());
                continue;
            }
            let size = entry.metadata().map_or(u64::MAX, |m| m.len());
            if !kind.is_file() || size > 200_000 || size > room || files == 0 {
                continue;
            }
            if let Ok(text) = fs::read_to_string(entry.path()) {
                room -= size;
                files -= 1;
                found.extend(number::numbers(&text));
            }
        }
        found.sort_by(|a, b| a.value.total_cmp(&b.value).then(a.kind.cmp(&b.kind)));
        found.dedup();
    }
    found
}
