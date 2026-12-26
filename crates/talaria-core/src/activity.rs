//! The Activity database, `activity.db`: what changed, and the numbers companions gave.
//!
//! Its one lock is held only inside this file and never while a module or the listener runs.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode as Sqlite, OptionalExtension, Row, params};
use serde_json::Value;

use crate::{
    ActivityEntry, ActivityPage, ActivityState, AppError, Caller, ErrorCode, ItemRef, Note,
    UndoToken,
};

const FILE: &str = "activity.db";
const VERSION: i64 = 1;
const PAGE: usize = 50;
const BUSY: Duration = Duration::from_secs(1);
/// What the shell is filtered by, and called.
const SHELL: &str = "talaria";
const SHELL_NAME: &str = "Talaria";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS entry (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    module TEXT,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    detail TEXT NOT NULL,
    at TEXT NOT NULL,
    item_module TEXT,
    item_id TEXT,
    device_id TEXT NOT NULL,
    device TEXT NOT NULL,
    request TEXT,
    state TEXT NOT NULL,
    count INTEGER NOT NULL DEFAULT 1,
    undo TEXT,
    undone_at TEXT,
    result TEXT,
    error TEXT,
    hidden INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX IF NOT EXISTS entry_request ON entry (device_id, request)
    WHERE request IS NOT NULL;
CREATE INDEX IF NOT EXISTS entry_time ON entry (at, id);
PRAGMA user_version = 1;
";

const COLUMNS: &str = "id, module, kind, title, detail, at, item_module, item_id, device_id, \
                       device, state, count, undo, undone_at";

/// What is known of a change before it runs, or of something that already happened.
pub(crate) struct Draft {
    pub(crate) module: Option<String>,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) item: Option<ItemRef>,
}

/// What to do with a change that was asked for.
pub(crate) enum Begin<'a> {
    /// Run it, then say how it went.
    Run(Pending<'a>),
    /// It was made before under this number; here is what was answered, if that was kept.
    Made(Option<Value>),
}

/// A stored change that is running.
pub(crate) struct Pending<'a> {
    log: &'a Log,
    id: i64,
    /// Whether the companion may ask again.
    numbered: bool,
}

struct State {
    db: Option<Connection>,
    /// Entries whose change is running in this process.
    running: HashSet<i64>,
}

pub(crate) struct Log {
    state: Mutex<State>,
    finished: Condvar,
    /// Set when something was recovered, or could not be.
    pub(crate) notice: Option<String>,
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(BUSY)?;
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA secure_delete = ON")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > VERSION {
        return Err(damaged());
    }
    db.execute_batch(SCHEMA)?;
    db.prepare(&format!(
        "SELECT {COLUMNS}, request, result, error, hidden FROM entry"
    ))?;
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
fn set_aside(dir: &Path) -> std::io::Result<String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = format!("activity.damaged-{stamp}.db");
    let mut n = 1;
    while dir.join(&name).exists() {
        n += 1;
        name = format!("activity.damaged-{stamp}-{n}.db");
    }
    fs::rename(dir.join(FILE), dir.join(&name))?;
    for suffix in ["-wal", "-shm"] {
        let beside = dir.join(format!("{FILE}{suffix}"));
        if beside.exists() {
            fs::rename(beside, dir.join(format!("{name}{suffix}")))?;
        }
    }
    Ok(name)
}

fn open_or_replace(dir: &Path) -> (Option<Connection>, Option<String>) {
    let path = dir.join(FILE);
    let closed = |e: &dyn std::fmt::Display| {
        format!("Activity could not be opened ({e}), so nothing can be changed.")
    };
    match connect(&path) {
        Ok(db) => (Some(db), None),
        Err(e) if passing(&e) => (None, Some(closed(&e))),
        Err(_) => match set_aside(dir) {
            Err(e) => (None, Some(closed(&e))),
            Ok(name) => match connect(&path) {
                Ok(db) => (
                    Some(db),
                    Some(format!(
                        "Activity could not be read, so a new list was started. The old file was kept as {name}."
                    )),
                ),
                Err(e) => (None, Some(closed(&e))),
            },
        },
    }
}

fn unstorable(cause: impl std::fmt::Display) -> AppError {
    AppError::io(
        "Talaria could not record this, so nothing was changed.",
        cause,
    )
}

fn unreadable(cause: impl std::fmt::Display) -> AppError {
    AppError::io("Activity could not be read.", cause)
}

/// The answer when whether a change was made cannot be told.
pub(crate) fn unconfirmed() -> AppError {
    AppError::new(
        ErrorCode::Unconfirmed,
        "Your Mac did not confirm this. Check before trying again.",
    )
}

