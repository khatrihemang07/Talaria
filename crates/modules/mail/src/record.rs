//! `record.db`: what Mail keeps beside a conversation. Gmail does not hold it and it outlives the
//! mail, so it is a file of its own, which disconnecting spares. It is attached to the connection
//! of `mail.db`, so one lock covers both and one change can touch both.
//!
//! Everything in it is kept by the mailbox's address: another address sees nothing of it.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use rusqlite::{Connection, ErrorCode as Sqlite, OpenFlags, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use talaria_core::{AppError, ErrorCode};

pub(crate) const FILE: &str = "record.db";
const VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS folder (
    address TEXT NOT NULL, id TEXT NOT NULL, parent TEXT NOT NULL, name TEXT NOT NULL,
    about TEXT NOT NULL, icon TEXT NOT NULL, form TEXT NOT NULL, folded INTEGER NOT NULL,
    hidden INTEGER NOT NULL, position INTEGER NOT NULL, merged TEXT,
    PRIMARY KEY (address, id));
CREATE TABLE IF NOT EXISTS record (
    address TEXT NOT NULL, thread TEXT NOT NULL,
    sender TEXT NOT NULL DEFAULT '', domain TEXT NOT NULL DEFAULT '',
    at INTEGER NOT NULL DEFAULT 0, section TEXT,
    headline TEXT NOT NULL DEFAULT '', detail TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '', facts TEXT NOT NULL DEFAULT '[]',
    who TEXT NOT NULL DEFAULT '', sort TEXT NOT NULL DEFAULT '', need TEXT,
    state TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '', thing TEXT,
    how TEXT NOT NULL DEFAULT '', mail TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 0, application TEXT, day TEXT,
    done INTEGER NOT NULL DEFAULT 0, dropped INTEGER NOT NULL DEFAULT 0,
    trashed INTEGER NOT NULL DEFAULT 0, offer TEXT,
    moment TEXT NOT NULL DEFAULT '', questions TEXT NOT NULL DEFAULT '[]',
    direction TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (address, thread));
