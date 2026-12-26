//! What the sample modules share.

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use talaria_core::{
    ActivityEntry, AppError, Change, ErrorCode, ItemRef, ModuleContext, SettingControl, SettingDef,
    SettingValue, Timed, UndoToken,
};

use crate::{TIME, TODAY};

/// Reads an action's or query's input; `null` counts as empty.
pub fn input<T: DeserializeOwned>(value: Value) -> Result<T, AppError> {
    let value = if value.is_null() {
        Value::Object(Map::new())
    } else {
        value
    };
    serde_json::from_value(value).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::validation("The request was not understood.")
    })
}

pub fn output(value: impl Serialize) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::new(ErrorCode::Internal, "The reply could not be written.")
    })
}

/// True when the module's folder is new, or was removed: time to load the samples.
pub fn fresh_folder(ctx: &ModuleContext) -> Result<bool, AppError> {
    let marker = ctx.data_dir().join("sample");
    if marker.exists() {
        return Ok(false);
    }
    fs::write(marker, "Invented data.\n")
        .map_err(|e| AppError::io("The sample data could not be set up.", e))?;
    Ok(true)
}

pub fn text_setting(ctx: Option<&ModuleContext>, key: &str) -> String {
    match ctx.and_then(|c| c.settings().remove(key)) {
        Some(SettingValue::Text(text)) => text,
        _ => String::new(),
    }
}

pub fn flag_setting(ctx: Option<&ModuleContext>, key: &str) -> bool {
    matches!(
        ctx.and_then(|c| c.settings().remove(key)),
        Some(SettingValue::Bool(true))
    )
}

pub fn setting(key: &str, label: &str, help: Option<&str>, control: SettingControl) -> SettingDef {
    SettingDef {
        key: key.into(),
        label: label.into(),
        help: help.map(Into::into),
        group: None,
        control,
    }
}

pub fn choice(default: &str, options: &[(&str, &str)]) -> SettingControl {
    SettingControl::Choice {
        default: default.into(),
        options: options
            .iter()
            .map(|(value, label)| talaria_core::ChoiceOption {
                value: (*value).into(),
                label: (*label).into(),
            })
            .collect(),
    }
}

pub fn line(default: &str, multiline: bool) -> SettingControl {
    SettingControl::Text {
        default: default.into(),
        multiline,
        placeholder: None,
    }
}

/// Orders activity across modules and keeps tokens unique.
static SEQUENCE: AtomicU64 = AtomicU64::new(1);

struct Done<T> {
    token: String,
    before: T,
    entry: Timed<ActivityEntry>,
}

/// What a module has done, with what it takes to undo each thing.
pub struct Journal<T> {
    module: &'static str,
    seeded: Vec<Timed<ActivityEntry>>,
    done: Vec<Done<T>>,
}

impl<T> Journal<T> {
    pub fn new(module: &'static str) -> Self {
        Self {
            module,
            seeded: Vec::new(),
            done: Vec::new(),
        }
    }

    /// Something done before today, which cannot be undone.
    pub fn seed(&mut self, date: &str, when: &str, title: &str, detail: &str, id: &str) {
        self.seeded.push(Timed {
            at: date.into(),
            value: ActivityEntry {
                title: title.into(),
                detail: detail.into(),
                when: when.into(),
                item: Some(ItemRef::new(self.module, id)),
                undo: None,
            },
        });
    }

    /// Remembers an action and returns the result to give the user.
    pub fn record(
        &mut self,
        before: T,
        message: String,
        title: &str,
        detail: String,
        id: Option<&str>,
    ) -> Change {
        let number = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let token = format!("{}-{number}", self.module);
        let undo = UndoToken {
            module: self.module.into(),
            token: token.clone(),
        };
        let entry = Timed {
            at: format!("{TODAY}T{TIME}.{number:020}"),
            value: ActivityEntry {
                title: title.into(),
                detail,
                when: TIME.into(),
                item: id.map(|id| ItemRef::new(self.module, id)),
                undo: Some(undo),
            },
        };
        self.done.push(Done {
            token: token.clone(),
            before,
            entry,
        });
        Change {
            message,
            undo: Some(token),
        }
    }

    /// Forgets an action, handing back what to restore.
    pub fn take(&mut self, token: &str) -> Result<T, AppError> {
        let at = self
            .done
            .iter()
            .position(|d| d.token == token)
            .ok_or_else(|| AppError::not_found("That can no longer be undone."))?;
        Ok(self.done.remove(at).before)
    }

    pub fn activity(&self) -> Vec<Timed<ActivityEntry>> {
        self.done
            .iter()
            .map(|d| &d.entry)
            .chain(&self.seeded)
            .cloned()
            .collect()
    }
}

pub fn undone() -> Change {
    Change {
        message: "Undone.".into(),
        undo: None,
    }
}
