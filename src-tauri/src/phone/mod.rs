//! A phone's host: its own small engine until it is paired, and from then on the Mac, except for
//! the few settings that are the phone's own.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use talaria_core::api::dispatch;
use talaria_core::{AppError, Caller, Engine};
use talaria_link::{Companion, CompanionStatus, Saved};

use crate::host_api::{DeviceInfo, Host};

#[cfg(target_os = "android")]
pub mod android;
mod settings;

#[cfg(test)]
mod tests;

/// What only reads: nothing is in doubt however long it takes.
const READS: [&str; 8] = [
    "engine_info",
    "modules_list",
    "settings_get",
    "module_settings_get",
    "home",
    "module_query",
    "activity_page",
    "devices_list",
];

/// The part of [`Companion`] the phone uses, so that tests can stand in for the Mac.
pub trait Remote: Send + Sync {
    /// Where it stands.
    fn status(&self) -> CompanionStatus;
    /// Asks the engine.
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError>;
    /// The last answer to the same call.
    fn saved(&self, method: &str, params: Value) -> Option<Saved>;
    /// Pairs with a scanned link.
    fn pair_link(&self, link: &str) -> Result<CompanionStatus, AppError>;
    /// Pairs with a typed address and code.
    fn pair_code(&self, address: &str, code: &str) -> Result<CompanionStatus, AppError>;
    /// Leaves the engine.
    fn unpair(&self);
}

impl Remote for Arc<Companion> {
    fn status(&self) -> CompanionStatus {
        Companion::status(self)
    }
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        Companion::call(self, method, params)
    }
    fn saved(&self, method: &str, params: Value) -> Option<Saved> {
        Companion::saved(self, method, params)
    }
    fn pair_link(&self, link: &str) -> Result<CompanionStatus, AppError> {
        Companion::pair_link(self, link)
    }
    fn pair_code(&self, address: &str, code: &str) -> Result<CompanionStatus, AppError> {
        Companion::pair_code(self, address, code)
    }
    fn unpair(&self) {
        Companion::unpair(self);
    }
}

/// Why pairing from the test hook failed, for logcat: the kind and the user's sentence, never the
/// details, which may name an address.
#[cfg(any(test, all(target_os = "android", feature = "sandbox")))]
fn failure_line(error: &AppError) -> String {
    format!(
        "Pairing from the test hook failed ({:?}): {}",
        error.code, error.message
    )
}

/// Opens the scanner and waits for a pairing link.
pub type Scanner = Box<dyn Fn() -> Result<String, AppError> + Send + Sync>;

/// A phone: its own engine, its link to the Mac and its camera.
pub struct Phone<R> {
    /// The phone's own engine: the samples in the Sandbox, otherwise only its settings.
    pub engine: Arc<Engine>,
    /// The link to the Mac.
    pub remote: R,
    /// What the phone calls itself.
    pub name: String,
    /// Whether this is the Sandbox.
    pub sandbox: bool,
    /// The QR scanner.
    pub scan: Scanner,
    /// Tells the interface that a change is still being asked about.
    pub checking: Box<dyn Fn() + Send + Sync>,
    /// How long a change may go unanswered before that is said.
    pub patience: Duration,
}

impl<R: Remote> Phone<R> {
    fn local(&self, method: &str, params: Value) -> Result<Value, AppError> {
        dispatch(&self.engine, &Caller::here(&self.engine), method, params)
    }

    /// Asks the Mac, saying so if a change takes long: an answer that is lost is asked for again.
    fn ask(&self, method: &str, params: Value) -> Result<Value, AppError> {
        if READS.contains(&method) {
            return self.remote.call(method, params);
        }
        let (answered, waiting) = mpsc::channel::<()>();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                if waiting.recv_timeout(self.patience) == Err(RecvTimeoutError::Timeout) {
                    (self.checking)();
                }
            });
            let answer = self.remote.call(method, params);
            drop(answered);
            answer
        })
    }

    /// The Mac's settings with this phone's own on top.
    fn merged(&self, mut theirs: Value) -> Result<Value, AppError> {
        settings::merge(&mut theirs, &self.local("settings_get", Value::Null)?);
        Ok(theirs)
    }

    /// The Mac's settings without insisting on the network: the phone's own settings must be
    /// changeable while the Mac is away.
    fn last_settings(&self) -> Result<Value, AppError> {
        let asked = self
            .remote
            .status()
            .reachable
            .then(|| self.remote.call("settings_get", Value::Null).ok())
            .flatten();
        let theirs = asked.or_else(|| {
            self.remote
                .saved("settings_get", Value::Null)
                .map(|s| s.value)
        });
        match theirs {
            Some(theirs) => Ok(theirs),
            None => self.local("settings_get", Value::Null),
        }
    }

    /// Splits a change between the phone and the Mac. The Mac goes first, so that a change it
    /// cannot make leaves the phone's as they were.
    fn set_settings(&self, params: Value) -> Result<Value, AppError> {
        let Some(patch) = params.get("patch").and_then(Value::as_object) else {
            // Not a patch: let the engine say what is wrong with it.
            return self.ask("settings_set", params);
        };
        let (own, theirs): (Map<_, _>, Map<_, _>) = patch
            .clone()
            .into_iter()
            .partition(|(key, _)| settings::is_own(key));
        let answer = if theirs.is_empty() {
            None
        } else {
            let params = json!({ "patch": theirs });
            Some(self.ask("settings_set", params)?)
        };
        if !own.is_empty() {
            self.local("settings_set", json!({ "patch": own }))?;
        }
        match answer {
            Some(answer) => self.merged(answer),
            None => self.merged(self.last_settings()?),
        }
    }
}

impl<R: Remote> Host for Phone<R> {
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        if !self.remote.status().paired {
            return self.local(method, params);
        }
        match method {
            "settings_get" => self.merged(self.ask(method, params)?),
            "settings_set" => self.set_settings(params),
            _ => self.ask(method, params),
        }
    }

    fn device(&self) -> DeviceInfo {
        let status = self.remote.status();
        let role = if status.paired {
            "companion"
        } else if self.sandbox {
            "samples"
        } else {
            "none"
        };
        DeviceInfo {
            platform: "android",
            name: self.name.clone(),
            role,
            engine_name: status.engine_name,
            removed: status.removed,
            can_pair: true,
        }
    }

    fn saved(&self, method: &str, params: Value) -> Option<Saved> {
        if !self.remote.status().paired {
            return None;
        }
        let mut saved = self.remote.saved(method, params)?;
        if method == "settings_get" {
            saved.value = self.merged(saved.value).ok()?;
        }
        Some(saved)
    }

    fn pair_scan(&self) -> Result<DeviceInfo, AppError> {
        let link = (self.scan)()?;
        self.pair_link(&link)
    }

    fn pair_code(&self, address: Option<&str>, code: &str) -> Result<DeviceInfo, AppError> {
        let address = address
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| AppError::validation("Enter your Mac's address."))?;
        self.remote.pair_code(address, code)?;
        Ok(self.device())
    }

    fn pair_link(&self, link: &str) -> Result<DeviceInfo, AppError> {
        if !link.starts_with("talaria://pair") {
            return Err(AppError::validation("That is not a Talaria pairing code."));
        }
        self.remote.pair_link(link)?;
        Ok(self.device())
    }

    fn pair_leave(&self) -> Result<DeviceInfo, AppError> {
        self.remote.unpair();
        Ok(self.device())
    }
}
