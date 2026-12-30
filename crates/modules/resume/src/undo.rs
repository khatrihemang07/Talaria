//! Changes that remember what they changed, and taking them back.

use serde_json::Value;
use talaria_core::AppError;

use crate::model::{Delta, Entry, Highlight, Preferred, Record};
use crate::store::Db;

/// Writes through to the database and notes each thing as it was and as it became.
pub(crate) struct Changes<'a> {
    pub db: &'a Db,
    pub list: Vec<Delta>,
}

impl<'a> Changes<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self {
            db,
            list: Vec::new(),
        }
    }

    fn note(&mut self, kind: &str, id: &str, after: Option<Value>) -> Result<(), AppError> {
        let found = self.list.iter().position(|d| d.kind == kind && d.id == id);
        let before = match found {
            Some(_) => None,
            None => self.db.raw(kind, id)?,
        };
        self.db.set_raw(kind, id, after.as_ref())?;
        match found {
            Some(at) => self.list[at].after = after,
            None => self.list.push(Delta {
                kind: kind.into(),
                id: id.into(),
                before,
                after,
            }),
        }
        Ok(())
    }

    pub fn put<T: Record>(&mut self, record: &T) -> Result<(), AppError> {
        let value = serde_json::to_value(record)
            .map_err(|e| AppError::io("Resume could not keep that.", e))?;
        self.note(T::KIND, record.id(), Some(value))
    }

    /// Keeps a highlight. When what it says has changed, the wording the user gave its line was
    /// of other facts, and goes with it.
    pub fn highlight(&mut self, h: &Highlight) -> Result<(), AppError> {
        let old = self.db.find::<Highlight>(&h.id)?;
        if old.is_some_and(|o| o.facts() != h.facts()) {
            self.unprefer(&h.id)?;
        }
        self.put(h)
    }

    /// Drops the wordings the user gave lines that rest on this highlight.
    pub fn unprefer(&mut self, highlight: &str) -> Result<(), AppError> {
        for preferred in self.db.all::<Preferred>()? {
            if preferred.covers(highlight) {
                self.delete::<Preferred>(&preferred.id)?;
            }
        }
        Ok(())
    }

    pub fn delete<T: Record>(&mut self, id: &str) -> Result<(), AppError> {
        self.note(T::KIND, id, None)
    }

    /// Keeps the lot and returns its token.
    pub fn token(self) -> Result<String, AppError> {
        self.db.keep_undo(&self.list)
    }
}

/// A thing without what may differ and still count as unchanged.
fn content(kind: &str, value: Option<&Value>) -> Option<Value> {
    let mut value = value?.clone();
    let skip: &[&str] = match kind {
        "highlight" => &["mark", "asked"],
        "entry" => &["repo_read"],
        "page" => &[
            "state", "note", "made", "taken", "attempt", "change", "undo",
        ],
        _ => &[],
    };
    if let Some(map) = value.as_object_mut() {
        for key in skip {
            map.remove(*key);
        }
    }
    Some(value)
}

/// What a thing is called now, for saying that it was left alone.
fn called(now: Option<&Value>, delta: &Delta) -> String {
    let value = now.or(delta.after.as_ref()).or(delta.before.as_ref());
    ["title", "name"]
        .iter()
        .find_map(|key| value?.get(key)?.as_str().filter(|s| !s.is_empty()))
        .unwrap_or("something")
        .to_string()
}

/// Takes changes back, newest first. What the user changed since stays, and is named.
pub(crate) fn revert(db: &Db, changes: &[Delta]) -> Result<Vec<String>, AppError> {
    let mut left = Vec::new();
    for delta in changes.iter().rev() {
        let now = db.raw(&delta.kind, &delta.id)?;
        let same = content(&delta.kind, now.as_ref()) == content(&delta.kind, delta.after.as_ref());
        // An entry that was new, but holds highlights the change did not add, stays.
        let held = delta.kind == Entry::KIND
            && delta.before.is_none()
            && db.all::<Highlight>()?.iter().any(|h| h.entry == delta.id);
        // A highlight cannot come back to an entry that is gone.
        let orphan = delta.kind == Highlight::KIND
            && delta
                .before
                .as_ref()
                .and_then(|b| b.get("entry")?.as_str())
                .is_some_and(|entry| {
                    !matches!(db.raw(Entry::KIND, entry), Ok(Some(_)))
                        && !changes
                            .iter()
                            .any(|d| d.kind == Entry::KIND && d.id == entry)
                });
        if same && !held && !orphan {
            db.set_raw(&delta.kind, &delta.id, delta.before.as_ref())?;
        } else if delta.kind != Preferred::KIND
            // A wording is a page's text: it is not named.
            && content(&delta.kind, now.as_ref()) != content(&delta.kind, delta.before.as_ref())
        {
            left.push(called(now.as_ref(), delta));
        }
    }
    Ok(left)
}
