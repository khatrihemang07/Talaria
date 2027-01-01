//! `money.db`: every thing as a row of JSON, held in memory as well, and the undo journal.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use talaria_core::AppError;

use crate::categories;
use crate::ids::Key;
use crate::model::{
    Account, Category, Choice, Guess, Looked, Pending, Record, Sender, Statement, Transaction,
    Upload, Wanted,
};
use crate::undo::{Step, Thing};

const VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS thing (
    kind TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY (kind, id));
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS undo (n INTEGER PRIMARY KEY AUTOINCREMENT, data TEXT NOT NULL);
";

pub(crate) fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::io("Transactions could not read or keep what it holds.", e)
}

/// Everything held, as in the database.
#[derive(Default)]
pub(crate) struct Data {
    pub statements: BTreeMap<u64, Statement>,
    pub accounts: BTreeMap<u64, Account>,
    pub transactions: BTreeMap<u64, Transaction>,
    pub categories: HashMap<String, Category>,
    pub choices: HashMap<String, String>,
    pub uploads: HashMap<String, Upload>,
    /// Entries of Activity not yet written, by the number of their undo.
    pub pending: BTreeMap<i64, Pending>,
    pub senders: BTreeMap<String, Sender>,
    pub wanted: HashMap<String, Wanted>,
    pub looked: HashMap<String, Looked>,
    /// By payee key.
    pub guesses: HashMap<String, Guess>,
}

impl Data {
    pub fn choice(&self, key: Key) -> Option<&str> {
        self.choices.get(&key.to_string()).map(String::as_str)
    }

    /// The category a category is a subcategory of, where that one is here.
    pub fn parent_of(&self, category: &Category) -> Option<&Category> {
        self.categories.get(category.parent.as_deref()?)
    }

    /// The user's categories in their order, each followed by its subcategories.
    pub fn ordered_categories(&self) -> Vec<&Category> {
        let mut all: Vec<_> = self.categories.values().collect();
        let place = |c: &Category| {
            let top = self.parent_of(c);
            let under = top.is_some();
            let top = top.map_or((c.order, c.id.clone()), |t| (t.order, t.id.clone()));
            (top, under, c.order, c.id.clone())
        };
        all.sort_by_cached_key(|c| place(c));
        all
    }

    pub fn account_name<'a>(&'a self, account: &'a Account) -> &'a str {
        self.choice(Key::Account(account.id))
            .unwrap_or(&account.name)
    }
}

/// A change under way. Dropped before it was committed, it is rolled back, and what is held in
/// memory read again.
struct Open<'a>(&'a mut Store);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        let store = &mut *self.0;
        if store.db.is_autocommit() {
            return;
        }
        let _ = store.db.execute_batch("ROLLBACK");
        // Where even reading fails, the next change says so.
        if let Ok(data) = load(&store.db) {
            store.data = data;
        }
        store.changed = true;
    }
}

pub(crate) struct Store {
    db: Connection,
    pub data: Data,
    /// Set by every change: what was worked out from the data is stale.
    pub changed: bool,
}

pub(crate) fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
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

fn all<T: Record>(db: &Connection) -> Result<Vec<T>, AppError> {
    let mut statement = db
        .prepare("SELECT data FROM thing WHERE kind = ?1")
        .map_err(failed)?;
    let rows = statement
        .query_map([T::KIND], |r| r.get::<_, String>(0))
        .map_err(failed)?;
    rows.map(|row| serde_json::from_str(&row.map_err(failed)?).map_err(failed))
        .collect()
}

fn load(db: &Connection) -> Result<Data, AppError> {
    Ok(Data {
        statements: all::<Statement>(db)?
            .into_iter()
            .map(|s| (s.id, s))
            .collect(),
        accounts: all::<Account>(db)?.into_iter().map(|a| (a.id, a)).collect(),
        transactions: all::<Transaction>(db)?
            .into_iter()
            .map(|t| (t.id, t))
            .collect(),
        categories: all::<Category>(db)?
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect(),
        choices: all::<Choice>(db)?
            .into_iter()
            .map(|c| (c.key, c.value))
            .collect(),
        uploads: all::<Upload>(db)?
            .into_iter()
            .map(|u| (u.id.clone(), u))
            .collect(),
        pending: all::<Pending>(db)?.into_iter().map(|p| (p.n, p)).collect(),
        senders: all::<Sender>(db)?
            .into_iter()
            .map(|s| (s.address.clone(), s))
            .collect(),
        wanted: all::<Wanted>(db)?
            .into_iter()
            .map(|w| (w.id.clone(), w))
            .collect(),
        looked: all::<Looked>(db)?
            .into_iter()
            .map(|l| (l.id.clone(), l))
            .collect(),
        guesses: all::<Guess>(db)?
            .into_iter()
            .map(|g| (g.payee.clone(), g))
            .collect(),
    })
}

