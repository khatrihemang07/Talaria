//! What the sample modules share.

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde_json::Value;
pub use talaria_core::api::read as input;
use talaria_core::{
    AppError, Change, ErrorCode, ItemRef, ModuleContext, SettingControl, SettingDef, SettingValue,
};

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

/// Keeps tokens unique.
static SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// What it takes to undo each thing a module has done.
pub struct Journal<T> {
    module: &'static str,
    done: Vec<(String, T)>,
}

impl<T> Journal<T> {
    pub fn new(module: &'static str) -> Self {
        Self {
            module,
            done: Vec::new(),
        }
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
        self.done.push((token.clone(), before));
        Change {
            message,
            undo: Some(token),
            title: title.into(),
            detail,
            item: id.map(|id| ItemRef::new(self.module, id)),
        }
    }

    /// Forgets an action, handing back what to restore.
    pub fn take(&mut self, token: &str) -> Result<T, AppError> {
        let at = self
            .done
            .iter()
            .position(|(done, _)| done == token)
            .ok_or_else(|| AppError::not_found("That can no longer be undone."))?;
        Ok(self.done.remove(at).1)
    }
}

pub fn undone() -> Change {
    Change {
        message: "Undone.".into(),
        undo: None,
        title: "Undone".into(),
        detail: String::new(),
        item: None,
    }
}
