//! What the user does with a statement: its password, its accounts, counting it or not.

use talaria_core::{AppError, Change, ItemRef};

use crate::count;
use crate::ids::Id;
use crate::mask::mask;
use crate::model::{State, Statement};
use crate::passwords;
use crate::run::{Inner, Notice, Run, Typed, about, counted};
use crate::store::Store;
use crate::text::clean;
use crate::types::{MoneyAcceptInput, MoneyPasswordInput};
use crate::undo::Step;

fn statement(store: &Store, id: &str) -> Result<Statement, AppError> {
    Id::statement(id)
        .and_then(|n| store.data.statements.get(&n))
        .cloned()
        .ok_or_else(|| AppError::not_found("That statement is not here any more."))
}

/// A statement that waits for this.
fn stopped(store: &Store, id: &str, state: State) -> Result<Statement, AppError> {
    let s = statement(store, id)?;
    if s.state != state {
        return Err(AppError::validation(
            "That statement no longer waits for this.",
        ));
    }
    Ok(s)
}

fn change(message: &str, undo: String, title: &str, detail: String, id: u64) -> Change {
    Change {
        message: message.into(),
        undo: Some(undo),
        title: title.into(),
        detail,
        item: Some(ItemRef::new("money", &Id::Statement(id).to_string())),
    }
}

/// The step that takes a user's change to a statement back, as it stands before the change.
struct Made {
    accounts: Vec<u64>,
    added: Vec<(u64, String)>,
    password: Option<u64>,
}

impl Made {
    fn nothing() -> Self {
        Self {
            accounts: Vec::new(),
            added: Vec::new(),
            password: None,
        }
    }

    /// Keeps the step and notes it on the statement. Returns the token.
    fn keep(self, store: &mut Store, before: &Statement) -> Result<String, AppError> {
        let n = store.keep_undo(&Step::Statement {
            statement: before.id,
            before: before.before(),
            accounts: before.accounts.clone(),
            accepted: self.accounts,
            added: self.added,
            password: self.password,
        })?;
        if let Some(mut s) = store.data.statements.get(&before.id).cloned() {
            s.acts.push(n);
            store.put_statement(s)?;
        }
        store.token(n)
    }
}

pub(crate) fn password(run: &Run, input: MoneyPasswordInput) -> Result<Change, AppError> {
    if input.password.is_empty() || input.password.len() > 200 {
        return Err(AppError::validation("Type the file's password."));
    }
    let change = run.with(|inner| {
        let before = stopped(&inner.store, &input.id, State::Password)?;
        let mut keep = None;
        let asker = run.ctx.asker();
        let change = inner.store.atomic(|store| {
            let mut made = Made::nothing();
            let saved = passwords::load(&run.dir)?;
            let new = !saved
                .iter()
                .any(|p| !p.removed && p.secret == input.password);
            if input.keep && new {
                made.password = Some(store.next()?);
            }
            keep = made.password;
            let mut s = before.clone();
            s.state = State::Waiting;
            s.wrong = false;
            s.trying = true;
            s.asker.clone_from(&asker);
            store.put_statement(s)?;
            let token = made.keep(store, &before)?;
            Ok(change(
                "Reading it.",
                token,
                "Password entered",
                format!("For {}", mask(&before.file, None)),
                before.id,
            ))
        })?;
        let secret = input.password.clone();
        let token = change.undo.clone().unwrap_or_default();
        inner.typed.insert(
            before.id,
            Typed {
                secret,
                keep,
                token,
            },
        );
        Ok(change)
    })?;
    run.wake();
    Ok(change)
}

/// After accounts are accepted, others that waited for one of them move on.
fn move_on(store: &mut Store, now: &str) -> Result<Vec<Notice>, AppError> {
    let waiting: Vec<u64> = store
        .data
        .statements
        .values()
        .filter(|s| s.state == State::Account)
        .map(|s| s.id)
        .collect();
    let mut notices = Vec::new();
    for id in waiting {
        if count::advance(store, id, now)? {
            notices.push(counted(store, id)?);
        }
    }
    Ok(notices)
}

