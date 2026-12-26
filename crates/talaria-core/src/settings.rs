//! The one settings file: versioned TOML, replaced atomically, unknown keys kept.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use toml::{Table, Value};

use crate::{AppError, CoreSettings, ErrorCode};

const FILE: &str = "settings.toml";
const VERSION: i64 = 1;

pub(crate) struct Store {
    path: PathBuf,
    doc: Table,
    /// Set when the file must not be written.
    frozen: bool,
    pub(crate) notice: Option<String>,
    pub(crate) first_launch: bool,
}

impl Store {
    /// `sections` are the top-level names that must be tables; anything else is kept as it is.
    pub(crate) fn open(dir: &Path, sections: &[&str]) -> Result<Self, AppError> {
        fs::create_dir_all(dir)
            .map_err(|e| AppError::io("The data folder could not be created.", e))?;
        let mut store = Self {
            path: dir.join(FILE),
            doc: Table::new(),
            frozen: false,
            notice: None,
            first_launch: false,
        };
        match fs::read(&store.path) {
            Ok(bytes) => store.load(&bytes, sections)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => store.first_launch = true,
            Err(e) => {
                store.frozen = true;
                store.notice = Some(format!(
                    "Your settings could not be opened ({e}). Defaults are in use and nothing will be saved."
                ));
            }
        }
        Ok(store)
    }

    fn load(&mut self, bytes: &[u8], sections: &[&str]) -> Result<(), AppError> {
        let parsed = std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.parse::<Table>().ok());
        let version = parsed
            .as_ref()
            .and_then(|t| t.get("version"))
            .and_then(Value::as_integer);
        match (parsed, version) {
            (Some(doc), Some(v)) if v > VERSION => {
                self.doc = doc;
                self.frozen = true;
                self.notice = Some(
                    "Your settings were written by a newer Talaria. They are left untouched, so changes cannot be saved."
                        .into(),
                );
            }
            (Some(doc), Some(VERSION))
                if sections
                    .iter()
                    .all(|&s| doc.get(s).is_none_or(Value::is_table)) =>
            {
                self.doc = doc;
            }
            _ => self.set_aside()?,
        }
        Ok(())
    }

    fn set_aside(&mut self) -> Result<(), AppError> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut name = format!("settings.damaged-{stamp}.toml");
        let mut n = 1;
        while self.path.with_file_name(&name).exists() {
            n += 1;
            name = format!("settings.damaged-{stamp}-{n}.toml");
        }
        fs::rename(&self.path, self.path.with_file_name(&name))
            .map_err(|e| AppError::io("The unreadable settings file could not be moved.", e))?;
        // A defaults file now, so the next launch is not taken for the first one.
        self.update(|_| {})?;
        self.notice = Some(format!(
            "Your settings could not be read, so defaults are in use. The old file was kept as {name}."
        ));
        Ok(())
    }

    /// Applies `change` and saves; nothing changes if saving fails.
    pub(crate) fn update(&mut self, change: impl FnOnce(&mut Table)) -> Result<(), AppError> {
        if self.frozen {
            return Err(AppError::new(
                ErrorCode::Io,
                "Settings cannot be saved because the settings file is protected.",
            ));
        }
        let mut next = self.doc.clone();
        change(&mut next);
        next.insert("version".into(), Value::Integer(VERSION));
        self.write(&next)?;
        self.doc = next;
        Ok(())
    }

    fn write(&self, doc: &Table) -> Result<(), AppError> {
        let failed = |e: &dyn std::fmt::Display| AppError::io("Settings could not be saved.", e);
        let text = toml::to_string(doc).map_err(|e| failed(&e))?;
        let temp = self.path.with_extension("toml.tmp");
        let mut file = fs::File::create(&temp).map_err(|e| failed(&e))?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|e| failed(&e))?;
        fs::rename(&temp, &self.path).map_err(|e| failed(&e))
    }

    pub(crate) fn table(&self, name: &str) -> Option<&Table> {
        self.doc.get(name).and_then(Value::as_table)
    }

    /// The core settings; a key with an unusable value falls back to its default.
    pub(crate) fn core(&self) -> CoreSettings {
        let mut settings = CoreSettings::default();
        let Some(table) = self.table("core") else {
            return settings;
        };
        for (key, value) in table {
            if let Ok(next) = merge_core(&settings, key, value) {
                settings = next;
            }
        }
        settings
    }
}

/// `settings` with one key replaced, or why that is not possible.
pub(crate) fn merge_core(
    settings: &CoreSettings,
    key: &str,
    value: impl serde::Serialize,
) -> Result<CoreSettings, AppError> {
    let invalid = || AppError::validation(format!("That is not a valid value for {key}."));
    let mut json = serde_json::to_value(settings).map_err(|_| invalid())?;
    let slot = json
        .get_mut(key)
        .ok_or_else(|| AppError::validation(format!("There is no setting called {key}.")))?;
    *slot = serde_json::to_value(value).map_err(|_| invalid())?;
    let next: CoreSettings = serde_json::from_value(json).map_err(|_| invalid())?;
    if !(200..=340).contains(&next.sidebar_width) {
        return Err(AppError::validation(
            "The sidebar must be between 200 and 340 wide.",
        ));
    }
    Ok(next)
}

/// The mutable table called `name`, created if absent.
pub(crate) fn table_mut<'a>(doc: &'a mut Table, name: &str) -> Option<&'a mut Table> {
    doc.entry(name)
        .or_insert_with(|| Value::Table(Table::new()))
        .as_table_mut()
}
