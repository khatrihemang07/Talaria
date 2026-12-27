//! What takes a change back. It is kept in `mail.db`, so a token still works after a restart.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use talaria_core::AppError;

use crate::folders::{self, Folder};
use crate::run::Run;
use crate::{actions, marks, record};

/// How many are kept.
const KEPT: i64 = 1000;

/// One thing to put back as it was.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum Step {
    Label {
        mail: String,
        thread: String,
        label: String,
        on: bool,
    },
    Trash {
        thread: String,
    },
    Untrash {
        thread: String,
    },
    Marks {
        thread: String,
        done: bool,
        dropped: bool,
        trashed: bool,
        reason: String,
        offer: Option<String>,
    },
    Place {
        thread: String,
        section: Option<String>,
        how: String,
    },
    Read {
        thread: String,
        mail: String,
        version: u32,
    },
    Said {
        n: i64,
    },
    Correction {
        sender: String,
        shape: String,
        section: Option<String>,
    },
    Folder {
        id: String,
        before: Option<Folder>,
    },
    Ignored {
        company: String,
        /// Since when and why, when it was ignored.
        before: Option<(i64, String)>,
    },
    Quiet {
        address: String,
        on: bool,
    },
    Flag {
        key: String,
        before: Option<String>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct Undo {
    about: String,
    item: Option<String>,
    steps: Vec<Step>,
}

/// Keeps the steps of one change and gives its token; none when nothing changed.
pub(crate) fn keep(
    db: &Connection,
    about: &str,
    item: Option<&str>,
    steps: Vec<Step>,
    random: &str,
) -> rusqlite::Result<Option<String>> {
    if steps.is_empty() {
        return Ok(None);
    }
    let token = format!("u:{random}");
    let undo = Undo {
        about: about.into(),
        item: item.map(Into::into),
        steps,
    };
    db.execute(
        "INSERT INTO undo (token, data) VALUES (?1, ?2)",
        [&token, &record::text(&undo)],
    )?;
    db.execute(
        "DELETE FROM undo WHERE rowid <= (SELECT MAX(rowid) FROM undo) - ?1",
        [KEPT],
    )?;
    Ok(Some(token))
}

/// Adds to what a change's Undo takes back. `false` when it was undone already.
pub(crate) fn extend(db: &Connection, token: &str, more: Vec<Step>) -> rusqlite::Result<bool> {
    let data: Option<String> = db
        .query_row("SELECT data FROM undo WHERE token = ?1", [token], |r| {
            r.get(0)
        })
        .optional()?;
    let Some(mut undo) = data.and_then(|d| serde_json::from_str::<Undo>(&d).ok()) else {
        return Ok(false);
    };
    undo.steps.extend(more);
    db.execute(
        "UPDATE undo SET data = ?2 WHERE token = ?1",
        [token, &record::text(&undo)],
    )?;
    Ok(true)
}

/// Takes back the change of a token, once.
pub(crate) fn apply(run: &Run, token: &str) -> Result<talaria_core::Change, AppError> {
    let late = || AppError::not_found("That can no longer be undone.");
    let address = run.known_address().ok_or_else(late)?.to_lowercase();
    let undone = run.db(|db| {
        let all = db.unchecked_transaction()?;
        let data: Option<String> = all
            .query_row("SELECT data FROM undo WHERE token = ?1", [token], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(undo) = data.and_then(|d| serde_json::from_str::<Undo>(&d).ok()) else {
            return Ok(None);
        };
        let steps = handed_on(&all, token, &undo.steps)?;
        for step in steps.iter().rev() {
            back(&all, &address, &undo.about, step)?;
        }
        all.execute("DELETE FROM undo WHERE token = ?1", [token])?;
        all.commit()?;
        Ok(Some((undo.about, undo.item)))
    })?;
    let (detail, item) = undone.ok_or_else(late)?;
    Ok(match item {
        Some(item) => actions::about("Undone.", "Undone", detail, &item),
        None => actions::change("Undone.", "Undone", detail),
    })
}

/// Whether two steps put back the same thing.
fn same(a: &Step, b: &Step) -> bool {
    match (a, b) {
        (Step::Marks { thread: a, .. }, Step::Marks { thread: b, .. })
        | (Step::Place { thread: a, .. }, Step::Place { thread: b, .. }) => a == b,
        (
            Step::Correction {
                sender: a,
                shape: x,
                ..
            },
            Step::Correction {
                sender: b,
                shape: y,
                ..
            },
        ) => a == b && x == y,
        _ => false,
    }
}

/// The steps of a change that are still its own to take back. Where a later change stands on the
/// same, that one still holds, and what was there before goes to it: undone in either order, two
/// changes leave things as they were before both.
fn handed_on(db: &Connection, token: &str, steps: &[Step]) -> rusqlite::Result<Vec<Step>> {
    let mut statement = db.prepare(
        "SELECT token, data FROM undo
         WHERE rowid > (SELECT rowid FROM undo WHERE token = ?1) ORDER BY rowid",
    )?;
    let mut later: Vec<(String, Undo)> = statement
        .query_map([token], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .filter_map(|row| match row {
            Ok((token, data)) => serde_json::from_str(&data).ok().map(|u| Ok((token, u))),
            Err(e) => Some(Err(e)),
        })
        .collect::<rusqlite::Result<_>>()?;
    let mut own = Vec::new();
    for (n, step) in steps.iter().enumerate() {
        let next = later
            .iter_mut()
            .find_map(|(_, undo)| undo.steps.iter_mut().find(|s| same(s, step)));
        let Some(held) = next else {
            own.push(step.clone());
            continue;
        };
        // The oldest of this change's own says how it was.
        if !steps[..n].iter().any(|earlier| same(earlier, step)) {
            *held = step.clone();
        }
    }
    for (token, undo) in &later {
        db.execute(
            "UPDATE undo SET data = ?2 WHERE token = ?1",
            [token, &record::text(undo)],
        )?;
    }
    Ok(own)
}

fn back(db: &Connection, address: &str, about: &str, step: &Step) -> rusqlite::Result<()> {
    match step {
        Step::Label {
            mail,
            thread,
            label,
            on,
        } => marks::set(db, mail, thread, label, *on, about)?,
        Step::Trash { thread } => marks::trash(db, thread, about)?,
        Step::Untrash { thread } => marks::untrash(db, thread, about)?,
        Step::Marks {
            thread,
            done,
            dropped,
            trashed,
            reason,
            offer,
        } => {
            if let Some(mut r) = record::one(db, address, thread)? {
                (r.done, r.dropped, r.trashed) = (*done, *dropped, *trashed);
                r.reason.clone_from(reason);
                r.offer.clone_from(offer);
                record::put(db, address, &r)?;
            }
        }
        Step::Place {
            thread,
            section,
            how,
        } => {
            if let Some(mut r) = record::one(db, address, thread)? {
                r.section.clone_from(section);
                r.how.clone_from(how);
                record::put(db, address, &r)?;
            }
        }
        Step::Read {
            thread,
            mail,
            version,
        } => {
            if let Some(mut r) = record::one(db, address, thread)? {
                r.mail.clone_from(mail);
                r.version = *version;
                record::put(db, address, &r)?;
            }
        }
        Step::Said { n } => {
            db.execute("DELETE FROM said WHERE n = ?1", [n])?;
        }
        Step::Correction {
            sender,
            shape,
            section,
        } => record::set_correction(db, address, sender, shape, section.as_deref())?,
        Step::Folder { id, before } => match before {
            Some(folder) => folders::put(db, address, folder)?,
            None => folders::remove(db, address, id)?,
        },
        Step::Ignored { company, before } => {
            db.execute(
                "DELETE FROM ignored WHERE address = ?1 AND company = ?2",
                [address, company],
            )?;
            if let Some((since, why)) = before {
                db.execute(
                    "INSERT INTO ignored VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![address, company, since, why],
                )?;
            }
        }
        Step::Quiet { address: of, on } => quiet(db, address, of, *on)?,
        Step::Flag { key, before } => record::set_flag(db, address, key, before.as_deref())?,
    }
    Ok(())
}

pub(crate) fn quiet(db: &Connection, address: &str, of: &str, on: bool) -> rusqlite::Result<()> {
    if on {
        db.execute("INSERT OR IGNORE INTO quiet VALUES (?1, ?2)", [address, of])?;
    } else {
        db.execute(
            "DELETE FROM quiet WHERE address = ?1 AND sender = ?2",
            [address, of],
        )?;
    }
    Ok(())
}
