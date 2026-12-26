//! API keys: one owner-only file per connection, written atomically. A key is never logged.

use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use talaria_core::AppError;

pub(crate) struct Keys {
    dir: PathBuf,
}

/// A typed key, trimmed; none when empty. It has to fit in a header.
pub(crate) fn usable(typed: &str) -> Result<Option<&str>, AppError> {
    let key = typed.trim();
    if !key.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err(AppError::validation(
            "That key has characters a key cannot have. Copy it again.",
        ));
    }
    Ok((!key.is_empty()).then_some(key))
}

impl Keys {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(crate) fn get(&self, connection: &str) -> Result<Option<String>, AppError> {
        match fs::read_to_string(self.file(connection)?) {
            Ok(text) => Ok(Some(text.trim().to_owned()).filter(|key| !key.is_empty())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AppError::io(
                "Could not read the saved key. Enter it again.",
                e,
            )),
        }
    }

    /// Saves the key, or removes it when there is none.
    pub(crate) fn set(&self, connection: &str, key: Option<&str>) -> Result<(), AppError> {
        let file = self.file(connection)?;
        let failed = |e: std::io::Error| AppError::io("Could not save the key. Try again.", e);
        let Some(key) = usable(key.unwrap_or_default())? else {
            return match fs::remove_file(file) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(failed(e)),
                _ => Ok(()),
            };
        };
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.dir)
            .map_err(failed)?;
        // A temporary file is owner-only from the start; renaming it never leaves half a key.
        let mut temporary = tempfile::NamedTempFile::new_in(&self.dir).map_err(failed)?;
        temporary.write_all(key.as_bytes()).map_err(failed)?;
        temporary.as_file().sync_all().map_err(failed)?;
        temporary.persist(file).map_err(|e| failed(e.error))?;
        Ok(())
    }

    /// Only the characters an id is made of, so it cannot name a file elsewhere.
    fn file(&self, connection: &str) -> Result<PathBuf, AppError> {
        let safe = (1..=128).contains(&connection.len())
            && connection
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !safe {
            return Err(AppError::validation(
                "That is not a connection Talaria knows.",
            ));
        }
        Ok(self.dir.join(connection))
    }
}