CREATE TABLE IF NOT EXISTS said (
    n INTEGER PRIMARY KEY AUTOINCREMENT, address TEXT NOT NULL, thread TEXT NOT NULL,
    who TEXT NOT NULL, text TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS correction (
    address TEXT NOT NULL, sender TEXT NOT NULL, shape TEXT NOT NULL, section TEXT NOT NULL,
    PRIMARY KEY (address, sender, shape));
CREATE TABLE IF NOT EXISTS ignored (
    address TEXT NOT NULL, company TEXT NOT NULL, since INTEGER NOT NULL, why TEXT NOT NULL,
    PRIMARY KEY (address, company));
CREATE TABLE IF NOT EXISTS thing (
    address TEXT NOT NULL, id TEXT NOT NULL, kind TEXT NOT NULL, key TEXT NOT NULL,
    title TEXT NOT NULL, who TEXT NOT NULL, steps TEXT NOT NULL, state TEXT NOT NULL,
    PRIMARY KEY (address, id), UNIQUE (address, kind, key));
CREATE TABLE IF NOT EXISTS quiet (
    address TEXT NOT NULL, sender TEXT NOT NULL, PRIMARY KEY (address, sender));
CREATE TABLE IF NOT EXISTS icon (domain TEXT PRIMARY KEY, picture BLOB, asked INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS flag (
    address TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (address, key));
";

/// Makes the file sound and ready, then attaches it to `db`. A damaged one is moved aside, and
/// `true` says so.
pub(crate) fn attach(db: &Connection, dir: &Path) -> Result<bool, AppError> {
    let path = dir.join(FILE);
    // Made by a later version: left as it is, for that version to open.
    if version_of(&path).is_some_and(|v| v > VERSION) {
        return Err(AppError::new(
            ErrorCode::Prerequisite,
            "Mail's records were made by a newer Talaria. Update Talaria to open them.",
        ));
    }
    let failed = |e| crate::run::unreadable(e);
    let damaged = match prepare(&path) {
        Ok(()) => false,
        Err(e) => {
            if !path.exists() || !damaged_by(&e) {
                return Err(failed(e));
            }
            let aside = free_name(dir, &format!("{FILE}.damaged"));
            for suffix in ["", "-wal", "-shm"] {
                let _ = fs::rename(
                    dir.join(format!("{FILE}{suffix}")),
                    dir.join(format!("{aside}{suffix}")),
                );
            }
            prepare(&path).map_err(failed)?;
            true
        }
    };
    db.execute("ATTACH DATABASE ?1 AS rec", [path.to_string_lossy()])
        .map_err(failed)?;
    db.query_row("PRAGMA rec.secure_delete = ON", [], |_| Ok(()))
        .map_err(failed)?;
    db.pragma_update(Some("rec"), "cache_size", -512)
        .map_err(failed)?;
    Ok(damaged)
}

/// A name in `dir` that nothing has, so that no file set aside or copied overwrites another.
fn free_name(dir: &Path, name: &str) -> String {
    let mut free = name.to_string();
    let mut n = 1;
    while dir.join(&free).exists() {
        n += 1;
        free = format!("{name}-{n}");
    }
    free
}

/// The version a file says it is, where it can be read.
fn version_of(path: &Path) -> Option<i64> {
    // Read only, a file in WAL mode with nothing beside it does not open.
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    let db = Connection::open_with_flags(path, flags).ok()?;
    db.query_row("PRAGMA user_version", [], |r| r.get(0)).ok()
}

fn prepare(path: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(path)?;
    crate::store::private(path);
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    let sound: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if sound != "ok" || !(0..=VERSION).contains(&version) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let made: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name = 'record'",
        [],
        |r| r.get(0),
    )?;
    // An older file is copied, then brought up to date in one change.
    if made > 0 && version < VERSION {
        let dir = path.parent().unwrap_or(Path::new("."));
        let copy = dir.join(free_name(dir, &format!("{FILE}.v{version}")));
        db.execute("VACUUM INTO ?1", [copy.to_string_lossy()])?;
        crate::store::private(&copy);
    }
    // Nothing is written to a file that is up to date, so that one another holds for a moment
    // still opens.
    let change = db.unchecked_transaction()?;
    change.execute_batch(SCHEMA)?;
    // Columns a file made before them does not have.
    for (name, kind) in [
        ("moment", "TEXT NOT NULL DEFAULT ''"),
        ("questions", "TEXT NOT NULL DEFAULT '[]'"),
        ("direction", "TEXT NOT NULL DEFAULT ''"),
    ] {
        let has: i64 = change.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('record') WHERE name = ?1",
            [name],
            |r| r.get(0),
        )?;
        if has == 0 {
            change.execute_batch(&format!("ALTER TABLE record ADD COLUMN {name} {kind}"))?;
        }
    }
    if version != VERSION {
        change.pragma_update(None, "user_version", VERSION)?;
    }
    change.commit()
}

/// Whether the file itself is at fault. One that is busy, or that there is no room to write,
/// is not set aside: what it holds cannot be had again.
fn damaged_by(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::InvalidQuery)
        || matches!(
            e.sqlite_error_code(),
            Some(Sqlite::DatabaseCorrupt | Sqlite::NotADatabase)
        )
}

fn json<T: serde::de::DeserializeOwned + Default>(text: Option<String>) -> T {
    text.and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn text<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// What a conversation asks of the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub(crate) struct Need {
    /// `job`, `money`, `person` or `news`.
    pub why: String,
    /// What is asked.
    pub say: String,
    /// The day, or the day and time, it is asked by.
    #[specta(optional)]
    #[serde(default)]
    pub by: Option<String>,
}