fn device_id(caller: &Caller) -> &str {
    caller.device_id.as_deref().unwrap_or_default()
}

fn insert(
    db: &Connection,
    draft: &Draft,
    caller: &Caller,
    at: &str,
    state: &str,
    request: Option<&str>,
) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO entry (module, kind, title, detail, at, item_module, item_id, device_id,
             device, request, state)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            draft.module,
            draft.kind,
            draft.title,
            draft.detail,
            at,
            draft.item.as_ref().map(|i| &i.module),
            draft.item.as_ref().map(|i| &i.id),
            device_id(caller),
            caller.device,
            request,
            state,
        ],
    )?;
    Ok(db.last_insert_rowid())
}

fn entry(row: &Row) -> rusqlite::Result<ActivityEntry> {
    let module: Option<String> = row.get(1)?;
    let item_module: Option<String> = row.get(6)?;
    let item_id: Option<String> = row.get(7)?;
    let state = match row.get::<_, String>(10)?.as_str() {
        "done" => ActivityState::Done,
        "failed" => ActivityState::Failed,
        "started" => ActivityState::Started,
        _ => ActivityState::Unconfirmed,
    };
    let token: Option<String> = row.get(12)?;
    Ok(ActivityEntry {
        id: row.get(0)?,
        undo: module
            .clone()
            .zip(token)
            .map(|(module, token)| UndoToken { module, token }),
        module,
        kind: row.get(2)?,
        title: row.get(3)?,
        detail: row.get(4)?,
        at: row.get(5)?,
        item: item_module
            .zip(item_id)
            .map(|(module, id)| ItemRef { module, id }),
        here: row.get::<_, String>(8)?.is_empty(),
        device: row.get(9)?,
        state,
        count: row.get(11)?,
        undone_at: row.get(13)?,
    })
}

/// Which entries a page holds.
#[derive(Default)]
pub(crate) struct Filter<'a> {
    pub(crate) before: Option<u32>,
    pub(crate) module: Option<&'a str>,
    pub(crate) device: Option<&'a str>,
    pub(crate) words: Option<&'a str>,
}

