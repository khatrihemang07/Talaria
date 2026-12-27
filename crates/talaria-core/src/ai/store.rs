//! The `[ai]` table of `settings.toml`. Never a key in it.
//!
//! An entry that cannot be used is passed over when reading and left in the file as it is, so
//! every change here touches only the entry it is about.

use std::collections::BTreeSet;

use serde::Deserialize;
use toml::{Table, Value};

use super::types::{AiChoice, AiTarget, AiTool};
use crate::settings::{Store, table_mut};
use crate::{AppError, ErrorCode};

const SECTION: &str = "ai";
const CONNECTIONS: &str = "connections";
const DEFAULT: &str = "default";
const MODULES: &str = "modules";
/// The keys an [`AiTarget`] is written with.
const TARGET: [&str; 6] = [
    "kind",
    "address",
    "model",
    "tool",
    "token_file",
    LIGHT_MODEL,
];
pub(crate) const LIGHT_MODEL: &str = "light_model";
/// What Claude is asked for light work unless the user says otherwise: the tool's own name for its
/// small model, which stays current as models change.
const CLAUDE_LIGHT: &str = "haiku";

pub(crate) struct Saved {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) target: AiTarget,
    /// Absent in files from before there was light work.
    pub(crate) light_model: Option<String>,
}

impl Saved {
    /// The target as light work asks it.
    pub(crate) fn light(&self) -> AiTarget {
        let mut target = self.target.clone();
        match (&mut target, &self.light_model) {
            (AiTarget::Endpoint { model, .. }, Some(light)) => model.clone_from(light),
            (AiTarget::Tool { model, .. }, Some(light)) => *model = Some(light.clone()),
            (AiTarget::Tool { tool, model, .. }, None) if *tool == AiTool::Claude => {
                *model = Some(CLAUDE_LIGHT.into());
            }
            _ => {}
        }
        target
    }
}

/// The connections as they are stored now.
pub(crate) struct Book<'a> {
    /// In the order they were added.
    pub(crate) connections: Vec<Saved>,
    table: Option<&'a Table>,
}

impl<'a> Book<'a> {
    pub(crate) fn read(store: &'a Store) -> Self {
        let table = store.table(SECTION);
        let mut seen = BTreeSet::new();
        let connections = table
            .and_then(|t| t.get(CONNECTIONS))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(saved)
            .filter(|c| seen.insert(c.id.clone()))
            .collect();
        Self { connections, table }
    }

    pub(crate) fn get(&self, id: &str) -> Option<&Saved> {
        self.connections.iter().find(|c| c.id == id)
    }

    /// As [`Self::get`], saying so when there is none.
    pub(crate) fn find(&self, id: &str) -> Result<&Saved, AppError> {
        self.get(id)
            .ok_or_else(|| AppError::not_found("That AI connection no longer exists."))
    }

    /// The stored default, else the first.
    pub(crate) fn default_id(&self) -> Option<&str> {
        let stored = self.table.and_then(|t| t.get(DEFAULT));
        let chosen = stored.and_then(Value::as_str).and_then(|id| self.get(id));
        chosen
            .or_else(|| self.connections.first())
            .map(|c| c.id.as_str())
    }

    pub(crate) fn choice(&self, module: &str) -> AiChoice {
        self.table
            .and_then(|t| t.get(MODULES))
            .and_then(Value::as_table)
            .and_then(|t| t.get(module))
            .and_then(|v| v.clone().try_into().ok())
            .unwrap_or_default()
    }

    /// The connection a module uses, or why it has none.
    pub(crate) fn resolve(&self, module: &str, name: &str) -> Result<&Saved, AppError> {
        let missing = |reason: String| AppError::new(ErrorCode::Prerequisite, reason);
        let id = match self.choice(module) {
            AiChoice::Off => {
                return Err(missing(format!(
                    "AI is off for {name}. Turn it on in Settings, AI."
                )));
            }
            AiChoice::Default => self.default_id().map(String::from),
            AiChoice::Connection { id } => Some(id),
        };
        let Some(id) = id else {
            return Err(missing("Add an AI connection in Settings, AI.".into()));
        };
        // Never another one in its place: that would send the module's data somewhere unasked.
        self.get(&id).ok_or_else(|| {
            missing(format!(
                "The AI connection chosen for {name} is gone. Choose another in Settings, AI."
            ))
        })
    }
}

