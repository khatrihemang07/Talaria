//! `devices.json`: the paired devices and browser access. A browser's token is kept only as its
//! SHA-256.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use talaria_core::{AppError, DeviceKind};

use crate::net::files;
use crate::net::identity::PublicKey;
use crate::net::{same, sha256};

const FILE: &str = "devices.json";
/// Removed Android keys remembered, so that they can be told they were removed.
const REMEMBERED: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    /// An Android device's key, in hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The SHA-256 of a browser's token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub last_seen: Option<String>,
    /// `last_seen` in seconds since 1970.
    #[serde(default)]
    pub seen_at: u64,
}

/// An Android key that was removed.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Removed {
    key: String,
    /// When the device was first sent the answer saying so, in milliseconds since 1970.
    told_at: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Contents {
    version: u32,
    browser_access: bool,
    app_port: Option<u16>,
    devices: Vec<Device>,
    removed: Vec<Removed>,
}

pub(crate) struct Store {
    path: PathBuf,
    contents: Contents,
}

fn unsaved(e: std::io::Error) -> AppError {
    AppError::io("The paired devices could not be saved.", e)
}

impl Store {
    /// A file that cannot be read is moved aside: nothing in it can be trusted, so nothing is
    /// paired.
    pub(crate) fn open(dir: &Path) -> Result<Self, AppError> {
        let path = dir.join(FILE);
        let contents = match std::fs::read(&path) {
            Ok(bytes) => {
                files::tighten(&path).map_err(unsaved)?;
                if let Ok(read) = serde_json::from_slice(&bytes) {
                    read
                } else {
                    std::fs::rename(&path, path.with_extension("broken")).map_err(unsaved)?;
                    Contents::default()
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Contents::default(),
            Err(e) => return Err(AppError::io("The paired devices could not be read.", e)),
        };
        Ok(Self { path, contents })
    }

    fn save(&mut self) -> Result<(), AppError> {
        self.contents.version = 1;
        let bytes = serde_json::to_vec_pretty(&self.contents)
            .map_err(|e| AppError::io("The paired devices could not be saved.", e))?;
        files::write_private(&self.path, &bytes).map_err(unsaved)
    }

    pub(crate) fn devices(&self) -> &[Device] {
        &self.contents.devices
    }

    pub(crate) fn get(&self, id: &str) -> Option<&Device> {
        self.contents.devices.iter().find(|d| d.id == id)
    }

    pub(crate) fn by_key(&self, key: &PublicKey) -> Option<&Device> {
        let key = key.to_hex();
        self.devices().iter().find(|d| d.key.as_ref() == Some(&key))
    }

    /// The browser holding `token`. Every stored hash is compared, each in constant time.
    pub(crate) fn by_token(&self, token: &str) -> Option<&Device> {
        let hash = sha256(token.as_bytes());
        self.devices().iter().fold(None, |found, device| {
            let held = device.token.as_deref().unwrap_or_default();
            if same(held.as_bytes(), hash.as_bytes()) {
                Some(device)
            } else {
                found
            }
        })
    }

    pub(crate) fn was_removed(&self, key: &PublicKey) -> bool {
        let key = key.to_hex();
        self.contents.removed.iter().any(|r| r.key == key)
    }

    /// Whether a removed device has yet to hear of it, or was told less than `grace` ago and
    /// may not have received the answer.
    pub(crate) fn has_waiting(&self, now: u64, grace: u64) -> bool {
        let mut removed = self.contents.removed.iter();
        removed.any(|r| r.told_at.is_none_or(|at| now < at.saturating_add(grace)))
    }

    /// Notes that a removed device has been sent the answer. Whether that was the first time.
    pub(crate) fn told(&mut self, key: &PublicKey, now: u64) -> bool {
        let key = key.to_hex();
        let untold = self.contents.removed.iter_mut().find(|r| r.key == key);
        let Some(removed) = untold.filter(|r| r.told_at.is_none()) else {
            return false;
        };
        removed.told_at = Some(now);
        // At worst it is told once more after a restart.
        let _ = self.save();
        true
    }

    /// Every Android key TLS lets in: paired ones, and removed ones so they hear of it.
    pub(crate) fn keys(&self) -> impl Iterator<Item = PublicKey> + '_ {
        self.devices()
            .iter()
            .filter_map(|d| d.key.as_deref())
            .chain(self.contents.removed.iter().map(|r| r.key.as_str()))
            .filter_map(PublicKey::from_hex)
    }

    pub(crate) fn has_android(&self) -> bool {
        self.devices().iter().any(|d| d.kind == DeviceKind::Android)
    }

    /// Adds `device`, replacing one with the same key. Nothing changes if it cannot be saved.
    pub(crate) fn add(&mut self, device: Device) -> Result<(), AppError> {
        let before = (self.contents.devices.clone(), self.contents.removed.clone());
        if let Some(key) = &device.key {
            self.contents
                .devices
                .retain(|d| d.key.as_ref() != Some(key));
            self.contents.removed.retain(|r| r.key != *key);
        }
        self.contents.devices.push(device);
        self.save().inspect_err(|_| {
            (self.contents.devices, self.contents.removed) = before;
        })
    }

    /// Removes a device. It is gone at once, even if that cannot be saved.
    pub(crate) fn remove(&mut self, id: &str) -> Result<(), AppError> {
        let Some(at) = self.contents.devices.iter().position(|d| d.id == id) else {
            return Err(AppError::not_found("That device is no longer paired."));
        };
        if let Some(key) = self.contents.devices.remove(at).key {
            self.contents.removed.push(Removed { key, told_at: None });
            // Those that have heard are forgotten first.
            while self.contents.removed.len() > REMEMBERED {
                let oldest = self
                    .contents
                    .removed
                    .iter()
                    .position(|r| r.told_at.is_some());
                self.contents.removed.remove(oldest.unwrap_or(0));
            }
        }
        self.save()
    }

    /// Notes that a device was heard from, writing at most once every `every` seconds.
    pub(crate) fn seen(&mut self, id: &str, now: u64, every: u64, text: impl Fn() -> String) {
        let Some(device) = self.contents.devices.iter_mut().find(|d| d.id == id) else {
            return;
        };
        if device.last_seen.is_none() || now >= device.seen_at.saturating_add(every) {
            device.seen_at = now;
            device.last_seen = Some(text());
            // Losing a `lastSeen` is nothing; the next one is tried in its turn.
            let _ = self.save();
        }
    }

    pub(crate) fn browser_access(&self) -> bool {
        self.contents.browser_access
    }

    pub(crate) fn set_browser_access(&mut self, on: bool) -> Result<(), AppError> {
        let before = self.contents.browser_access;
        self.contents.browser_access = on;
        self.save()
            .inspect_err(|_| self.contents.browser_access = before)
    }

    pub(crate) fn app_port(&self) -> Option<u16> {
        self.contents.app_port
    }

    pub(crate) fn set_app_port(&mut self, port: Option<u16>) {
        if self.contents.app_port != port {
            self.contents.app_port = port;
            // Only a preference for the next launch.
            let _ = self.save();
        }
    }
}
