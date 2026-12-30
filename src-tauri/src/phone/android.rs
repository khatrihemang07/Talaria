//! The phone's link to Android: what `LinkPlugin.kt` is asked for, and what `LinkBridge.kt` says
//! when Talaria comes to the front or leaves and when the network changes.
// JNI finds these functions by their names, which Rust counts as unsafe to promise.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::jboolean;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use talaria_core::{AppError, Engine, ErrorCode};
use talaria_link::{Companion, Pace, Vault};
use tauri::plugin::mobile::PluginInvokeError;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, Wry};

use super::{EngineLink, Phone};
use crate::host_api::Host;

struct Kotlin(PluginHandle<Wry>);

/// Registers `LinkPlugin.kt`.
pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("talaria-android")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.hemang.talaria", "LinkPlugin")?;
            app.manage(Kotlin(handle));
            Ok(())
        })
        .build()
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Key {
    key: Vec<u8>,
}

#[derive(Deserialize)]
struct Scanned {
    link: String,
}

fn ask<T: DeserializeOwned>(
    handle: &PluginHandle<Wry>,
    command: &str,
    payload: Value,
) -> Result<T, AppError> {
    handle
        .run_mobile_plugin(command, payload)
        .map_err(|e| match e {
            // Kotlin's rejections are sentences for the user.
            PluginInvokeError::InvokeRejected(rejected) => {
                AppError::validation(rejected.message.unwrap_or_default())
            }
            other => AppError {
                details: Some(other.to_string()),
                ..AppError::new(ErrorCode::Internal, "Something went wrong.")
            },
        })
}

/// Hands a link, already checked, to whichever app on the phone opens it.
pub(crate) fn open_link(app: &AppHandle, url: &str) -> Result<(), AppError> {
    let kotlin = app.state::<Kotlin>();
    ask::<Value>(&kotlin.0, "openLink", serde_json::json!({ "url": url })).map(|_| ())
}

/// The saved copy's key and the phone's name, fetched once at launch.
struct Keys {
    key: Result<[u8; 32], AppError>,
    name: String,
}

impl Vault for Keys {
    fn key(&self) -> Result<[u8; 32], AppError> {
        self.key.clone()
    }

    fn device_name(&self) -> String {
        self.name.clone()
    }
}

/// What Android said, kept because it speaks before the app is set up.
struct Early {
    front: bool,
    #[cfg(feature = "sandbox")]
    link: Option<String>,
}

static EARLY: Mutex<Early> = Mutex::new(Early {
    front: true,
    #[cfg(feature = "sandbox")]
    link: None,
});

static PHONE: OnceLock<(AppHandle, Arc<dyn Host>, Arc<Companion>)> = OnceLock::new();

fn early() -> MutexGuard<'static, Early> {
    EARLY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Builds the phone's host and tells the interface when the link has news.
pub fn start(app: &AppHandle, engine: Arc<Engine>) -> Arc<dyn Host> {
    let handle = app.state::<Kotlin>().0.clone();
    let name = ask::<Name>(&handle, "deviceName", Value::Null)
        .map_or_else(|_| "Android phone".into(), |n| n.name);
    let key = ask::<Key>(&handle, "dataKey", Value::Null).and_then(|k| {
        k.key
            .try_into()
            .map_err(|_| AppError::new(ErrorCode::Internal, "The key has the wrong size."))
    });
    let vault = Keys {
        key,
        name: name.clone(),
    };
    let companion = Arc::new(Companion::open(
        engine.data_dir().join("link"),
        crate::SANDBOX,
        Arc::new(vault),
        Pace::default(),
    ));
    let scan = move || ask::<Scanned>(&handle, "scan", Value::Null).map(|scanned| scanned.link);
    let host: Arc<dyn Host> = Arc::new(Phone {
        engine,
        link: Arc::clone(&companion),
        name,
        sandbox: crate::SANDBOX,
        scan: Box::new(scan),
    });

    watch(app, &companion);
    let _ = PHONE.set((app.clone(), Arc::clone(&host), Arc::clone(&companion)));
    companion.foreground(early().front);
    #[cfg(feature = "sandbox")]
    {
        let link = early().link.take();
        if let Some(link) = link {
            pair(app.clone(), Arc::clone(&host), link);
        }
    }
    host
}

/// `checking` while a lost answer is asked for again; `device-changed` when this device's standing
/// changes, `engine-changed` with what was touched otherwise.
fn watch(app: &AppHandle, companion: &Arc<Companion>) {
    let told = app.clone();
    companion.on_checking(move || {
        if let Err(e) = told.emit("checking", ()) {
            eprintln!("could not tell the interface it is checking: {e}");
        }
    });
    let app = app.clone();
    let weak = Arc::downgrade(companion);
    let last = Mutex::new(EngineLink::status(companion));
    companion.on_change(move |changes| {
        let Some(companion) = weak.upgrade() else {
            return;
        };
        let status = EngineLink::status(&companion);
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        let said = if *last == status {
            app.emit(crate::CHANGED, changes)
        } else {
            app.emit("device-changed", ())
        };
        *last = status;
        if let Err(e) = said {
            eprintln!("could not tell the interface about a change: {e}");
        }
    });
}

/// Pairs off the main thread with a link the test hook handed over.
#[cfg(feature = "sandbox")]
fn pair(app: AppHandle, host: Arc<dyn Host>, link: String) {
    std::thread::spawn(move || {
        let paired = host.pair_link(&link);
        if let Err(e) = &paired {
            let note = serde_json::json!({ "message": super::failure_line(e) });
            // Nothing to do if even the log cannot be written.
            let _ = ask::<Value>(&app.state::<Kotlin>().0, "warn", note);
        }
        if let Err(e) = app.emit("device-changed", ()) {
            eprintln!("could not tell the interface about a change: {e}");
        }
    });
}

/// `LinkBridge.nativeForeground(front)`: `onStart` is true, `onStop` false.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_talaria_LinkBridge_nativeForeground(
    _env: JNIEnv,
    _class: JClass,
    front: jboolean,
) {
    let front = front != 0;
    early().front = front;
    if let Some((_, _, companion)) = PHONE.get() {
        companion.foreground(front);
    }
}

/// `LinkBridge.nativeNetworkChanged()`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_talaria_LinkBridge_nativeNetworkChanged(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Some((_, _, companion)) = PHONE.get() {
        companion.network_changed();
    }
}

/// `SandboxPairing.nativeSandboxPair(link)`: pairing without a camera, for testing. Not in the
/// real app.
#[cfg(feature = "sandbox")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_talaria_SandboxPairing_nativeSandboxPair(
    mut env: JNIEnv,
    _class: JClass,
    link: jni::objects::JString,
) {
    let Ok(link) = env.get_string(&link).map(String::from) else {
        return;
    };
    match PHONE.get() {
        Some((app, host, _)) => pair(app.clone(), Arc::clone(host), link),
        None => early().link = Some(link),
    }
}
