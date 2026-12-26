//! Talaria's host: it builds the engine, opens one window and passes calls through. The rules
//! all live in `talaria-core`.

use std::error::Error;
use std::sync::Arc;
use std::sync::mpsc;

use serde_json::Value;
use talaria_core::{AppError, Caller, Engine, ErrorCode};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[cfg(desktop)]
mod count;
#[cfg(desktop)]
mod desktop;
mod host;
mod identity;
#[cfg_attr(not(desktop), allow(dead_code))]
mod placement;
mod theme;

const SANDBOX: bool = cfg!(feature = "sandbox");
/// Told to the interface when what it shows may be stale.
const CHANGED: &str = "engine-changed";

/// Restyles the Android system bars whenever the interface's theme changes.
#[cfg(target_os = "android")]
const ANDROID_BRIDGE: &str = include_str!("android_bridge.js");

/// The whole API. Modules may read files or wait, so it never runs on the main thread.
#[tauri::command]
async fn call(
    engine: State<'_, Arc<Engine>>,
    method: String,
    params: Value,
) -> Result<Value, AppError> {
    let engine = Arc::clone(&engine);
    tauri::async_runtime::spawn_blocking(move || {
        let caller = Caller::here(&engine);
        talaria_core::api::dispatch(&engine, &caller, &method, params)
    })
    .await
    .map_err(|e| AppError {
        details: Some(e.to_string()),
        ..AppError::new(ErrorCode::Internal, "Something went wrong.")
    })?
}

/// The interface has painted its first frame.
#[tauri::command]
fn ready(app: tauri::AppHandle) {
    #[cfg(desktop)]
    desktop::reveal(&app);
    // Android shows its own window.
    #[cfg(not(desktop))]
    let _ = app;
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    #[cfg(target_os = "android")]
    identity::check(identity::package_of(&data_dir), SANDBOX)?;

    let engine = Arc::new(host::engine(data_dir).map_err(|e| e.message)?);
    app.manage(Arc::clone(&engine));

    let settings = engine.settings();
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .initialization_script(theme::first_paint(settings.theme));
    #[cfg(target_os = "android")]
    let window = window.initialization_script(ANDROID_BRIDGE);
    #[cfg(desktop)]
    let window = desktop::window(app.handle(), window, &settings);
    let window = window.build()?;
    #[cfg(desktop)]
    desktop::built(&window);
    #[cfg(not(desktop))]
    let _ = window;

    // The listener must not call back into the engine, so it only wakes a thread.
    let (wake, changes) = mpsc::channel::<()>();
    engine.on_change(move || {
        // Fails only once the app is quitting.
        let _ = wake.send(());
    });
    #[cfg(desktop)]
    desktop::follow(app.handle());
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        while changes.recv().is_ok() {
            // One refresh covers a burst of changes.
            while changes.try_recv().is_ok() {}
            if let Err(e) = handle.emit(CHANGED, ()) {
                eprintln!("could not tell the interface about a change: {e}");
            }
            #[cfg(desktop)]
            desktop::follow(&handle);
        }
    });
    Ok(())
}

/// App entry point (desktop `main` and the Android library entry).
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(desktop)]
    if let Err(e) = identity::check(&context.config().identifier, SANDBOX) {
        eprintln!("fatal: {e}");
        std::process::exit(1);
    }

    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![call, ready]);
    #[cfg(desktop)]
    let builder = desktop::configure(builder);

    let app = builder.setup(setup).build(context);
    match app {
        Ok(app) => app.run(|handle, event| {
            #[cfg(desktop)]
            desktop::on_run_event(handle, &event);
            #[cfg(not(desktop))]
            let _ = (handle, event);
        }),
        Err(e) => {
            eprintln!("fatal: {e}");
            std::process::exit(1);
        }
    }
}
