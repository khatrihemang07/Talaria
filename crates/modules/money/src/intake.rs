//! A file arriving, in parts: a paired device's request is limited. Once all are here it is
//! kept and waits for the queue. The bytes are written, put together and hashed as they arrive,
//! with no lock on what is held; only keeping the finished file takes it.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use talaria_core::{AppError, ErrorCode};

use crate::ids::Id;

use crate::model::{State, Statement, Upload};
use crate::passwords::write_private;
use crate::run::Run;
use crate::store::Store;
use crate::text::{clean, day_and_month, hex};
use crate::types::MoneyFileInput;

pub(crate) const LARGEST: usize = 20 * 1024 * 1024;
/// Characters of base64 in one part.
const PART: usize = 700_000;
const PARTS: u32 = 40;
const MOST_WAITING: usize = 200;
/// Files begun and not finished, and what their parts come to together.
const MOST_HALF: usize = 10;
const MOST_HALF_BYTES: u64 = 60_000_000;

/// A failure to write is told as a refusal, so that a full disk does not set the module aside.
fn no_room(e: std::io::Error) -> AppError {
    AppError {
        details: Some(e.to_string()),
        ..AppError::validation("That file could not be kept. Check the space left on the Mac.")
    }
}

/// How far the parts of one file have been put together.
#[derive(Default)]
struct Half {
    next: u32,
    hash: Sha256,
    size: usize,
}

/// The files being put together. Lost with a restart: the parts on disk are read again.
#[derive(Default)]
pub(crate) struct Halves(Mutex<HashMap<String, Half>>);

/// A whole file, on disk.
pub(crate) struct Whole {
    file: PathBuf,
    hash: String,
}

