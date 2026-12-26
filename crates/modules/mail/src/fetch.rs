//! Fetching what a mail does not carry: its images, and its files when asked for.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use rusqlite::OptionalExtension as _;
use talaria_core::AppError;

use crate::run::Run;
use crate::service::{Fault, Letter, Part};
use crate::types::{MailFilePart, MailFilePartInput};
use crate::{files, html, images, store};

const MOST_IMAGES: usize = 60;
const MOST_BYTES: usize = 8 * 1024 * 1024;
/// The most one picture may unpack to, its frames together, and all those of one mail.
const MOST_PIXELS: u64 = 40_000_000;
const ALL_PIXELS: u64 = 100_000_000;
const PART: u64 = 4 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Job {
    /// The images of a mail.
    Images(String),
    /// The content of a mail's part.
    Get(String, String),
    /// The same, then into Documents.
    Save(String, String),
}

/// Lines a job up, once. The lock is held by the caller. Files have a queue of their own, so
/// that slow images never hold one up.
pub(crate) fn queue(memory: &mut crate::run::Memory, job: Job) {
    if memory.busy.insert(job.clone()) {
        if matches!(job, Job::Images(_)) {
            memory.pictures.push_back(job);
        } else {
            memory.jobs.push_back(job);
        }
    }
}

/// The worker of images.
pub(crate) fn images_step(run: &Arc<Run>) -> Duration {
    let job = run.memory(|m| m.pictures.pop_front());
    step(run, job)
}

/// The worker of files.
pub(crate) fn files_step(run: &Arc<Run>) -> Duration {
    let job = run.memory(|m| m.jobs.pop_front());
    step(run, job)
}

fn step(run: &Run, job: Result<Option<Job>, AppError>) -> Duration {
    let Ok(Some(job)) = job else {
        return IDLE;
    };
    // Also after a fault, so that it can be asked for again.
    let done = Done(run, job.clone());
    match &job {
        Job::Images(mail) => pictures(run, mail),
        Job::Get(mail, part) => get(run, mail, part),
        Job::Save(mail, part) => save(run, mail, part),
    }
    drop(done);
    run.changed();
    Duration::ZERO
}

struct Done<'a>(&'a Run, Job);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        let _ = self.0.memory(|m| m.busy.remove(&self.1));
    }
}

/// The images of a mail that are fetched: not the trackers.
pub(crate) fn wanted(letter: &Letter) -> Vec<String> {
    let Some(html) = &letter.body.html else {
        return Vec::new();
    };
    html::references(html)
        .into_iter()
        .filter(|r| !r.tiny)
        .map(|r| r.key)
        .collect()
}

fn pictures(run: &Run, mail: &str) {
    let Ok(Some(letter)) = run.db(|db| store::one(db, mail)) else {
        return;
    };
    let held = run.db(|db| {
        let mut statement =
            db.prepare("SELECT key, length(data), pixels FROM image WHERE mail = ?1")?;
        statement
            .query_map([mail], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (r.get::<_, Option<i64>>(1)?, r.get::<_, i64>(2)?),
                ))
            })?
            .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()
    });
    let Ok(held) = held else {
        return;
    };
    let mut unpacked: u64 = held
        .values()
        .map(|(_, pixels)| u64::try_from(*pixels).unwrap_or(0))
        .sum();
    let mut total: usize = held
        .values()
        .filter_map(|(length, _)| length.as_ref())
        .map(|len| usize::try_from(*len).unwrap_or(0) / 4 * 3)
        .sum();
    // All of them together, however many and however slow.
    let end = Instant::now() + run.setup.pace.images;
    for (number, key) in wanted(&letter).into_iter().enumerate() {
        if run.stopped() {
            return;
        }
        if held.contains_key(&key) {
            continue;
        }
        let bytes = if number < MOST_IMAGES && total < MOST_BYTES && Instant::now() < end {
            picture(run, &letter, &key, end)
        } else {
            None
        };
        let mut size = 0;
        let data = bytes
            .filter(|b| b.len() <= images::MOST && total + b.len() <= MOST_BYTES)
            .and_then(|bytes| {
                let kind = images::kind(&bytes)?;
                let pixels = images::pixels(&bytes).filter(|&n| n <= MOST_PIXELS)?;
                if unpacked + pixels > ALL_PIXELS {
                    return None;
                }
                unpacked += pixels;
                size = i64::try_from(pixels).unwrap_or(i64::MAX);
                total += bytes.len();
                Some(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
            });
        let _ = run.db(|db| {
            db.execute(
                "INSERT OR REPLACE INTO image VALUES (?1, ?2, ?3, ?4)",
                (mail, &key, &data, size),
            )
        });
    }
}

fn picture(run: &Run, letter: &Letter, key: &str, end: Instant) -> Option<Vec<u8>> {
    if let Some(cid) = key.strip_prefix("cid:") {
        let part = letter
            .head
            .files
            .iter()
            .find(|p| p.cid.as_deref() == Some(cid) && p.size as usize <= images::MOST)?;
        return bytes(run, &letter.id, part).ok();
    }
    if run.service.local() {
        run.service.image(key)
    } else {
        images::fetch(key, &run.setup.reach, end)
    }
}

/// A part's content, from the mail itself or the mailbox.
fn bytes(run: &Run, mail: &str, part: &Part) -> Result<Vec<u8>, &'static str> {
    if let Some(data) = &part.data {
        return URL_SAFE_NO_PAD
            .decode(data.trim_end_matches('='))
            .map_err(|_| "Gmail sent something that could not be read.");
    }
    run.service.part(mail, part).map_err(Fault::reason)
}

fn find_in(run: &Run, mail: &str, part: &str) -> Option<(Part, String)> {
    let letter = run.db(|db| store::one(db, mail)).ok()??;
    let found = letter.head.files.into_iter().find(|p| p.id == part)?;
    Some((found, letter.thread))
}

