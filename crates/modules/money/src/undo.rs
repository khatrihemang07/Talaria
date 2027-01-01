//! Taking changes back. What can be undone is kept in the database, so it works after a
//! restart. Undo never loses a later change: each thing remembers which change wrote it last,
//! and an older one is refused until the newer one is undone.

use serde::{Deserialize, Serialize};
use talaria_core::{AppError, Change};

use crate::book::groups;
use crate::count;
use crate::from_mail;
use crate::ids::Key;
use crate::model::{Before, Category, State};
use crate::passwords::{self, Password};
use crate::run::{Run, about};
use crate::store::Store;
use crate::types::{MoneyBack, MoneySenderState};

/// One thing the user chose, before and after a change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum Thing {
    Choice {
        key: String,
        before: Option<String>,
    },
    Category {
        id: String,
        before: Option<Category>,
    },
    /// A saved password, and whether it was removed.
    Password {
        id: u64,
        removed: bool,
    },
}

impl Thing {
    /// What sort of thing it is, for Activity, which names nothing of it.
    fn what(&self) -> &'static str {
        match self {
            Self::Choice { .. } => "Something you chose",
            Self::Category { .. } => "A category",
            Self::Password { .. } => "A saved password",
        }
    }

    fn name(&self) -> String {
        match self {
            Self::Choice { key, .. } => format!("last:choice:{key}"),
            Self::Category { id, .. } => format!("last:category:{id}"),
            Self::Password { id, .. } => format!("last:password:{id}"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Step {
    /// Choices, categories and passwords, each with the change that wrote it before this one.
    Things(Vec<(Thing, Option<String>)>),
    /// Something the user did with a statement.
    Statement {
        statement: u64,
        before: Before,
        accounts: Vec<Option<u64>>,
        /// Accounts it accepted.
        accepted: Vec<u64>,
        /// Digits it added to accounts already here.
        added: Vec<(u64, String)>,
        /// A password it kept.
        password: Option<u64>,
    },
    /// How a sender stood before it was turned on or off, and the change before that.
    Sender {
        address: String,
        state: MoneySenderState,
        back: MoneyBack,
        on_at: i64,
        last: Option<String>,
    },
    /// A statement counted by itself.
    Counted {
        statement: u64,
    },
    Removed {
        statement: u64,
    },
    /// Shops AI placed by itself. Taken back they are not asked about again.
    Guessed {
        payees: Vec<String>,
    },
}

/// Writes the things a change writes and remembers how they were.
pub(crate) struct Changes<'a> {
    pub store: &'a mut Store,
    /// The passwords file to write once the change is kept.
    pub words: Option<Vec<Password>>,
    things: Vec<(Thing, Option<String>)>,
}

impl<'a> Changes<'a> {
    pub fn new(store: &'a mut Store) -> Self {
        Self {
            store,
            words: None,
            things: Vec::new(),
        }
    }

    fn note(&mut self, thing: Thing) -> Result<(), AppError> {
        let name = thing.name();
        if !self.things.iter().any(|t| t.0.name() == name) {
            let last = self.store.meta(&name)?;
            self.things.push((thing, last));
        }
        Ok(())
    }

    pub fn choice(&mut self, key: Key, value: Option<&str>) -> Result<(), AppError> {
        let key = key.to_string();
        let key = key.as_str();
        let before = self.store.data.choices.get(key).cloned();
        if before.as_deref() == value {
            return Ok(());
        }
        self.note(Thing::Choice {
            key: key.into(),
            before,
        })?;
        self.store.set_choice(key, value)
    }

    pub fn category(&mut self, id: &str, value: Option<Category>) -> Result<(), AppError> {
        let before = self.store.data.categories.get(id).cloned();
        self.note(Thing::Category {
            id: id.into(),
            before,
        })?;
        self.store.set_category(id, value)
    }

    /// A password that has just been kept or removed, and whether it was removed before.
    pub fn password(&mut self, id: u64, was_removed: bool) -> Result<(), AppError> {
        self.note(Thing::Password {
            id,
            removed: was_removed,
        })
    }

    /// Keeps the lot and returns its token, or none where nothing changed.
    pub fn token(self) -> Result<Option<String>, AppError> {
        if self.things.is_empty() {
            return Ok(None);
        }
        let store = self.store;
        let things = self.things;
        let names: Vec<String> = things.iter().map(|t| t.0.name()).collect();
        let n = store.keep_undo(&Step::Things(things))?;
        for name in names {
            store.set_meta(&name, &n.to_string())?;
        }
        store.token(n).map(Some)
    }
}

const LATER: &str = "This was changed again since. Undo the later change first.";

fn refuse(message: &str) -> AppError {
    AppError::validation(message)
}

const DELETED: &str = "That password was deleted when Talaria started again.";

/// The passwords on file, read once for a change that touches them.
fn read<'a>(
    run: &Run,
    words: &'a mut Option<Vec<Password>>,
) -> Result<&'a mut Vec<Password>, AppError> {
    let all = match words.take() {
        Some(all) => all,
        None => passwords::load(&run.dir)?,
    };
    Ok(words.insert(all))
}