/// Parts of files never finished are cleared away after a day.
pub(crate) fn clear_old(dir: &Path) {
    let old = |p: &PathBuf| {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|e| e.as_secs() > 86_400))
    };
    for entry in fs::read_dir(dir.join("uploads"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if old(&entry.path()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// How many files are half sent, and the bytes of their parts.
fn half_sent(dir: &Path) -> (usize, u64) {
    let folders = fs::read_dir(dir.join("uploads"))
        .into_iter()
        .flatten()
        .flatten();
    folders.fold((0, 0), |(count, size), folder| {
        let parts = fs::read_dir(folder.path()).into_iter().flatten().flatten();
        let bytes: u64 = parts
            .filter(|p| p.file_name() != "whole")
            .filter_map(|p| Some(p.metadata().ok()?.len()))
            .sum();
        (count + 1, size + bytes)
    })
}

fn extension(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    ["pdf", "csv", "xlsx", "xls"]
        .into_iter()
        .find(|e| lower.ends_with(&format!(".{e}")))
        .unwrap_or("file")
}

/// Adds the parts that now follow on. The whole file once the last one has.
fn gather(half: &mut Half, folder: &Path, parts: u32) -> Result<Option<Whole>, AppError> {
    let file = folder.join("whole");
    if half.next == 0 {
        let _ = fs::remove_file(&file);
    }
    while half.next < parts && folder.join(half.next.to_string()).is_file() {
        let bytes = fs::read(folder.join(half.next.to_string())).map_err(no_room)?;
        half.size += bytes.len();
        if half.size > LARGEST {
            return Err(AppError::validation("A file can be 20 MB at most."));
        }
        let mut whole = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&file)
            .map_err(no_room)?;
        whole.write_all(&bytes).map_err(no_room)?;
        half.hash.update(&bytes);
        half.next += 1;
        if half.next == parts {
            whole.sync_all().map_err(no_room)?;
        }
    }
    Ok((half.next == parts).then(|| Whole {
        file,
        hash: hex(&half.hash.clone().finalize()),
    }))
}

/// Keeps the file and puts it in the queue.
fn keep(run: &Run, store: &mut Store, name: &str, whole: &Whole) -> Result<(), AppError> {
    let same = store
        .data
        .statements
        .values()
        .find(|s| s.hash == whole.hash);
    if let Some(s) = same
        && !matches!(s.state, State::Removed | State::LeftOut | State::Failed)
    {
        return Err(AppError::validation(format!(
            "That file was already added, on {}.",
            day_and_month(&s.added)
        )));
    }
    // One taken out or not read starts over under its old number, so that what was chosen
    // about its transactions holds.
    let again = same.cloned();
    let id = match &again {
        Some(s) => s.id,
        None => store.next()?,
    };
    let kept = format!("{}.{}", Id::Statement(id), extension(name));
    let files = run.dir.join("files");
    fs::create_dir_all(&files).map_err(no_room)?;
    fs::rename(&whole.file, files.join(&kept)).map_err(no_room)?;
    let now = run.now();
    store.put_statement(Statement {
        id,
        file: clean(name.rsplit(['/', '\\']).next().unwrap_or_default(), 120),
        kept,
        hash: whole.hash.clone(),
        added: now.clone(),
        state: State::Waiting,
        since: now,
        answer: None,
        accounts: Vec::new(),
        forced: false,
        wrong: false,
        trying: false,
        asker: run.ctx.asker(),
        reason: String::new(),
        acts: Vec::new(),
    })
}

/// Puts a file that came whole on disk, to be kept. No lock is needed.
pub(crate) fn stage(dir: &Path, bytes: &[u8]) -> Result<Whole, AppError> {
    let hash = hex(&Sha256::digest(bytes));
    let file = dir.join("uploads").join("mail").join("whole");
    write_private(&file, bytes).map_err(no_room)?;
    Ok(Whole { file, hash })
}

/// Keeps a file that Mail handed over. One already here, however it stands, passes in silence:
/// `false` then.
pub(crate) fn keep_fetched(
    run: &Run,
    store: &mut Store,
    name: &str,
    whole: &Whole,
) -> Result<bool, AppError> {
    if store.data.statements.values().any(|s| s.hash == whole.hash) {
        return Ok(false);
    }
    keep(run, store, name, whole)?;
    Ok(true)
}

/// Keeps a whole file, unless it is refused.
fn take(run: &Run, name: &str, upload: &str, whole: &Whole) -> Result<(), AppError> {
    run.with(|inner| {
        if inner.waiting().count() >= MOST_WAITING {
            return Err(AppError::validation(
                "200 files are waiting. Add more once some are read.",
            ));
        }
        if inner.reading.is_none() && inner.waiting().next().is_none() {
            inner.done = 0;
        }
        inner.store.atomic(|store| {
            keep(run, store, name, whole)?;
            store.put_upload(Upload {
                id: upload.into(),
                done: true,
                refused: None,
            })
        })
    })
}

/// Takes one part. The same part twice changes nothing, and a file once refused stays refused.
pub(crate) fn add(run: &Run, input: MoneyFileInput) -> Result<(), AppError> {
    let bad = || AppError::validation("That file was not sent properly. Add it again.");
    if input.upload.is_empty()
        || input.upload.len() > 100
        || input.parts == 0
        || input.parts > PARTS
        || input.part >= input.parts
        || input.data.len() > PART
    {
        return Err(bad());
    }
    let bytes = STANDARD.decode(input.data.as_bytes()).map_err(|_| bad())?;
    let upload = hex(&Sha256::digest(input.upload.as_bytes())[..16]);
    let before = run.with(|inner| Ok(inner.store.data.uploads.get(&upload).cloned()))?;
    if let Some(before) = before.filter(|u| u.done) {
        return before
            .refused
            .map_or(Ok(()), |why| Err(AppError::validation(why)));
    }
    clear_old(&run.dir);
    let folder = run.dir.join("uploads").join(&upload);
    let part = folder.join(input.part.to_string());
    if !part.is_file() {
        let (files, size) = half_sent(&run.dir);
        let new = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if (!folder.exists() && files >= MOST_HALF) || size.saturating_add(new) > MOST_HALF_BYTES {
            return Err(AppError::validation(
                "Too many files are half sent. Try again later.",
            ));
        }
        write_private(&part, &bytes).map_err(no_room)?;
    }
    let mut halves = run.halves.0.lock().unwrap_or_else(PoisonError::into_inner);
    let half = halves.entry(upload.clone()).or_default();
    let done = match gather(half, &folder, input.parts) {
        Ok(None) => return Ok(()),
        Ok(Some(whole)) => take(run, &input.name, &upload, &whole),
        Err(e) => Err(e),
    };
    halves.remove(&upload);
    // A full disk may pass: only a refusal is remembered.
    let refused = match &done {
        Err(e) if e.code == ErrorCode::Validation && e.details.is_none() => Some(e.message.clone()),
        _ => None,
    };
    let _ = fs::remove_dir_all(&folder);
    if refused.is_some() {
        run.with(|inner| {
            inner.store.atomic(|store| {
                store.put_upload(Upload {
                    id: upload.clone(),
                    done: true,
                    refused,
                })
            })
        })?;
    }
    done?;
    run.wake();
    Ok(())
}
