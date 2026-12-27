//! A file arriving, in parts: a paired device's request is limited. Once all are here it is
//! kept and waits for the queue.

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use talaria_core::AppError;

use crate::model::{State, Statement, Upload};
use crate::passwords::write_private;
use crate::run::Run;
use crate::store::Store;
use crate::text::{clean, day_and_month, hex};
use crate::types::MoneyFileInput;

const LARGEST: usize = 20 * 1024 * 1024;
/// Characters of base64 in one part.
const PART: usize = 700_000;
const PARTS: u32 = 40;
const MOST_WAITING: usize = 200;

/// A failure to write is told as a refusal, so that a full disk does not set the module aside.
fn no_room(e: std::io::Error) -> AppError {
    AppError {
        details: Some(e.to_string()),
        ..AppError::validation("That file could not be kept. Check the space left on the Mac.")
    }
}

/// Parts of files never finished are cleared away after a restart and a day.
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

fn extension(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    ["pdf", "csv", "xlsx", "xls"]
        .into_iter()
        .find(|e| lower.ends_with(&format!(".{e}")))
        .unwrap_or("file")
}

/// The whole file once every part is here.
fn gather(folder: &Path, parts: u32) -> Result<Option<Vec<u8>>, AppError> {
    let mut all = Vec::new();
    if (0..parts).any(|n| !folder.join(n.to_string()).is_file()) {
        return Ok(None);
    }
    for n in 0..parts {
        all.extend(fs::read(folder.join(n.to_string())).map_err(no_room)?);
        if all.len() > LARGEST {
            return Err(AppError::validation("A file can be 20 MB at most."));
        }
    }
    Ok(Some(all))
}

/// Keeps the file and puts it in the queue.
fn keep(run: &Run, store: &mut Store, name: &str, bytes: &[u8]) -> Result<(), AppError> {
    let hash = hex(&Sha256::digest(bytes));
    let same = store.data.statements.values().find(|s| s.hash == hash);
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
    let kept = format!("s{id}.{}", extension(name));
    write_private(&run.dir.join("files").join(&kept), bytes).map_err(no_room)?;
    let now = run.now();
    store.put_statement(Statement {
        id,
        file: clean(name.rsplit(['/', '\\']).next().unwrap_or_default(), 120),
        kept,
        hash,
        added: now.clone(),
        state: State::Waiting,
        since: now,
        answer: None,
        accounts: Vec::new(),
        forced: false,
        wrong: false,
        reason: String::new(),
        acts: Vec::new(),
    })
}

/// Takes one part. The same part twice changes nothing.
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
    run.with(|inner| {
        if inner
            .store
            .data
            .uploads
            .get(&upload)
            .is_some_and(|u| u.done)
        {
            return Ok(());
        }
        let folder = run.dir.join("uploads").join(&upload);
        write_private(&folder.join(input.part.to_string()), &bytes).map_err(no_room)?;
        let whole = gather(&folder, input.parts);
        let whole = match whole {
            Ok(None) => return Ok(()),
            Ok(Some(whole)) => whole,
            Err(e) => {
                let _ = fs::remove_dir_all(&folder);
                return Err(e);
            }
        };
        if inner.waiting().count() >= MOST_WAITING {
            return Err(AppError::validation(
                "200 files are waiting. Add more once some are read.",
            ));
        }
        if inner.reading.is_none() && inner.waiting().next().is_none() {
            inner.done = 0;
        }
        let kept = inner.store.atomic(|store| {
            keep(run, store, &input.name, &whole)?;
            store.put_upload(Upload {
                id: upload.clone(),
                done: true,
            })
        });
        let _ = fs::remove_dir_all(&folder);
        kept
    })?;
    run.wake();
    Ok(())
}