/// What AI read of a job application.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub(crate) struct Application {
    pub kind: String,
    pub company: String,
    pub title: String,
    pub number: String,
    /// The sentence of the mail that shows it.
    pub sentence: String,
}

/// One conversation's record.
#[derive(Debug, Clone, Default)]
pub(crate) struct Record {
    pub thread: String,
    pub sender: String,
    pub domain: String,
    /// When the newest mail it was read from was received, to the second.
    pub at: i64,
    /// None: unsure.
    pub section: Option<String>,
    pub headline: String,
    pub detail: String,
    pub summary: String,
    pub facts: Vec<(String, String)>,
    pub who: String,
    /// The subject's shape; with `sender` the sort of mail a correction applies to.
    pub sort: String,
    pub need: Option<Need>,
    pub state: String,
    /// The user's words for why it was dropped.
    pub reason: String,
    pub thing: Option<String>,
    /// `rule`, `ai`, `user`, or empty when nobody has placed it.
    pub how: String,
    /// The newest mail it was read from; empty when it is still to be read.
    pub mail: String,
    pub version: u32,
    pub application: Option<Application>,
    /// The day the thing it is about happens, after which a trip is over.
    pub day: Option<String>,
    pub done: bool,
    pub dropped: bool,
    /// Gmail no longer shows it: in the trash, spam or gone.
    pub trashed: bool,
    /// A company the user spoke against, whom they are offered to ignore.
    pub offer: Option<String>,
    pub moment: String,
    pub questions: Vec<String>,
    /// Of a payment: `out`, `in`, or empty.
    pub direction: String,
}

const COLUMNS: &str = "thread, sender, domain, at, section, headline, detail, summary, facts, who, \
    sort, need, state, reason, thing, how, mail, version, application, day, done, dropped, \
    trashed, offer, moment, questions, direction";

fn record(r: &Row) -> rusqlite::Result<Record> {
    Ok(Record {
        thread: r.get(0)?,
        sender: r.get(1)?,
        domain: r.get(2)?,
        at: r.get(3)?,
        section: r.get(4)?,
        headline: r.get(5)?,
        detail: r.get(6)?,
        summary: r.get(7)?,
        facts: json(r.get(8)?),
        who: r.get(9)?,
        sort: r.get(10)?,
        need: json(r.get(11)?),
        state: r.get(12)?,
        reason: r.get(13)?,
        thing: r.get(14)?,
        how: r.get(15)?,
        mail: r.get(16)?,
        version: r.get(17)?,
        application: json(r.get(18)?),
        day: r.get(19)?,
        done: r.get(20)?,
        dropped: r.get(21)?,
        trashed: r.get(22)?,
        offer: r.get(23)?,
        moment: r.get(24)?,
        questions: json(r.get(25)?),
        direction: r.get(26)?,
    })
}

/// Every record of an address.
pub(crate) fn all(db: &Connection, address: &str) -> rusqlite::Result<Vec<Record>> {
    let sql = format!("SELECT {COLUMNS} FROM record WHERE address = ?1");
    let mut statement = db.prepare(&sql)?;
    let found = statement.query_map([address], record)?;
    found.collect()
}

/// The records of what is held, and of those whose mail is gone only what asks something or is
/// part of a thing.
pub(crate) fn shown(db: &Connection, address: &str) -> rusqlite::Result<Vec<Record>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM record WHERE address = ?1 AND (need IS NOT NULL
         OR thing IS NOT NULL OR thread IN (SELECT thread FROM mail))"
    );
    let mut statement = db.prepare(&sql)?;
    let found = statement.query_map([address], record)?;
    found.collect()
}

/// The newest mail each conversation was read from, and nothing else of the records.
pub(crate) fn read_to(db: &Connection, address: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let mut statement = db.prepare("SELECT thread, mail FROM record WHERE address = ?1")?;
    let found = statement.query_map([address], |r| Ok((r.get(0)?, r.get(1)?)))?;
    found.collect()
}

