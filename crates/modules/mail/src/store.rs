//! `mail.db`: what is held of the mailbox, and what still has to be done in it.

use std::fs;
use std::path::Path;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::service::{Head, Letter};
use crate::types::MailPerson;

/// A file of another version, such as one from an earlier build, is set aside and loaded again.
const VERSION: i64 = 2;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS mail (
    id TEXT PRIMARY KEY, thread TEXT NOT NULL, at INTEGER NOT NULL, labels TEXT NOT NULL,
    head TEXT NOT NULL, body TEXT NOT NULL, load INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS mail_thread ON mail (thread, at);
CREATE TABLE IF NOT EXISTS outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, target TEXT NOT NULL,
    payload TEXT NOT NULL, due INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL DEFAULT 'queued');
CREATE TABLE IF NOT EXISTS alias (old TEXT PRIMARY KEY, thread TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS gone (id TEXT PRIMARY KEY, how TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS image (
    mail TEXT NOT NULL, key TEXT NOT NULL, data TEXT, pixels INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (mail, key));
CREATE TABLE IF NOT EXISTS file (
    mail TEXT NOT NULL, part TEXT NOT NULL, saved TEXT, failed TEXT, PRIMARY KEY (mail, part));
CREATE TABLE IF NOT EXISTS undo (token TEXT PRIMARY KEY, data TEXT NOT NULL);
";

/// Opens `mail.db`. A damaged one is moved aside, and `true` says so.
pub(crate) fn open(dir: &Path) -> rusqlite::Result<(Connection, bool)> {
    let path = dir.join("mail.db");
    match connect(&path) {
        Ok(db) => Ok((db, false)),
        Err(e) => {
            if !path.exists() {
                return Err(e);
            }
            for suffix in ["", "-wal", "-shm"] {
                let name = format!("mail.db{suffix}");
                let _ = fs::rename(dir.join(&name), dir.join(format!("{name}.damaged")));
            }
            Ok((connect(&path)?, true))
        }
    }
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    private(path);
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    db.query_row("PRAGMA secure_delete = ON", [], |_| Ok(()))?;
    // Half a megabyte of pages is kept, not two: the Mac's own cache holds the file anyway.
    db.pragma_update(None, "cache_size", -512)?;
    let sound: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if sound != "ok" || (version != 0 && version != VERSION) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    db.execute_batch(SCHEMA)?;
    db.pragma_update(None, "user_version", VERSION)?;
    Ok(db)
}

#[cfg(unix)]
pub(crate) fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
pub(crate) fn private(_path: &Path) {}

pub(crate) fn meta(db: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()
}

pub(crate) fn set_meta(db: &Connection, key: &str, value: Option<&str>) -> rusqlite::Result<()> {
    match value {
        Some(value) => db.execute(
            "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
            [key, value],
        ),
        None => db.execute("DELETE FROM meta WHERE key = ?1", [key]),
    }?;
    Ok(())
}

fn json<T: serde::de::DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_default()
}

fn text<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn letter(row: &Row) -> rusqlite::Result<Letter> {
    let labels: String = row.get(3)?;
    Ok(Letter {
        id: row.get(0)?,
        thread: row.get(1)?,
        at: row.get(2)?,
        labels: labels.split_whitespace().map(Into::into).collect(),
        head: json::<Head>(&row.get::<_, String>(4)?),
        // Lists do not read bodies.
        body: json(&row.get::<_, String>(5)?),
    })
}

fn letters_where(db: &Connection, sql: &str, value: &str) -> rusqlite::Result<Vec<Letter>> {
    let mut statement = db.prepare(sql)?;
    let found = statement.query_map([value], letter)?;
    found.collect()
}

/// A conversation, oldest first.
pub(crate) fn thread(db: &Connection, id: &str) -> rusqlite::Result<Vec<Letter>> {
    letters_where(
        db,
        "SELECT id, thread, at, labels, head, body FROM mail WHERE thread = ?1 ORDER BY at, rowid",
        id,
    )
}

pub(crate) fn one(db: &Connection, id: &str) -> rusqlite::Result<Option<Letter>> {
    Ok(letters_where(
        db,
        "SELECT id, thread, at, labels, head, body FROM mail WHERE id = ?1",
        id,
    )?
    .pop())
}

/// Every mail without its body, oldest first.
pub(crate) fn heads(db: &Connection) -> rusqlite::Result<Vec<Letter>> {
    letters_where(
        db,
        "SELECT id, thread, at, labels, head, '' FROM mail WHERE ?1 = '' ORDER BY at, rowid",
        "",
    )
}

/// Mails held since before it was kept whether each was sent to many.
pub(crate) fn unmarked(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = db.prepare(
        "SELECT id FROM mail WHERE head NOT LIKE '%\"bulk\":%' AND id NOT LIKE 'local-%'
         ORDER BY at DESC",
    )?;
    let found = statement.query_map([], |r| r.get(0))?;
    found.collect()
}

pub(crate) fn mark_bulk(db: &Connection, id: &str, bulk: bool) -> rusqlite::Result<()> {
    if let Some(mut mail) = one(db, id)? {
        mail.head.bulk = bulk;
        db.execute(
            "UPDATE mail SET head = ?2 WHERE id = ?1",
            params![id, text(&mail.head)],
        )?;
    }
    Ok(())
}

/// Keeps a mail, under the number of the load that brought it.
pub(crate) fn put(db: &Connection, letter: &Letter, load: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO mail VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            letter.id,
            letter.thread,
            letter.at,
            letter.labels.join(" "),
            text(&letter.head),
            text(&letter.body),
            load,
        ],
    )?;
    Ok(())
}

