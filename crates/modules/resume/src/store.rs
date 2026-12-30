//! `resume.db`: every thing as a row of JSON, and what can be undone.

use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use talaria_core::AppError;

use crate::model::{About, Delta, Record};

const VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS thing (
    n INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, id TEXT NOT NULL,
    data TEXT NOT NULL, UNIQUE (kind, id));
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS undo (n INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL);
";

pub(crate) struct Db(Connection);

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::io("Resume could not read or keep what it holds.", e)
}

fn connect(path: &Path) -> Result<Connection, rusqlite::Error> {
    let db = Connection::open(path)?;
    private(path);
    db.busy_timeout(Duration::from_secs(1))?;
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA secure_delete = ON; PRAGMA cache_size = -512")?;
    let sound: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if sound != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(db)
}

#[cfg(unix)]
pub(crate) fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
pub(crate) fn private(_path: &Path) {}

/// Whether the file may be fine and only out of reach for now.
fn passing(error: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode as Sqlite;
    matches!(
        error.sqlite_error_code(),
        Some(
            Sqlite::DatabaseBusy
                | Sqlite::DatabaseLocked
                | Sqlite::DiskFull
                | Sqlite::CannotOpen
                | Sqlite::PermissionDenied
                | Sqlite::SystemIoFailure
        )
    )
}

