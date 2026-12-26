//! The saved copy: one AES-256-GCM file per answer, named by hashes. It is only ever read.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::net::{files, random, sha256};
use crate::{Saved, Vault};

/// The most `module_query` answers kept besides each module's `list`.
const MOST_QUERIES: usize = 200;
/// The prefix of those.
const QUERY: &str = "q-";

#[derive(Serialize, Deserialize)]
struct Entry {
    value: Value,
    at: u64,
}

pub(crate) struct Copies {
    dir: PathBuf,
    vault: Arc<dyn Vault>,
}

/// Whether answers to `method` are kept.
pub(crate) fn kept(method: &str) -> bool {
    matches!(
        method,
        "engine_info" | "modules_list" | "settings_get" | "home" | "module_query"
    )
}

/// The same call gives the same text, however its parameters were ordered.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for key in keys {
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                canonical(&map[key], out);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for item in items {
                canonical(item, out);
                out.push(',');
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

fn module_tag(module: &str) -> String {
    sha256(module.as_bytes())[..16].into()
}

/// The file of one call.
fn name(method: &str, params: &Value) -> String {
    let mut text = format!("{method}\n");
    canonical(params, &mut text);
    let hash = sha256(text.as_bytes());
    match params["module"].as_str() {
        Some(module) if method == "module_query" => {
            let prefix = if params["name"] == "list" {
                "l-"
            } else {
                QUERY
            };
            format!("{prefix}{}-{hash}.bin", module_tag(module))
        }
        _ => format!("o-{hash}.bin"),
    }
}

impl Copies {
    pub(crate) fn new(dir: &Path, vault: Arc<dyn Vault>) -> Self {
        Self {
            dir: dir.join("saved"),
            vault,
        }
    }

    fn key(&self) -> Option<LessSafeKey> {
        let bytes = self.vault.key().ok()?;
        UnboundKey::new(&AES_256_GCM, &bytes)
            .ok()
            .map(LessSafeKey::new)
    }

    /// Keeps an answer. A copy that cannot be written is simply not there later.
    pub(crate) fn put(&self, method: &str, params: &Value, value: &Value, at: u64) {
        let file = name(method, params);
        let entry = Entry {
            value: value.clone(),
            at,
        };
        let sealed = || {
            let mut data = serde_json::to_vec(&entry).ok()?;
            let nonce = random::<NONCE_LEN>()?;
            self.key()?
                .seal_in_place_append_tag(
                    Nonce::assume_unique_for_key(nonce),
                    // A file renamed to another call's name does not open.
                    Aad::from(file.as_bytes()),
                    &mut data,
                )
                .ok()?;
            Some([nonce.as_slice(), &data].concat())
        };
        let Some(bytes) = sealed() else {
            return;
        };
        if files::write_private(&self.dir.join(&file), &bytes).is_ok() && file.starts_with(QUERY) {
            self.trim();
        }
    }

    pub(crate) fn get(&self, method: &str, params: &Value) -> Option<Saved> {
        let file = name(method, params);
        let mut bytes = std::fs::read(self.dir.join(&file)).ok()?;
        if bytes.len() < NONCE_LEN {
            return None;
        }
        let mut data = bytes.split_off(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(&bytes).ok()?;
        let plain = self
            .key()?
            .open_in_place(nonce, Aad::from(file.as_bytes()), &mut data)
            .ok()?;
        let entry: Entry = serde_json::from_slice(plain).ok()?;
        Some(Saved {
            value: entry.value,
            at: entry.at,
        })
    }

    fn files(&self) -> impl Iterator<Item = (String, PathBuf, SystemTime)> {
        std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().into_string().ok()?;
                let written = entry.metadata().ok()?.modified().ok()?;
                Some((name, entry.path(), written))
            })
    }

    fn trim(&self) {
        let mut queries: Vec<_> = self
            .files()
            .filter(|(name, ..)| name.starts_with(QUERY))
            .collect();
        queries.sort_by_key(|(.., written)| *written);
        let excess = queries.len().saturating_sub(MOST_QUERIES);
        for (_, path, _) in queries.into_iter().take(excess) {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Drops what a module answered, once its contract changed.
    pub(crate) fn drop_module(&self, module: &str) {
        let tag = format!("-{}-", module_tag(module));
        for (name, path, _) in self.files() {
            if name.contains(&tag) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    pub(crate) fn erase(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