fn find(run: &Run, mail: &str, part: &str) -> Option<Part> {
    find_in(run, mail, part).map(|(part, _)| part)
}

/// Makes sure the content of a part is on disk, noting why when it cannot be.
fn content(run: &Run, mail: &str, id: &str) -> Option<Vec<u8>> {
    let path = files::held(run.ctx.data_dir(), mail, id);
    if let Ok(bytes) = fs::read(&path) {
        return Some(bytes);
    }
    let part = find(run, mail, id)?;
    let got = bytes(run, mail, &part).and_then(|bytes| {
        // Written only while Mail runs, so nothing appears after its data was removed.
        run.memory(|_| files::write_private(&path, &bytes))
            .ok()
            .and_then(Result::ok)
            .map(|()| bytes)
            .ok_or("The file could not be kept.")
    });
    match got {
        Ok(bytes) => Some(bytes),
        Err(reason) => {
            mark(run, mail, id, None, Some(reason));
            None
        }
    }
}

fn mark(run: &Run, mail: &str, part: &str, saved: Option<&str>, failed: Option<&str>) {
    let _ = run.db(|db| {
        db.execute(
            "INSERT OR REPLACE INTO file VALUES (?1, ?2, ?3, ?4)",
            (mail, part, saved, failed),
        )
    });
}

/// Holds a file so that a phone or a browser can read it.
fn get(run: &Run, mail: &str, id: &str) {
    if let Some((part, thread)) = find_in(run, mail, id)
        && content(run, mail, id).is_some()
    {
        let name = files::clean_name(&part.name);
        run.note(
            "action",
            "Sent a file to a device",
            &name,
            Some(&thread),
            false,
        );
    }
}

fn save(run: &Run, mail: &str, id: &str) {
    let Some((part, thread)) = find_in(run, mail, id) else {
        return;
    };
    let name = files::clean_name(&part.name);
    let saved = content(run, mail, id).and_then(|bytes| {
        // Already there under the name it was saved as: asking twice saves once.
        let before = run.db(|db| {
            db.query_row(
                "SELECT saved FROM file WHERE mail = ?1 AND part = ?2 AND saved IS NOT NULL",
                (mail, id),
                |r| r.get::<_, String>(0),
            )
            .optional()
        });
        let same = before.ok().flatten().is_some_and(|name| {
            fs::read(run.setup.documents.join(name)).is_ok_and(|held| held == bytes)
        });
        if same {
            return Some(false);
        }
        keep(run, mail, &part, &bytes).ok().map(|()| true)
    });
    match saved {
        Some(true) => run.note("action", "Saved a file", &name, Some(&thread), false),
        Some(false) => {}
        None => {
            mark(run, mail, id, None, Some("The file could not be saved."));
            run.note(
                "action",
                "A file could not be saved",
                &name,
                Some(&thread),
                true,
            );
        }
    }
}

/// Puts a held file into Documents and remembers under which name. Under the lock, so that nothing
/// is written once Mail has stopped.
fn keep(run: &Run, mail: &str, part: &Part, bytes: &[u8]) -> Result<(), AppError> {
    let setup = &run.setup;
    run.with(|db, _| {
        let name = files::save(&setup.documents, &part.name, bytes, setup.mark.as_ref());
        if let Ok(name) = &name {
            db.execute(
                "INSERT OR REPLACE INTO file VALUES (?1, ?2, ?3, NULL)",
                (mail, &part.id, name),
            )?;
        }
        Ok(name)
    })?
    .map(drop)
    .map_err(|e| AppError::io("The file could not be saved.", e))
}

/// Drops the files of mails that are no longer held.
pub(crate) fn sweep(run: &Run, held: &[String]) {
    let keep: std::collections::HashSet<_> = held
        .iter()
        .map(|mail| files::folder(run.ctx.data_dir(), mail))
        .collect();
    let folders = fs::read_dir(run.ctx.data_dir().join("files"));
    for folder in folders.into_iter().flatten().flatten() {
        if !keep.contains(&folder.path()) {
            let _ = fs::remove_dir_all(folder.path());
        }
    }
}

/// One part of a held file, for a phone or a browser.
pub(crate) fn part(run: &Run, input: MailFilePartInput) -> Result<MailFilePart, AppError> {
    let MailFilePartInput {
        message,
        file,
        offset,
    } = input;
    let gone = || AppError::not_found("That file is not here yet.");
    let part = find(run, &message, &file).ok_or_else(gone)?;
    let path = files::held(run.ctx.data_dir(), &message, &file);
    // Not an error of the module's: it goes on.
    let failed = |e: std::io::Error| AppError {
        details: Some(e.to_string()),
        ..AppError::not_found("The file could not be read.")
    };
    let (chunk, size) = if let Ok(mut open) = File::open(&path) {
        let size = open.metadata().map_err(failed)?.len();
        open.seek(SeekFrom::Start(offset.into())).map_err(failed)?;
        let mut chunk = Vec::new();
        open.take(PART).read_to_end(&mut chunk).map_err(failed)?;
        (chunk, size)
    } else {
        part.data.as_ref().ok_or_else(gone)?;
        let all = bytes(run, &message, &part).map_err(|_| gone())?;
        let size = all.len() as u64;
        let chunk = all
            .into_iter()
            .skip(offset as usize)
            .take(usize::try_from(PART).unwrap_or(usize::MAX))
            .collect();
        (chunk, size)
    };
    let end = u64::from(offset) + chunk.len() as u64;
    Ok(MailFilePart {
        data: STANDARD.encode(chunk),
        next: u32::try_from(end).ok().filter(|_| end < size),
    })
}
