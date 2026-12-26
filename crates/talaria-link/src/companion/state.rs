//! `companion.json`: which engine this device belongs to.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::net::files;

const FILE: &str = "companion.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Kept {
    /// The engine's key, in hex; absent when not paired.
    pub engine_key: Option<String>,
    /// What the engine calls this device.
    pub device_id: Option<String>,
    /// Set while this device's own request to be removed is out.
    pub leaving: bool,
    pub engine_name: Option<String>,
    pub addresses: Vec<String>,
    pub port: u16,
    pub removed: bool,
    /// The engine's contract, and each module's.
    pub contract: String,
    pub modules: BTreeMap<String, String>,
}

impl Kept {
    /// Nothing, if there is no file or it cannot be read: the device pairs again.
    pub(crate) fn load(dir: &Path) -> Self {
        std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self, dir: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        files::write_private(&dir.join(FILE), &bytes)
    }
}