fn revert_things(
    run: &Run,
    store: &mut Store,
    n: i64,
    things: &[(Thing, Option<String>)],
    words: &mut Option<Vec<Password>>,
) -> Result<(), AppError> {
    for (thing, _) in things {
        if store.meta(&thing.name())? != Some(n.to_string()) {
            return Err(refuse(LATER));
        }
    }
    for (thing, last) in things.iter().rev() {
        match thing {
            Thing::Choice { key, before } => {
                if let Some(Key::Account(id)) = Key::read(key)
                    && let Some(account) = store.data.accounts.get(&id)
                    && count::name_taken(store, before.as_ref().unwrap_or(&account.name), Some(id))
                {
                    return Err(refuse(
                        "Another account has that name now. Rename it first.",
                    ));
                }
                store.set_choice(key, before.as_deref())?;
                if let Some(Key::Group(id)) = Key::read(key)
                    && group_name_taken(store, id)
                {
                    return Err(refuse("Something else has that name now. Rename it first."));
                }
            }
            Thing::Category { id, before } => {
                if before.is_none() && store.data.choices.values().any(|v| v == id) {
                    return Err(refuse(
                        "Payments are in this category now. Remove the category instead.",
                    ));
                }
                let under = |parent: &str| {
                    let all = store.data.categories.values();
                    all.into_iter().any(|c| c.parent.as_deref() == Some(parent))
                };
                if before.is_none() && under(id) {
                    return Err(refuse(
                        "It has subcategories now. Remove the category instead.",
                    ));
                }
                if let Some(parent) = before.as_ref().and_then(|c| c.parent.as_deref()) {
                    let top = store.data.categories.get(parent);
                    if top.is_none_or(|p| p.parent.is_some()) || under(id) {
                        return Err(refuse(
                            "The category it was under has changed. Change it by hand instead.",
                        ));
                    }
                }
                if let Some(old) = before
                    && store
                        .data
                        .categories
                        .values()
                        .any(|c| c.id != *id && c.name.eq_ignore_ascii_case(&old.name))
                {
                    return Err(refuse(
                        "Another category has that name now. Rename it first.",
                    ));
                }
                store.set_category(id, before.clone())?;
            }
            Thing::Password { id, removed } => {
                let all = read(run, words)?;
                // One that was not there before goes for good: that cannot be taken back.
                if *removed {
                    all.retain(|p| p.id != *id);
                } else {
                    let found = all.iter_mut().find(|p| p.id == *id);
                    found.ok_or_else(|| AppError::not_found(DELETED))?.removed = false;
                }
            }
        }
        store.set_meta(&thing.name(), last.as_deref().unwrap_or(""))?;
    }
    Ok(())
}

/// Whether the name a group now has is another's.
fn group_name_taken(store: &Store, id: &str) -> bool {
    let all = groups::find(&store.data, store.data.accounts.keys().copied());
    all.iter().filter(|g| g.id == id).any(|g| {
        count::account_named(store, &g.name, None) || count::group_named(store, &g.name, Some(id))
    })
}

/// Puts a sender back as it was before it was turned on or off.
fn revert_sender(
    store: &mut Store,
    n: i64,
    address: &str,
    (state, back, on_at): (MoneySenderState, MoneyBack, i64),
    last: Option<&str>,
    now: i64,
) -> Result<String, AppError> {
    let name = format!("last:sender:{address}");
    if store.meta(&name)? != Some(n.to_string()) {
        return Err(refuse(LATER));
    }
    let mut sender = store
        .data
        .senders
        .get(address)
        .cloned()
        .ok_or_else(|| AppError::not_found("That can no longer be undone."))?;
    sender.state = state;
    sender.back = back;
    sender.on_at = on_at;
    let who = sender.called();
    from_mail::apply(store, sender, now)?;
    store.set_meta(&name, last.unwrap_or(""))?;
    Ok(who)
}