impl Log {
    /// Opens the database. What was running when Talaria last stopped is now unconfirmed.
    pub(crate) fn open(dir: &Path) -> Self {
        let (db, notice) = open_or_replace(dir);
        if let Some(db) = &db {
            // Left as they are if this fails: they read as unconfirmed all the same.
            let _ = db.execute(
                "UPDATE entry SET state = 'unconfirmed' WHERE state = 'started'",
                [],
            );
        }
        Self {
            state: Mutex::new(State {
                db,
                running: HashSet::new(),
            }),
            finished: Condvar::new(),
            notice,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` on the database, if there is one.
    fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        let state = self.state();
        let db = state.db.as_ref().ok_or("there is no database")?;
        work(db).map_err(|e| e.to_string())
    }

    /// Stores `draft` as started, or says that the caller's number has been seen: it then
    /// waits for a change still running, and runs nothing that may have been made.
    pub(crate) fn begin(
        &self,
        draft: &Draft,
        caller: &Caller,
        now: &str,
    ) -> Result<Begin<'_>, AppError> {
        let mut state = self.state();
        loop {
            let db = state.db.as_ref().ok_or_else(|| unstorable("no database"))?;
            forget_old(db, now).map_err(unstorable)?;
            let seen = match &caller.request {
                None => None,
                Some(request) => db
                    .query_row(
                        "SELECT id, state, result, error FROM entry
                         WHERE device_id = ?1 AND request = ?2",
                        params![device_id(caller), request],
                        |row| {
                            Ok((
                                row.get::<_, i64>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, Option<String>>(2)?,
                                row.get::<_, Option<String>>(3)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(unstorable)?,
            };
            let Some((id, how, result, error)) = seen else {
                let id = insert(db, draft, caller, now, "started", caller.request.as_deref())
                    .map_err(unstorable)?;
                state.running.insert(id);
                return Ok(Begin::Run(Pending {
                    log: self,
                    id,
                    numbered: caller.request.is_some(),
                }));
            };
            if how == "started" && state.running.contains(&id) {
                state = self
                    .finished
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            if let Some(error) = error.and_then(|e| serde_json::from_str::<AppError>(&e).ok()) {
                return Err(error);
            }
            return match how.as_str() {
                "done" | "failed" => Ok(Begin::Made(
                    result.and_then(|r| serde_json::from_str(&r).ok()),
                )),
                _ => Err(unconfirmed()),
            };
        }
    }

    /// Keeps something that has happened. A failure like the module's last one is counted
    /// on that entry instead.
    pub(crate) fn note(
        &self,
        module: Option<&str>,
        note: Note,
        caller: &Caller,
        now: &str,
    ) -> Result<(), AppError> {
        self.with(|db| {
            if note.failed {
                let last: Option<(i64, String, String, String)> = db
                    .query_row(
                        "SELECT id, kind, title, state FROM entry
                         WHERE module IS ?1 AND hidden = 0 ORDER BY at DESC, id DESC LIMIT 1",
                        params![module],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                    )
                    .optional()?;
                if let Some((id, kind, title, state)) = last
                    && kind == note.kind
                    && title == note.title
                    && state == "failed"
                {
                    db.execute(
                        "UPDATE entry SET count = count + 1, at = ?2, detail = ?3 WHERE id = ?1",
                        params![id, now, note.detail],
                    )?;
                    return Ok(());
                }
            }
            let state = if note.failed { "failed" } else { "done" };
            let draft = Draft {
                module: module.map(Into::into),
                kind: note.kind,
                title: note.title,
                detail: note.detail,
                item: note.item,
            };
            insert(db, &draft, caller, now, state, None).map(drop)
        })
        .map_err(|e| AppError::io("Talaria could not record this.", e))
    }

    /// Empties the list. For sample data that starts afresh.
    pub(crate) fn clear(&self) -> Result<(), AppError> {
        self.with(|db| db.execute("DELETE FROM entry", []).map(drop))
            .map_err(unstorable)
    }

    /// Withdraws the offer to undo: all of a module's, or one token.
    pub(crate) fn forget_tokens(&self, module: &str, token: Option<&str>) {
        // A token that stays is refused by the module when used, and cleared then.
        let _ = self.with(|db| {
            db.execute(
                "UPDATE entry SET undo = NULL WHERE module = ?1 AND (?2 IS NULL OR undo = ?2)",
                params![module, token],
            )
        });
    }

    /// The title of the entry that offers `token`.
    pub(crate) fn title_of(&self, undo: &UndoToken) -> Option<String> {
        self.with(|db| {
            db.query_row(
                "SELECT title FROM entry WHERE module = ?1 AND undo = ?2",
                params![undo.module, undo.token],
                |row| row.get(0),
            )
        })
        .ok()
    }

    /// The newest `limit` entries.
    pub(crate) fn recent(&self, limit: usize) -> Vec<ActivityEntry> {
        // Home shows the rest even when Activity cannot be read.
        self.with(|db| {
            db.prepare(&format!(
                "SELECT {COLUMNS} FROM entry WHERE hidden = 0 ORDER BY at DESC, id DESC"
            ))?
            .query_map([], entry)?
            .take(limit)
            .collect()
        })
        .unwrap_or_default()
    }

    /// One page. `modules` is every module's id and name, in the order shown.
    pub(crate) fn page(
        &self,
        filter: &Filter,
        modules: &[(&str, &str)],
    ) -> Result<ActivityPage, AppError> {
        let name_of = |id: Option<&str>| {
            id.and_then(|id| modules.iter().find(|m| m.0 == id))
                .map_or(SHELL_NAME, |m| m.1)
        };
        let words: Vec<String> = filter
            .words
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let matches = |e: &ActivityEntry| {
            let text = [&e.title, &e.detail, name_of(e.module.as_deref()), &e.device]
                .join("\n")
                .to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        self.with(|db| {
            // A cursor whose entry has since been removed still ends at its number.
            let mut statement = db.prepare(&format!(
                "SELECT {COLUMNS} FROM entry
                 WHERE hidden = 0
                   AND (?1 IS NULL OR COALESCE(module, '{SHELL}') = ?1)
                   AND (?2 IS NULL OR device = ?2)
                   AND (?3 IS NULL
                        OR (at, id) < (SELECT at, id FROM entry WHERE id = ?3)
                        OR (NOT EXISTS (SELECT 1 FROM entry WHERE id = ?3) AND id < ?3))
                 ORDER BY at DESC, id DESC"
            ))?;
            let rows =
                statement.query_map(params![filter.module, filter.device, filter.before], entry)?;
            let mut entries = Vec::new();
            let mut next = None;
            for row in rows {
                let row = row?;
                if !matches(&row) {
                    continue;
                }
                if entries.len() == PAGE {
                    next = entries.last().map(|e: &ActivityEntry| e.id);
                    break;
                }
                entries.push(row);
            }
            let distinct = |column: &str| -> rusqlite::Result<Vec<String>> {
                db.prepare(&format!(
                    "SELECT DISTINCT {column} FROM entry WHERE hidden = 0 ORDER BY 1"
                ))?
                .query_map([], |row| row.get(0))?
                .collect()
            };
            let mut used = distinct(&format!("COALESCE(module, '{SHELL}')"))?;
            used.sort_by_key(|id| {
                modules
                    .iter()
                    .position(|m| m.0 == id)
                    .unwrap_or(modules.len())
            });
            Ok(ActivityPage {
                entries,
                next,
                modules: used,
                devices: distinct("device")?,
            })
        })
        .map_err(unreadable)
    }
}

/// Stored answers are kept for seven days.
fn forget_old(db: &Connection, now: &str) -> rusqlite::Result<()> {
    const OLD: &str = "at < strftime('%Y-%m-%dT%H:%M', ?1, '-7 days')";
    db.execute(
        &format!("DELETE FROM entry WHERE hidden = 1 AND {OLD}"),
        [now],
    )?;
    db.execute(
        &format!(
            "UPDATE entry SET result = NULL, error = NULL
             WHERE (result IS NOT NULL OR error IS NOT NULL) AND {OLD}"
        ),
        [now],
    )?;
    Ok(())
}

impl Pending<'_> {
    /// Writes how the change went. It has happened either way, so a write that fails only
    /// leaves the entry to read as unconfirmed.
    fn finish(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<()>) {
        if let Err(e) = self.log.with(work) {
            eprintln!("Activity could not be completed: {e}");
        }
    }

    /// It was made. `answer` is kept for a companion that asks again.
    pub(crate) fn done(self, draft: &Draft, undo: Option<&str>, answer: Option<Value>) {
        let answer = answer.filter(|_| self.numbered).map(|a| a.to_string());
        self.finish(|db| {
            db.execute(
                "UPDATE entry SET state = 'done', title = ?2, detail = ?3, item_module = ?4,
                     item_id = ?5, undo = ?6, result = ?7 WHERE id = ?1",
                params![
                    self.id,
                    draft.title,
                    draft.detail,
                    draft.item.as_ref().map(|i| &i.module),
                    draft.item.as_ref().map(|i| &i.id),
                    undo,
                    answer,
                ],
            )
            .map(drop)
        });
    }

    /// It took another change back: that one is marked, and this one is not shown.
    pub(crate) fn undid(self, undo: &UndoToken, now: &str, answer: Option<Value>) {
        let answer = answer.map(|a| a.to_string());
        self.finish(|db| {
            db.execute(
                "UPDATE entry SET undone_at = ?3, undo = NULL WHERE module = ?1 AND undo = ?2",
                params![undo.module, undo.token, now],
            )?;
            if self.numbered {
                db.execute(
                    "UPDATE entry SET state = 'done', hidden = 1, result = ?2 WHERE id = ?1",
                    params![self.id, answer],
                )?;
            } else {
                db.execute("DELETE FROM entry WHERE id = ?1", [self.id])?;
            }
            Ok(())
        });
    }

    /// It did not work. A refusal means nothing happened, so no entry is left.
    pub(crate) fn failed(self, error: &AppError) {
        if error.is_callers() {
            self.finish(|db| {
                db.execute("DELETE FROM entry WHERE id = ?1", [self.id])
                    .map(drop)
            });
            return;
        }
        // Without the technical detail, which may quote what the module was working on.
        let kept = serde_json::to_string(&AppError::new(error.code, error.message.clone())).ok();
        self.finish(|db| {
            db.execute(
                "UPDATE entry SET state = 'failed', detail = ?2, error = ?3 WHERE id = ?1",
                params![self.id, error.message, kept],
            )
            .map(drop)
        });
    }

    /// The change was asked for but did not take, such as a module that would not start.
    pub(crate) fn fell_short(self, detail: &str) {
        self.finish(|db| {
            db.execute(
                "UPDATE entry SET state = 'failed', detail = ?2 WHERE id = ?1",
                params![self.id, detail],
            )
            .map(drop)
        });
    }

    /// A module's data was removed: its entries go, and this one stays to say so.
    pub(crate) fn removed(self, module: &str, draft: &Draft, answer: Option<Value>) {
        self.finish(|db| {
            db.execute(
                "DELETE FROM entry WHERE module = ?1 AND id != ?2 AND state != 'started'",
                params![module, self.id],
            )
            .map(drop)
        });
        self.done(draft, None, answer);
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // Kept, so that asking again under the same number never reads as success.
            let error = AppError::new(ErrorCode::Internal, "Something went wrong.");
            let kept = serde_json::to_string(&error).ok();
            self.finish(|db| {
                db.execute(
                    "UPDATE entry SET state = 'failed', error = ?2
                     WHERE id = ?1 AND state = 'started'",
                    params![self.id, kept],
                )
                .map(drop)
            });
        }
        self.log.state().running.remove(&self.id);
        self.log.finished.notify_all();
    }
}
