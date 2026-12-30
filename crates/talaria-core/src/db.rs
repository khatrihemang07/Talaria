//! Opening the databases in the data folder: `activity.db` and `ai.db`. One that cannot be read is
//! moved aside and a new one started.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode as Sqlite};

const BUSY: Duration = Duration::from_secs(1);

/// What a database is, so it can be opened and, if need be, replaced.
pub(crate) struct Kind {
    /// Its file, without `.db`.
    pub(crate) file: &'static str,
    /// The newest version this Talaria reads.
    pub(crate) version: i64,
    /// Creates what is missing and sets `user_version`.
    pub(crate) schema: &'static str,
    /// Fails unless every column that is used is there.
    pub(crate) probe: &'static str,
    /// What the user calls it.
    pub(crate) name: &'static str,
    /// What follows when it cannot be opened.
    pub(crate) without: &'static str,
}

fn connect(path: &Path, kind: &Kind) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(BUSY)?;
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    // Both hold little, and SQLite would keep up to 2 MB of each in memory.
    db.execute_batch("PRAGMA secure_delete = ON; PRAGMA cache_size = -256")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > kind.version {
        return Err(damaged());
    }
    db.execute_batch(kind.schema)?;
    db.prepare(kind.probe)?;
    let check: String = db.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if check == "ok" {
        Ok(db)
    } else {
        Err(damaged())
    }
}

fn damaged() -> rusqlite::Error {
    rusqlite::Error::InvalidQuery
}

/// Whether the file may be fine and only out of reach for now.
fn passing(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(Sqlite::DatabaseBusy | Sqlite::DatabaseLocked | Sqlite::DiskFull)
    )
}

/// Renames the database and its companions out of the way.
fn set_aside(dir: &Path, file: &str) -> std::io::Result<String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = format!("{file}.damaged-{stamp}.db");
    let mut n = 1;
    while dir.join(&name).exists() {
        n += 1;
        name = format!("{file}.damaged-{stamp}-{n}.db");
    }
    fs::rename(dir.join(format!("{file}.db")), dir.join(&name))?;
    for suffix in ["-wal", "-shm"] {
        let beside = dir.join(format!("{file}.db{suffix}"));
        if beside.exists() {
            fs::rename(beside, dir.join(format!("{name}{suffix}")))?;
        }
    }
    Ok(name)
}

/// The database, if it can be had, and what the user should be told.
pub(crate) fn open_or_replace(dir: &Path, kind: &Kind) -> (Option<Connection>, Option<String>) {
    let path = dir.join(format!("{}.db", kind.file));
    let closed = |e: &dyn std::fmt::Display| {
        format!(
            "{} could not be opened ({e}), so {}.",
            kind.name, kind.without
        )
    };
    match connect(&path, kind) {
        Ok(db) => (Some(db), None),
        Err(e) if passing(&e) => (None, Some(closed(&e))),
        Err(_) => match set_aside(dir, kind.file) {
            Err(e) => (None, Some(closed(&e))),
            Ok(aside) => match connect(&path, kind) {
                Ok(db) => (
                    Some(db),
                    Some(format!(
                        "{} could not be read, so a new list was started. The old file was kept as {aside}.",
                        kind.name
                    )),
                ),
                Err(e) => (None, Some(closed(&e))),
            },
        },
    }
}