pub(crate) fn set_labels(db: &Connection, letter: &Letter) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE mail SET labels = ?2 WHERE id = ?1",
        params![letter.id, letter.labels.join(" ")],
    )?;
    Ok(())
}

/// Adds or takes a label on every mail of a conversation that has arrived in Gmail.
pub(crate) fn label(db: &Connection, id: &str, label: &str, on: bool) -> rusqlite::Result<()> {
    for mut letter in thread(db, id)? {
        letter.labels.retain(|l| l != label);
        if on {
            letter.labels.push(label.into());
        }
        set_labels(db, &letter)?;
    }
    Ok(())
}

macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum $name {
            $($variant),+
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(match self {
                    $(Self::$variant => $word),+
                }
                .into())
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($word => Ok(Self::$variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    };
}

words!(
    /// What an entry of the outbox does.
    Kind {
        Archive = "archive",
        ToInbox = "to_inbox",
        Read = "read",
        Send = "send",
        DropDraft = "drop_draft",
        // The next three set a label on one mail, on or off as the payload says.
        Star = "star",
        Unread = "unread",
        Inbox = "inbox",
        // These two move a whole conversation.
        Trash = "trash",
        Restore = "restore",
    }
);

words!(
    /// How an entry of the outbox stands.
    Phase {
        Queued = "queued",
        // A try is under way.
        Sending = "sending",
        Failed = "failed",
        // It may have left: looked for among the sent mails.
        Looking = "looking",
        // Taken back: it stays until it is sent again or discarded.
        Held = "held",
    }
);

/// What is left to do in the mailbox.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub id: i64,
    pub kind: Kind,
    /// A conversation's id; for `read` and `send`, a mail's.
    pub target: String,
    pub payload: Payload,
    /// Milliseconds since 1970.
    pub due: i64,
    pub tries: u32,
    pub state: Phase,
}

// Independent facts about an entry.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Payload {
    /// Who and what it is about, for Activity.
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub thread: String,
    #[serde(default)]
    pub to: Vec<MailPerson>,
    #[serde(default)]
    pub cc: Vec<MailPerson>,
    #[serde(default)]
    pub in_reply_to: String,
    /// Why it failed, or what it waits for.
    #[serde(default)]
    pub reason: String,
    /// The record of the AI reply this mail answers with, until its fate is said.
    #[serde(default)]
    pub record: Option<i64>,
    /// How much of that reply was changed, in percent; absent when it was not used.
    #[serde(default)]
    pub changed: Option<u8>,
    /// The draft the mail is sent from, and the conversation Gmail put it in.
    #[serde(default)]
    pub draft: String,
    #[serde(default)]
    pub gmail_thread: String,
    /// Sending was asked for and the answer is not known.
    #[serde(default)]
    pub unknown: bool,
    /// A draft was asked for at some time: the mail may have left by it.
    #[serde(default)]
    pub made: bool,
    /// A draft may be at Gmail that nobody knows the id of.
    #[serde(default)]
    pub stray: bool,
    /// How often it has been looked for.
    #[serde(default)]
    pub looks: u32,
    /// Whether the label is to be on.
    #[serde(default)]
    pub on: bool,
    /// The user asked for it, so Activity already says so.
    #[serde(default)]
    pub quiet: bool,
}