/// Whether a module has a connection to use.
pub(crate) fn usable(store: &Store, module: &str) -> bool {
    Book::read(store).resolve(module, module).is_ok()
}

fn saved(value: &Value) -> Option<Saved> {
    let table = value.as_table()?;
    let text = |key| table.get(key).and_then(Value::as_str);
    Some(Saved {
        id: text("id").filter(|id| !id.is_empty())?.into(),
        name: text("name").filter(|name| !name.is_empty())?.into(),
        target: AiTarget::deserialize(value.clone()).ok()?,
        light_model: text(LIGHT_MODEL)
            .filter(|m| !m.is_empty())
            .map(Into::into),
    })
}

fn is(entry: &Value, id: &str) -> bool {
    entry.get("id").and_then(Value::as_str) == Some(id)
}

/// Adds a connection at the end, or rewrites the one with this id where it is.
pub(crate) fn put(doc: &mut Table, id: &str, name: &str, target: &Table, make_default: bool) {
    let Some(ai) = table_mut(doc, SECTION) else {
        return;
    };
    if make_default {
        ai.insert(DEFAULT.into(), id.into());
    }
    let list = ai
        .entry(CONNECTIONS)
        .or_insert_with(|| Value::Array(Vec::new()));
    if !list.is_array() {
        *list = Value::Array(Vec::new());
    }
    let Some(list) = list.as_array_mut() else {
        return;
    };
    // An entry passed over for the same id would otherwise hide this one.
    let at = list
        .iter()
        .position(|e| saved(e).is_some_and(|c| c.id == id));
    let mut entry = at
        .and_then(|at| list[at].as_table().cloned())
        .unwrap_or_default();
    entry.retain(|key, _| !TARGET.contains(&key));
    entry.extend(target.clone());
    entry.insert("id".into(), id.into());
    entry.insert("name".into(), name.into());
    match at {
        Some(at) => list[at] = Value::Table(entry),
        None => list.push(Value::Table(entry)),
    }
}

/// Removes a connection; the modules that used it go back to the default.
pub(crate) fn remove(doc: &mut Table, id: &str, next_default: Option<&str>) {
    let Some(ai) = table_mut(doc, SECTION) else {
        return;
    };
    if let Some(list) = ai.get_mut(CONNECTIONS).and_then(Value::as_array_mut) {
        list.retain(|entry| !is(entry, id));
    }
    if let Some(next) = next_default {
        ai.insert(DEFAULT.into(), next.into());
    } else if ai.get(DEFAULT).and_then(Value::as_str) == Some(id) {
        ai.remove(DEFAULT);
    }
    if let Some(modules) = ai.get_mut(MODULES).and_then(Value::as_table_mut) {
        modules.retain(|_, choice| !is(choice, id));
    }
}

pub(crate) fn set_default(doc: &mut Table, id: &str) {
    if let Some(ai) = table_mut(doc, SECTION) {
        ai.insert(DEFAULT.into(), id.into());
    }
}

/// `choice` is absent for the default, which is what a module without an entry uses.
pub(crate) fn set_choice(doc: &mut Table, module: &str, choice: Option<Value>) {
    let Some(ai) = table_mut(doc, SECTION) else {
        return;
    };
    let modules = ai
        .entry(MODULES)
        .or_insert_with(|| Value::Table(Table::new()));
    if !modules.is_table() {
        *modules = Value::Table(Table::new());
    }
    if let Some(modules) = modules.as_table_mut() {
        match choice {
            Some(choice) => modules.insert(module.into(), choice),
            None => modules.remove(module),
        };
    }
}