impl Db {
    /// Opens `resume.db`. A damaged one is moved aside, and `true` says so.
    pub fn open(dir: &Path) -> Result<(Self, bool), AppError> {
        fs::create_dir_all(dir).map_err(failed)?;
        let path = dir.join("resume.db");
        let (db, aside) = match connect(&path) {
            Ok(db) => (db, false),
            Err(e) if passing(&e) => return Err(failed(e)),
            Err(_) => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                fs::rename(&path, dir.join(format!("resume.damaged-{stamp}.db")))
                    .map_err(failed)?;
                for suffix in ["-wal", "-shm"] {
                    let _ = fs::remove_file(dir.join(format!("resume.db{suffix}")));
                }
                (connect(&path).map_err(failed)?, true)
            }
        };
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(failed)?;
        if version > VERSION {
            return Err(AppError::validation(
                "A newer Talaria wrote what Resume holds. Update Talaria to use it.",
            ));
        }
        db.execute_batch(SCHEMA).map_err(failed)?;
        db.pragma_update(None, "user_version", VERSION)
            .map_err(failed)?;
        // Undo tokens carry it, so one of a database set aside is nobody's here.
        let mark = RandomState::new().hash_one(SystemTime::now());
        db.execute(
            "INSERT OR IGNORE INTO meta VALUES ('mark', ?1)",
            [format!("{mark:016x}")],
        )
        .map_err(failed)?;
        Ok((Self(db), aside))
    }

    /// All of `work` is kept, or none of it.
    pub fn atomic<T>(&self, work: impl FnOnce() -> Result<T, AppError>) -> Result<T, AppError> {
        self.0.execute_batch("BEGIN").map_err(failed)?;
        let done = work().and_then(|value| {
            self.0.execute_batch("COMMIT").map_err(failed)?;
            Ok(value)
        });
        if done.is_err() {
            let _ = self.0.execute_batch("ROLLBACK");
        }
        done
    }

    pub fn raw(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
        let text: Option<String> = self
            .0
            .query_row(
                "SELECT data FROM thing WHERE kind = ?1 AND id = ?2",
                [kind, id],
                |r| r.get(0),
            )
            .optional()
            .map_err(failed)?;
        text.map(|t| serde_json::from_str(&t).map_err(failed))
            .transpose()
    }

    pub fn set_raw(&self, kind: &str, id: &str, value: Option<&Value>) -> Result<(), AppError> {
        match value {
            Some(value) => self.0.execute(
                "INSERT INTO thing (kind, id, data) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (kind, id) DO UPDATE SET data = ?3",
                params![kind, id, value.to_string()],
            ),
            None => self
                .0
                .execute("DELETE FROM thing WHERE kind = ?1 AND id = ?2", [kind, id]),
        }
        .map(drop)
        .map_err(failed)
    }

    pub fn find<T: Record>(&self, id: &str) -> Result<Option<T>, AppError> {
        self.raw(T::KIND, id)?
            .map(|v| serde_json::from_value(v).map_err(failed))
            .transpose()
    }

    /// As [`Self::find`], refusing what is not there.
    pub fn get<T: Record>(&self, id: &str) -> Result<T, AppError> {
        self.find(id)?
            .ok_or_else(|| AppError::not_found("That is not here any more."))
    }

    /// All of a sort, oldest first.
    pub fn all<T: Record>(&self) -> Result<Vec<T>, AppError> {
        let mut statement = self
            .0
            .prepare("SELECT data FROM thing WHERE kind = ?1 ORDER BY n")
            .map_err(failed)?;
        let rows = statement
            .query_map([T::KIND], |r| r.get::<_, String>(0))
            .map_err(failed)?;
        rows.map(|row| serde_json::from_str(&row.map_err(failed)?).map_err(failed))
            .collect()
    }

    pub fn put<T: Record>(&self, record: &T) -> Result<(), AppError> {
        let value = serde_json::to_value(record).map_err(failed)?;
        self.set_raw(T::KIND, record.id(), Some(&value))
    }

    pub fn delete<T: Record>(&self, id: &str) -> Result<(), AppError> {
        self.set_raw(T::KIND, id, None)
    }

    pub fn about(&self) -> Result<About, AppError> {
        Ok(self.find("about")?.unwrap_or_else(|| About {
            id: "about".into(),
            ..About::default()
        }))
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, AppError> {
        self.0
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(failed)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), AppError> {
        self.0
            .execute(
                "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
                [key, value],
            )
            .map(drop)
            .map_err(failed)
    }

    /// An id never given before, such as `h12`.
    pub fn new_id(&self, letter: char) -> Result<String, AppError> {
        let next = self
            .meta("next")?
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(1);
        self.set_meta("next", &(next + 1).to_string())?;
        Ok(format!("{letter}{next}"))
    }

    /// Keeps what can be taken back and returns its token.
    pub fn keep_undo(&self, changes: &[Delta]) -> Result<String, AppError> {
        let data = serde_json::to_string(changes).map_err(failed)?;
        self.0
            .execute("INSERT INTO undo (data) VALUES (?1)", [data])
            .map_err(failed)?;
        let n = self.0.last_insert_rowid();
        Ok(format!("u{n}.{}", self.mark()?))
    }

    pub fn mark(&self) -> Result<String, AppError> {
        Ok(self.meta("mark")?.unwrap_or_default())
    }

    /// The row of one of this database's own tokens.
    fn row(&self, token: &str) -> Result<Option<i64>, AppError> {
        let mark = self.mark()?;
        Ok(token
            .strip_prefix('u')
            .and_then(|t| t.split_once('.'))
            .filter(|t| t.1 == mark)
            .and_then(|t| t.0.parse().ok()))
    }

    /// The changes behind a token, if they are still kept.
    pub fn undo_of(&self, token: &str) -> Result<Option<Vec<Delta>>, AppError> {
        let Some(n) = self.row(token)? else {
            return Ok(None);
        };
        let data: Option<String> = self
            .0
            .query_row("SELECT data FROM undo WHERE n = ?1", [n], |r| r.get(0))
            .optional()
            .map_err(failed)?;
        data.map(|d| serde_json::from_str(&d).map_err(failed))
            .transpose()
    }

    pub fn set_undo(&self, token: &str, changes: Option<&[Delta]>) -> Result<(), AppError> {
        let Some(n) = self.row(token)? else {
            return Ok(());
        };
        match changes {
            Some(changes) => {
                let data = serde_json::to_string(changes).map_err(failed)?;
                self.0
                    .execute("UPDATE undo SET data = ?1 WHERE n = ?2", params![data, n])
            }
            None => self.0.execute("DELETE FROM undo WHERE n = ?1", [n]),
        }
        .map(drop)
        .map_err(failed)
    }
}