/// The outbox, in the order it was filled.
pub(crate) fn outbox(db: &Connection) -> rusqlite::Result<Vec<Entry>> {
    let mut statement =
        db.prepare("SELECT id, kind, target, payload, due, tries, state FROM outbox ORDER BY id")?;
    let entries = statement.query_map([], |r| {
        Ok(Entry {
            id: r.get(0)?,
            kind: r.get(1)?,
            target: r.get(2)?,
            payload: json(&r.get::<_, String>(3)?),
            due: r.get(4)?,
            tries: r.get(5)?,
            state: r.get(6)?,
        })
    })?;
    entries.collect()
}

pub(crate) fn queue(
    db: &Connection,
    kind: Kind,
    target: &str,
    payload: &Payload,
    due: i64,
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO outbox (kind, target, payload, due) VALUES (?1, ?2, ?3, ?4)",
        params![kind, target, text(payload), due],
    )?;
    Ok(())
}

/// Writes an entry. One that is not there is an error: nothing is brought back.
pub(crate) fn update(db: &Connection, entry: &Entry) -> rusqlite::Result<()> {
    let changed = db.execute(
        "UPDATE outbox SET payload = ?2, due = ?3, tries = ?4, state = ?5 WHERE id = ?1",
        params![
            entry.id,
            text(&entry.payload),
            entry.due,
            entry.tries,
            entry.state
        ],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::QueryReturnedNoRows)
    }
}

/// Writes an entry only if the try numbered `this_try` still has it. `false` when it does not: it
/// was taken back, discarded or changed meanwhile, and the try must stop where it is.
pub(crate) fn advance(db: &Connection, entry: &Entry, this_try: u32) -> rusqlite::Result<bool> {
    let changed = db.execute(
        "UPDATE outbox SET payload = ?2, due = ?3, tries = ?4, state = ?5
         WHERE id = ?1 AND state = ?6 AND tries = ?7",
        params![
            entry.id,
            text(&entry.payload),
            entry.due,
            entry.tries,
            entry.state,
            Phase::Sending,
            this_try,
        ],
    )?;
    Ok(changed == 1)
}

pub(crate) fn remove(db: &Connection, id: i64) -> rusqlite::Result<()> {
    db.execute("DELETE FROM outbox WHERE id = ?1", [id])?;
    Ok(())
}

/// Our own mail, found in what is held with Gmail's `SENT` mark, for an entry that is in doubt:
/// Gmail's id and conversation. The only proof that it left.
pub(crate) fn proof(db: &Connection, entry: &Entry) -> rusqlite::Result<Option<(String, String)>> {
    let doubtful =
        entry.state == Phase::Looking || (entry.state == Phase::Failed && entry.payload.unknown);
    if entry.kind != Kind::Send || !doubtful {
        return Ok(None);
    }
    let Some(ours) = one(db, &entry.target)?.map(|l| l.head.message_id) else {
        return Ok(None);
    };
    Ok(thread(db, &entry.payload.gmail_thread)?
        .into_iter()
        .find(|l| {
            !l.id.starts_with("local-")
                && l.has("SENT")
                && (l.head.message_id == ours || l.head.ours == ours)
        })
        .map(|l| (l.id, l.thread)))
}

/// Keeps the id a new conversation had before Gmail gave it one.
pub(crate) fn alias(db: &Connection, old: &str, thread: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO alias VALUES (?1, ?2)",
        [old, thread],
    )?;
    Ok(())
}

/// The conversation an id stands for now.
pub(crate) fn resolve(db: &Connection, id: &str) -> rusqlite::Result<String> {
    let now = db
        .query_row("SELECT thread FROM alias WHERE old = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(now.unwrap_or_else(|| id.into()))
}

/// Remembers what became of a mail that was waiting to be sent, so that a late Undo can say:
/// `sent` or `discarded`.
pub(crate) fn set_gone(db: &Connection, id: &str, how: &str) -> rusqlite::Result<()> {
    db.execute("INSERT OR REPLACE INTO gone VALUES (?1, ?2)", [id, how])?;
    Ok(())
}

pub(crate) fn gone(db: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT how FROM gone WHERE id = ?1", [id], |r| r.get(0))
        .optional()
}

/// Drops the images and file marks of mails that are no longer held.
pub(crate) fn sweep(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "DELETE FROM image WHERE mail NOT IN (SELECT id FROM mail);
         DELETE FROM file WHERE mail NOT IN (SELECT id FROM mail);
         DELETE FROM alias WHERE thread NOT IN (SELECT thread FROM mail);",
    )
}
