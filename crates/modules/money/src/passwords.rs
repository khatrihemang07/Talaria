//! The statement passwords: one file only the user can read. A removed one stays in it, marked,
//! so that removing can be taken back without a password ever being anywhere else.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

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

pub(crate) fn all(dir: &Path) -> Vec<Password> {
    fs::read(path(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub(crate) fn keep(dir: &Path, passwords: &[Password]) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(passwords).map_err(failed)?;
    write_private(&path(dir), &bytes).map_err(failed)
}
