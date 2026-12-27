//! The statement passwords: one file only the user can read, written only after what it goes
//! with is kept. A removed one stays in it, marked, so that removing can be taken back without a
//! password ever being anywhere else, and is deleted at the next start at latest.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use talaria_core::AppError;

use crate::store::failed;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Password {
    pub id: u64,
    pub name: String,
    #[serde(rename = "password")]
    pub secret: String,
    pub removed: bool,
    /// The last file it opened.
    pub opened: Option<String>,
}

fn path(dir: &Path) -> PathBuf {
    dir.join("passwords.json")
}

/// Writes a file only the user can read, whole or not at all.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(new, path)
}

const UNREADABLE: &str = "The saved passwords could not be read, so they are left as they \
                          are. Restart Talaria to start a new list.";

/// Every password on file. A file that is there and cannot be read is an error: it must not be
/// taken for an empty one and written over.
pub(crate) fn load(dir: &Path) -> Result<Vec<Password>, AppError> {
    let unreadable = || AppError::validation(UNREADABLE);
    match fs::read(path(dir)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(unreadable()),
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| unreadable()),
    }
}

/// The passwords to read with or to name: none where the file cannot be read.
pub(crate) fn all(dir: &Path) -> Vec<Password> {
    load(dir).unwrap_or_default()
}

/// At start: a damaged file is moved aside, and `true` says so; what was removed goes for good.
pub(crate) fn tidy(dir: &Path) -> Result<bool, AppError> {
    let Ok(bytes) = fs::read(path(dir)) else {
        return Ok(false);
    };
    let Ok(mut held) = serde_json::from_slice::<Vec<Password>>(&bytes) else {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let aside = dir.join(format!("passwords.damaged-{stamp}.json"));
        fs::rename(path(dir), aside).map_err(failed)?;
        return Ok(true);
    };
    if held.iter().any(|p| p.removed) {
        held.retain(|p| !p.removed);
        keep(dir, &held)?;
    }
    Ok(false)
}

pub(crate) fn keep(dir: &Path, passwords: &[Password]) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(passwords).map_err(failed)?;
    write_private(&path(dir), &bytes).map_err(failed)
}