/// Takes one change back and says what it was about.
fn revert(
    run: &Run,
    store: &mut Store,
    n: i64,
    step: Step,
    words: &mut Option<Vec<Password>>,
    withdrawn: &mut Vec<String>,
) -> Result<String, AppError> {
    let gone = || AppError::not_found("That can no longer be undone.");
    let statement_of =
        |store: &Store, id: u64| store.data.statements.get(&id).cloned().ok_or_else(gone);
    match step {
        Step::Sender {
            address,
            state,
            back,
            on_at,
            last,
        } => {
            let was = (state, back, on_at);
            let now = (run.setup.clock.now)();
            revert_sender(store, n, &address, was, last.as_deref(), now)
        }
        Step::Guessed { payees } => crate::guess::take_back(store, &payees),
        Step::Things(things) => {
            revert_things(run, store, n, &things, words)?;
            let what = things.first().map_or("Something you chose", |t| t.0.what());
            Ok(what.into())
        }
        Step::Counted { statement } => {
            let mut s = statement_of(store, statement)?;
            if s.state != State::Counted {
                return Err(refuse("That statement is not counted now."));
            }
            let detail = about(store, &s);
            count::take_out(store, statement)?;
            s.state = State::Removed;
            // What led up to the counting cannot be taken back once the statement is out.
            for act in s.acts.drain(..) {
                withdrawn.push(store.token(act)?);
                store.forget_undo(act)?;
            }
            store.put_statement(s)?;
            Ok(detail)
        }
        Step::Removed { statement } => {
            let s = statement_of(store, statement)?;
            if s.state != State::Removed {
                return Err(AppError::not_found("That statement was added again since."));
            }
            count::recount(store, statement)?;
            Ok(statement_of(store, statement).map(|s| about(store, &s))?)
        }
        Step::Statement {
            statement,
            before,
            accounts,
            accepted,
            added,
            password,
        } => {
            let mut s = statement_of(store, statement)?;
            if !s.acts.contains(&n) {
                return Err(AppError::not_found(
                    "That file was added again since, so there is nothing to take back.",
                ));
            }
            if s.acts.last() != Some(&n) {
                return Err(refuse(LATER));
            }
            if s.state == State::Removed {
                return Err(refuse(
                    "That statement was taken out since. Undo that first.",
                ));
            }
            if s.state == State::Counted {
                count::take_out(store, statement)?;
            }
            s.acts.pop();
            s.restore(&before);
            s.accounts = accounts;
            store.put_statement(s)?;
            for (id, digits) in added {
                if let Some(mut account) = store.data.accounts.get(&id).cloned() {
                    account.digits.retain(|d| *d != digits);
                    store.put_account(account)?;
                }
            }
            count::retire(store, &accepted)?;
            if let Some(id) = password {
                read(run, words)?.retain(|p| p.id != id);
            }
            let detail = store
                .data
                .statements
                .get(&statement)
                .map(|s| about(store, s));
            Ok(detail
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| "A statement".into()))
        }
    }
}

pub(crate) fn undo(run: &Run, token: &str) -> Result<Change, AppError> {
    let mut withdrawn = Vec::new();
    let (detail, forgotten) = run.with(|inner| {
        let (n, step) = inner
            .store
            .undo_step(token)?
            .ok_or_else(|| AppError::not_found("That can no longer be undone."))?;
        let sender = match &step {
            Step::Sender { address, .. } => Some(address.clone()),
            _ => None,
        };
        let statement = match &step {
            Step::Statement { statement, .. } => Some(*statement),
            _ => None,
        };
        let mut words = None;
        let detail = inner.store.atomic(|store| {
            let detail = revert(run, store, n, step, &mut words, &mut withdrawn)?;
            store.forget_undo(n)?;
            Ok(detail)
        })?;
        if let Some(words) = words {
            passwords::keep(&run.dir, &words)?;
        }
        // One that is on again is looked at: what it wants may be more than before.
        if let Some(address) = sender {
            inner.post.ask_check();
            inner.post.look(address);
        }
        Ok((detail, statement))
    })?;
    if let Some(id) = forgotten {
        run.with(|inner| {
            inner.typed.remove(&id);
            Ok(())
        })?;
    }
    for token in withdrawn {
        // Without Activity there is no button to take away.
        let _ = run.ctx.amend(&token, None, false);
    }
    run.wake();
    run.post_wake();
    run.ctx.changed();
    Ok(Change {
        message: "Undone.".into(),
        undo: None,
        title: "Undone".into(),
        detail,
        item: None,
    })
}