pub(crate) fn one(
    db: &Connection,
    address: &str,
    thread: &str,
) -> rusqlite::Result<Option<Record>> {
    let sql = format!("SELECT {COLUMNS} FROM record WHERE address = ?1 AND thread = ?2");
    db.query_row(&sql, [address, thread], record).optional()
}

/// Every conversation recorded of a thing, those out of sight too.
pub(crate) fn of_thing(
    db: &Connection,
    address: &str,
    thing: &str,
) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        db.prepare("SELECT thread FROM record WHERE address = ?1 AND thing = ?2 ORDER BY at")?;
    let found = statement.query_map([address, thing], |r| r.get(0))?;
    found.collect()
}

/// Writes a record whole. There is one for a conversation, so it is never in two places.
pub(crate) fn put(db: &Connection, address: &str, r: &Record) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT OR REPLACE INTO record (address, {COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, \
         ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, \
         ?26, ?27, ?28)"
    );
    db.execute(
        &sql,
        params![
            address,
            r.thread,
            r.sender,
            r.domain,
            r.at,
            r.section,
            r.headline,
            r.detail,
            r.summary,
            text(&r.facts),
            r.who,
            r.sort,
            r.need.as_ref().map(text),
            r.state,
            r.reason,
            r.thing,
            r.how,
            r.mail,
            r.version,
            r.application.as_ref().map(text),
            r.day,
            r.done,
            r.dropped,
            r.trashed,
            r.offer,
            r.moment,
            text(&r.questions),
            r.direction,
        ],
    )?;
    Ok(())
}

pub(crate) fn flag(db: &Connection, address: &str, key: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT value FROM flag WHERE address = ?1 AND key = ?2",
        [address, key],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn set_flag(
    db: &Connection,
    address: &str,
    key: &str,
    value: Option<&str>,
) -> rusqlite::Result<()> {
    match value {
        Some(value) => db.execute(
            "INSERT OR REPLACE INTO flag VALUES (?1, ?2, ?3)",
            [address, key, value],
        ),
        None => db.execute(
            "DELETE FROM flag WHERE address = ?1 AND key = ?2",
            [address, key],
        ),
    }?;
    Ok(())
}

/// Whether the user turned sorting on: until then nothing of it shows outside `sorting`.
pub(crate) fn sorting(db: &Connection, address: &str) -> rusqlite::Result<bool> {
    Ok(flag(db, address, "sorting")?.as_deref() == Some("on"))
}

/// The section a correction names for a sort of mail.
pub(crate) fn correction(
    db: &Connection,
    address: &str,
    sender: &str,
    shape: &str,
) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT section FROM correction WHERE address = ?1 AND sender = ?2 AND shape = ?3",
        [address, sender, shape],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn set_correction(
    db: &Connection,
    address: &str,
    sender: &str,
    shape: &str,
    section: Option<&str>,
) -> rusqlite::Result<()> {
    match section {
        Some(section) => db.execute(
            "INSERT OR REPLACE INTO correction VALUES (?1, ?2, ?3, ?4)",
            [address, sender, shape, section],
        ),
        None => db.execute(
            "DELETE FROM correction WHERE address = ?1 AND sender = ?2 AND shape = ?3",
            [address, sender, shape],
        ),
    }?;
    Ok(())
}

/// Companies whose records no longer need the user, in lower case.
pub(crate) fn ignored(db: &Connection, address: &str) -> rusqlite::Result<Vec<String>> {
    let mut statement = db.prepare("SELECT company FROM ignored WHERE address = ?1")?;
    let found = statement.query_map([address], |r| r.get::<_, String>(0))?;
    found.map(|c| c.map(|c| c.to_lowercase())).collect()
}

/// Whether a sender's mail is never to be given to AI.
pub(crate) fn quiet(db: &Connection, address: &str, sender: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT COUNT(*) FROM quiet WHERE address = ?1 AND sender = ?2",
        [address, &sender.to_lowercase()],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
}

/// The senders whose mail is never to be given to AI, in order.
pub(crate) fn all_quiet(db: &Connection, address: &str) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        db.prepare("SELECT sender FROM quiet WHERE address = ?1 ORDER BY sender")?;
    let found = statement.query_map([address], |r| r.get(0))?;
    found.collect()
}