impl Store {
    /// Opens `money.db`. A damaged one is moved aside, and `true` says so.
    pub fn open(dir: &Path) -> Result<(Self, bool), AppError> {
        fs::create_dir_all(dir).map_err(failed)?;
        let path = dir.join("money.db");
        let open = || -> Result<(Connection, Data), Option<AppError>> {
            let db = connect(&path).map_err(|e| passing(&e).then(|| failed(e)))?;
            let version: i64 = db
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .map_err(|e| Some(failed(e)))?;
            if version > VERSION {
                return Err(Some(AppError::validation(
                    "A newer Talaria wrote what Transactions holds. Update Talaria to use it.",
                )));
            }
            db.execute_batch(SCHEMA).map_err(|e| Some(failed(e)))?;
            let data = load(&db).map_err(|_| None)?;
            Ok((db, data))
        };
        let (db, data, aside) = match open() {
            Ok((db, data)) => (db, data, false),
            Err(Some(e)) => return Err(e),
            Err(None) => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                fs::rename(&path, dir.join(format!("money.damaged-{stamp}.db"))).map_err(failed)?;
                for suffix in ["-wal", "-shm"] {
                    let _ = fs::remove_file(dir.join(format!("money.db{suffix}")));
                }
                let (db, data) = open().map_err(|e| e.unwrap_or_else(|| failed("damaged")))?;
                (db, data, true)
            }
        };
        db.pragma_update(None, "user_version", VERSION)
            .map_err(failed)?;
        // Undo tokens carry it, so one of a database set aside is nobody's here.
        let mark = RandomState::new().hash_one(SystemTime::now());
        db.execute(
            "INSERT OR IGNORE INTO meta VALUES ('mark', ?1)",
            [format!("{mark:016x}")],
        )
        .map_err(failed)?;
        let mut store = Self {
            db,
            data,
            changed: true,
        };
        store.atomic(Self::count_loans_and_investments)?;
        store.atomic(Self::add_subcategories)?;
        Ok((store, aside))
    }

    /// There were ten categories, of one level. A database from then gets the list of two,
    /// once: what the user chose follows, through where a removed category's payees went.
    fn add_subcategories(&mut self) -> Result<(), AppError> {
        const DONE: &str = "subcategories";
        if self.meta(DONE)?.is_some() {
            return Ok(());
        }
        // A database not yet begun gets the list as it is.
        if self.begun()? {
            let moved_to = |id: &str| self.data.choice(Key::Moved(id)).map(str::to_owned);
            let new = categories::rearranged(self.data.categories.values(), moved_to);
            let old: Vec<String> = self.data.categories.keys().cloned().collect();
            for id in old {
                if !new.categories.contains_key(&id) {
                    self.set_category(&id, None)?;
                }
            }
            for (id, category) in &new.categories {
                self.set_category(id, Some(category.clone()))?;
            }
            for (from, to) in &new.moved {
                self.set_choice(&Key::Moved(from).to_string(), Some(to))?;
            }
            self.carry_undo(&new.renamed)?;
        }
        self.set_meta(DONE, "1")
    }

    /// The same in what undo would put back, so that a change made before can still be taken
    /// back, by the id the category goes by now.
    fn carry_undo(&mut self, renamed: &BTreeMap<String, String>) -> Result<(), AppError> {
        for (old, new) in renamed {
            if let Some(last) = self.meta(&format!("last:category:{old}"))? {
                self.set_meta(&format!("last:category:{new}"), &last)?;
            }
        }
        // Where each stands now, which may be under a category of the user's own.
        let parents: BTreeMap<String, Option<String>> = self
            .data
            .categories
            .values()
            .map(|c| (c.id.clone(), c.parent.clone()))
            .collect();
        self.rewrite_undo(|thing| {
            if let Thing::Category { id, before } = thing {
                if let Some(category) = before {
                    *category = categories::carried(category, renamed);
                    if let Some(parent) = parents.get(&category.id) {
                        category.parent.clone_from(parent);
                    }
                }
                if let Some(new) = renamed.get(id) {
                    id.clone_from(new);
                }
            }
        })
    }

    fn rewrite_undo(&mut self, mut each: impl FnMut(&mut Thing)) -> Result<(), AppError> {
        let kept: Vec<(i64, String)> = self
            .db
            .prepare("SELECT n, data FROM undo")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
            .map_err(failed)?;
        for (n, data) in kept {
            let mut step: Step = serde_json::from_str(&data).map_err(failed)?;
            let Step::Things(things) = &mut step else {
                continue;
            };
            for (thing, _) in things {
                each(thing);
            }
            let data = serde_json::to_string(&step).map_err(failed)?;
            self.db
                .execute("UPDATE undo SET data = ?2 WHERE n = ?1", params![n, data])
                .map_err(failed)?;
        }
        Ok(())
    }

    /// Loans and investments did not count as spent at first. A database from then is turned
    /// once, and never again, so that what the user chooses later stays.
    fn count_loans_and_investments(&mut self) -> Result<(), AppError> {
        const DONE: &str = "all_counted";
        if self.meta(DONE)?.is_some() {
            return Ok(());
        }
        for id in ["loans", "investments"] {
            if let Some(mut category) = self.data.categories.get(id).cloned() {
                category.counts = true;
                self.set_category(id, Some(category))?;
            }
        }
        self.count_in_undo()?;
        self.set_meta(DONE, "1")
    }

    /// The same in what undo would put back, so that taking an older change back leaves them
    /// counted.
    fn count_in_undo(&mut self) -> Result<(), AppError> {
        self.rewrite_undo(|thing| {
            if let Thing::Category {
                before: Some(category),
                ..
            } = thing
                && ["loans", "investments"].contains(&category.id.as_str())
            {
                category.counts = true;
            }
        })
    }

    /// All of `work` is kept, or none of it, also where it panics.
    pub fn atomic<T>(
        &mut self,
        work: impl FnOnce(&mut Self) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.db.execute_batch("BEGIN").map_err(failed)?;
        let guard = Open(self);
        let value = work(guard.0)?;
        guard.0.db.execute_batch("COMMIT").map_err(failed)?;
        Ok(value)
    }

    fn write<T: Record>(&mut self, record: &T) -> Result<(), AppError> {
        let data = serde_json::to_string(record).map_err(failed)?;
        self.db
            .prepare_cached(
                "INSERT INTO thing (kind, id, data) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (kind, id) DO UPDATE SET data = ?3",
            )
            .and_then(|mut s| s.execute(params![T::KIND, record.key(), data]))
            .map_err(failed)?;
        self.changed = true;
        Ok(())
    }

    fn remove(&mut self, kind: &str, id: &str) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM thing WHERE kind = ?1 AND id = ?2", [kind, id])
            .map_err(failed)?;
        self.changed = true;
        Ok(())
    }

    pub fn put_statement(&mut self, s: Statement) -> Result<(), AppError> {
        self.write(&s)?;
        self.data.statements.insert(s.id, s);
        Ok(())
    }

    pub fn put_account(&mut self, a: Account) -> Result<(), AppError> {
        self.write(&a)?;
        self.data.accounts.insert(a.id, a);
        Ok(())
    }

    pub fn put_transaction(&mut self, t: Transaction) -> Result<(), AppError> {
        self.write(&t)?;
        self.data.transactions.insert(t.id, t);
        Ok(())
    }

    pub fn set_category(&mut self, id: &str, value: Option<Category>) -> Result<(), AppError> {
        if let Some(c) = value {
            self.write(&c)?;
            self.data.categories.insert(c.id.clone(), c);
        } else {
            self.remove(Category::KIND, id)?;
            self.data.categories.remove(id);
        }
        Ok(())
    }

    pub fn set_choice(&mut self, key: &str, value: Option<&str>) -> Result<(), AppError> {
        if let Some(value) = value {
            self.write(&Choice {
                key: key.into(),
                value: value.into(),
            })?;
            self.data.choices.insert(key.into(), value.into());
        } else {
            self.remove(Choice::KIND, key)?;
            self.data.choices.remove(key);
        }
        Ok(())
    }

    pub fn put_guess(&mut self, g: Guess) -> Result<(), AppError> {
        self.write(&g)?;
        self.data.guesses.insert(g.payee.clone(), g);
        Ok(())
    }

    pub fn put_pending(&mut self, p: Pending) -> Result<(), AppError> {
        self.write(&p)?;
        self.data.pending.insert(p.n, p);
        Ok(())
    }

    pub fn written(&mut self, n: i64) -> Result<(), AppError> {
        self.remove(Pending::KIND, &n.to_string())?;
        self.data.pending.remove(&n);
        Ok(())
    }

    pub fn put_sender(&mut self, s: Sender) -> Result<(), AppError> {
        self.write(&s)?;
        self.data.senders.insert(s.address.clone(), s);
        Ok(())
    }

    pub fn remove_sender(&mut self, address: &str) -> Result<(), AppError> {
        self.remove(Sender::KIND, address)?;
        self.data.senders.remove(address);
        Ok(())
    }

    pub fn put_wanted(&mut self, w: Wanted) -> Result<(), AppError> {
        self.write(&w)?;
        self.data.wanted.insert(w.id.clone(), w);
        Ok(())
    }

    pub fn remove_wanted(&mut self, id: &str) -> Result<(), AppError> {
        self.remove(Wanted::KIND, id)?;
        self.data.wanted.remove(id);
        Ok(())
    }

    /// Forgets what was still to fetch from a sender, of mails before `before`. They are not
    /// marked as looked at: a longer time lists them again.
    pub fn drop_wanted(&mut self, address: &str, before: i64) -> Result<(), AppError> {
        let theirs: Vec<String> = self
            .data
            .wanted
            .values()
            .filter(|w| w.sender == address && w.at < before)
            .map(|w| w.id.clone())
            .collect();
        theirs.iter().try_for_each(|id| self.remove_wanted(id))
    }

    pub fn put_looked(&mut self, l: Looked) -> Result<(), AppError> {
        self.write(&l)?;
        self.data.looked.insert(l.id.clone(), l);
        Ok(())
    }

    pub fn put_upload(&mut self, u: Upload) -> Result<(), AppError> {
        self.write(&u)?;
        self.data.uploads.insert(u.id.clone(), u);
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, AppError> {
        self.db
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(failed)
    }

    pub fn set_meta(&mut self, key: &str, value: &str) -> Result<(), AppError> {
        self.db
            .execute(
                "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
                [key, value],
            )
            .map(drop)
            .map_err(failed)
    }

    pub fn begun(&self) -> Result<bool, AppError> {
        Ok(self.meta("begun")?.is_some())
    }

    /// A number no thing has had.
    pub fn next(&mut self) -> Result<u64, AppError> {
        let next = self
            .meta("next")?
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(1);
        self.set_meta("next", &(next + 1).to_string())?;
        Ok(next)
    }

    /// Keeps what can be taken back and returns its number.
    pub fn keep_undo(&mut self, step: &Step) -> Result<i64, AppError> {
        let data = serde_json::to_string(step).map_err(failed)?;
        self.db
            .execute("INSERT INTO undo (data) VALUES (?1)", [data])
            .map_err(failed)?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn token(&self, n: i64) -> Result<String, AppError> {
        Ok(format!("u{n}.{}", self.meta("mark")?.unwrap_or_default()))
    }

    /// What one of this database's own tokens takes back, if it has not been.
    pub fn undo_step(&self, token: &str) -> Result<Option<(i64, Step)>, AppError> {
        let mark = self.meta("mark")?.unwrap_or_default();
        let Some(n) = token
            .strip_prefix('u')
            .and_then(|t| t.split_once('.'))
            .filter(|t| t.1 == mark)
            .and_then(|t| t.0.parse::<i64>().ok())
        else {
            return Ok(None);
        };
        let data: Option<String> = self
            .db
            .query_row("SELECT data FROM undo WHERE n = ?1", [n], |r| r.get(0))
            .optional()
            .map_err(failed)?;
        data.map(|d| Ok((n, serde_json::from_str(&d).map_err(failed)?)))
            .transpose()
    }

    pub fn forget_undo(&mut self, n: i64) -> Result<(), AppError> {
        self.db
            .execute("DELETE FROM undo WHERE n = ?1", [n])
            .map(drop)
            .map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    /// No way in through the API makes a change panic, so this is asked of the store itself.
    #[test]
    #[allow(clippy::unwrap_used, clippy::panic)]
    fn a_change_that_panics_keeps_nothing_and_later_ones_go_on() {
        let dir = tempfile::tempdir().unwrap();
        let (mut store, _) = Store::open(dir.path()).unwrap();
        let fell: Result<Result<(), AppError>, _> = catch_unwind(AssertUnwindSafe(|| {
            store.atomic(|store| {
                store.set_choice("note:1", Some("lost"))?;
                panic!("in the middle");
            })
        }));
        assert!(fell.is_err());
        assert!(store.data.choices.is_empty());
        store
            .atomic(|store| store.set_choice("note:2", Some("kept")))
            .unwrap();
        drop(store);
        let (store, _) = Store::open(dir.path()).unwrap();
        assert_eq!(store.data.choices.len(), 1);
        assert_eq!(store.data.choices["note:2"], "kept");
    }
}