pub(crate) fn accept(run: &Run, input: MoneyAcceptInput) -> Result<Change, AppError> {
    let now = run.now();
    let (change, notices) = run.with(|inner: &mut Inner| {
        let before = stopped(&inner.store, &input.id, State::Account)?;
        inner.store.atomic(|store| {
            let mut s = before.clone();
            let Some(answer) = s.answer.clone() else {
                return Err(AppError::validation(
                    "That statement has to be added again.",
                ));
            };
            let mut made = Made::nothing();
            let groups = unknown(store, &s);
            let mut names = Vec::new();
            for (n, sections) in (0..).zip(&groups) {
                let section = &answer.statements[sections[0]];
                let chosen = input
                    .accounts
                    .iter()
                    .find(|a| a.id == Id::NewAccount(n).to_string())
                    .ok_or_else(|| AppError::validation("Say which each account is."))?;
                let id = if let Some(same) = &chosen.same {
                    let mut account = Id::account(same)
                        .and_then(|n| store.data.accounts.get(&n))
                        .filter(|a| a.live)
                        .cloned()
                        .ok_or_else(|| AppError::validation("That account is not here."))?;
                    if account.kind != chosen.kind {
                        return Err(AppError::validation("That account is of another kind."));
                    }
                    if let Some(digits) = count::visible_digits(section)
                        && !account.digits.contains(&digits)
                    {
                        account.digits.push(digits.clone());
                        made.added.push((account.id, digits));
                    }
                    let id = account.id;
                    names.push(mask(store.data.account_name(&account), None));
                    store.put_account(account)?;
                    id
                } else {
                    let name = clean(&chosen.name, 40);
                    if name.is_empty() {
                        return Err(AppError::validation("Give the account a name."));
                    }
                    if count::name_taken(store, &name, None) {
                        return Err(AppError::validation(count::TAKEN));
                    }
                    names.push(mask(&name, None));
                    let id = count::new_account(store, section, &name, chosen.kind)?;
                    made.accounts.push(id);
                    id
                };
                for &i in sections {
                    s.accounts[i] = Some(id);
                }
            }
            store.put_statement(s)?;
            let token = made.keep(store, &before)?;
            let mut notices = Vec::new();
            count::advance(store, before.id, &now)?;
            notices.extend(move_on(store, &now)?);
            let change = change(
                "Account added.",
                token,
                "Account added",
                names.join(", "),
                before.id,
            );
            Ok((change, notices))
        })
    })?;
    run.record(notices);
    Ok(change)
}

/// The sections of a statement whose account is not here, those about the same one together.
pub(crate) fn unknown(store: &Store, s: &Statement) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let sections = s
        .answer
        .as_ref()
        .map(|a| a.statements.as_slice())
        .unwrap_or_default();
    for (i, section) in sections.iter().enumerate() {
        let known = s
            .accounts
            .get(i)
            .copied()
            .flatten()
            .is_some_and(|a| store.data.accounts.get(&a).is_some_and(|a| a.live))
            || count::account_of(store, section).is_some();
        if known {
            continue;
        }
        let key = count::new_key(section);
        match groups
            .iter_mut()
            .find(|g| count::new_key(&sections[g[0]]) == key)
        {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups
}

pub(crate) fn count_anyway(run: &Run, id: &str) -> Result<Change, AppError> {
    let now = run.now();
    run.with(|inner| {
        let before = stopped(&inner.store, id, State::Figures)?;
        inner.store.atomic(|store| {
            let mut s = before.clone();
            s.forced = true;
            store.put_statement(s)?;
            let token = Made::nothing().keep(store, &before)?;
            count::advance(store, before.id, &now)?;
            let detail = store
                .data
                .statements
                .get(&before.id)
                .map(|s| about(store, s))
                .unwrap_or_default();
            Ok(change(
                "Counted.",
                token,
                "Statement counted anyway",
                detail,
                before.id,
            ))
        })
    })
}

pub(crate) fn leave_out(run: &Run, id: &str) -> Result<Change, AppError> {
    run.with(|inner| {
        let before = statement(&inner.store, id)?;
        // One whose outcome could not be kept still says it waits.
        let stuck = before.state == State::Waiting && inner.stuck.contains_key(&before.id);
        if !before.state.stop() && before.state != State::Failed && !stuck {
            return Err(AppError::validation("That statement is not waiting."));
        }
        let change = inner.store.atomic(|store| {
            let failed = before.state == State::Failed || stuck;
            let mut s = before.clone();
            s.state = State::LeftOut;
            store.put_statement(s)?;
            let token = Made::nothing().keep(store, &before)?;
            let (message, title) = if failed {
                ("Dismissed.", "File dismissed")
            } else {
                ("Left out.", "Statement left out")
            };
            let detail = about(store, &before);
            Ok(change(message, token, title, detail, before.id))
        })?;
        inner.stuck.remove(&before.id);
        Ok(change)
    })
}

pub(crate) fn remove(run: &Run, id: &str) -> Result<Change, AppError> {
    run.with(|inner| {
        let before = statement(&inner.store, id)?;
        if before.state != State::Counted {
            return Err(AppError::validation("That statement is not counted."));
        }
        inner.store.atomic(|store| {
            let detail = about(store, &before);
            count::take_out(store, before.id)?;
            let mut s = before.clone();
            s.state = State::Removed;
            store.put_statement(s)?;
            let n = store.keep_undo(&Step::Removed {
                statement: before.id,
            })?;
            Ok(change(
                "Statement removed.",
                store.token(n)?,
                "Statement removed",
                detail,
                before.id,
            ))
        })
    })
}