/// One line of the talk about a conversation.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub(crate) struct MailSaid {
    /// `you` or `talaria`.
    pub who: String,
    pub text: String,
}

pub(crate) fn said(
    db: &Connection,
    address: &str,
    thread: &str,
) -> rusqlite::Result<Vec<MailSaid>> {
    // What was said of any conversation of a thing is said of the thing.
    let mut statement = db.prepare(
        "SELECT who, text FROM said WHERE address = ?1 AND (thread = ?2 OR thread IN (
             SELECT thread FROM record WHERE address = ?1 AND thing = (
                 SELECT thing FROM record WHERE address = ?1 AND thread = ?2)))
         ORDER BY n",
    )?;
    let found = statement.query_map([address, thread], |r| {
        Ok(MailSaid {
            who: r.get(0)?,
            text: r.get(1)?,
        })
    })?;
    found.collect()
}

/// Every line of talk of an address, by conversation.
pub(crate) fn all_said(
    db: &Connection,
    address: &str,
) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    let mut statement =
        db.prepare("SELECT thread, text FROM said WHERE address = ?1 ORDER BY n")?;
    let mut found = statement.query([address])?;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    while let Some(row) = found.next()? {
        out.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(out)
}

/// The flags of an address whose key begins with `prefix`, by the rest of the key.
pub(crate) fn flags(
    db: &Connection,
    address: &str,
    prefix: &str,
) -> rusqlite::Result<HashMap<String, String>> {
    let mut statement = db.prepare(
        "SELECT substr(key, length(?2) + 1), value FROM flag
         WHERE address = ?1 AND substr(key, 1, length(?2)) = ?2",
    )?;
    let found = statement.query_map([address, prefix], |r| Ok((r.get(0)?, r.get(1)?)))?;
    found.collect()
}

/// Takes the code out of every record that `good` does not keep it for, of one address or all.
pub(crate) fn drop_codes(
    db: &Connection,
    address: Option<&str>,
    good: impl Fn(Option<&str>, &str, i64) -> bool,
) -> rusqlite::Result<bool> {
    let mut statement = db.prepare(
        "SELECT address, thread, facts, section, state, at FROM record
         WHERE facts LIKE '%\"code\"%' AND (?1 IS NULL OR address = ?1)",
    )?;
    let mut rows = statement.query([address])?;
    let mut gone = Vec::new();
    while let Some(r) = rows.next()? {
        let section: Option<String> = r.get(3)?;
        let state: String = r.get(4)?;
        if !good(section.as_deref(), &state, r.get(5)?) {
            let mut facts: Vec<(String, String)> = json(r.get(2)?);
            let held = facts.len();
            facts.retain(|(label, _)| !label.eq_ignore_ascii_case("code"));
            // A row written as it was still counts as a change, and wakes the workers.
            if facts.len() < held {
                gone.push((r.get::<_, String>(0)?, r.get::<_, String>(1)?, text(&facts)));
            }
        }
    }
    let any = !gone.is_empty();
    for (address, thread, facts) in gone {
        db.execute(
            "UPDATE record SET facts = ?3 WHERE address = ?1 AND thread = ?2",
            [address, thread, facts],
        )?;
    }
    Ok(any)
}

/// Keeps a line of the talk and gives its number, by which Undo takes it back.
pub(crate) fn say(
    db: &Connection,
    address: &str,
    thread: &str,
    who: &str,
    words: &str,
    at: i64,
) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO said (address, thread, who, text, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![address, thread, who, words, at],
    )?;
    Ok(db.last_insert_rowid())
}
