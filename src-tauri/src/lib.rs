//! Talaria's host: it builds the engine, opens one window and passes calls through. The rules
//! all live in `talaria-core`.

use std::error::Error;
use std::sync::Arc;
use std::sync::mpsc;

use serde_json::Value;
use talaria_core::{AppError, ErrorCode};
use talaria_link::Saved;
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[cfg(desktop)]
mod count;
#[cfg(desktop)]
mod desktop;
#[cfg(desktop)]
mod engine_host;
mod host;
mod host_api;
mod identity;
mod links;
#[cfg(all(desktop, feature = "sandbox"))]
mod pair_file;
#[cfg(any(mobile, test))]
mod phone;
#[cfg_attr(not(desktop), allow(dead_code))]
mod placement;
mod theme;
#[cfg(desktop)]
mod web;

use host_api::{DeviceInfo, Host};

const SANDBOX: bool = cfg!(feature = "sandbox");
/// Told to the interface when what it shows may be stale.
const CHANGED: &str = "engine-changed";

/// Restyles the Android system bars whenever the interface's theme changes.
#[cfg(target_os = "android")]
const ANDROID_BRIDGE: &str = include_str!("android_bridge.js");

/// Modules and the link may read files or wait, so nothing here runs on the main thread.
async fn blocking<T: Send + 'static>(
    host: State<'_, Arc<dyn Host>>,
    work: impl FnOnce(&dyn Host) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let host = Arc::clone(&host);
    tauri::async_runtime::spawn_blocking(move || work(host.as_ref()))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// The whole API.
#[tauri::command]
async fn call(
    host: State<'_, Arc<dyn Host>>,
    method: String,
    params: Value,
) -> Result<Value, AppError> {
    blocking(host, move |h| h.call(&method, params)).await
}

/// About the device the interface is on.
#[tauri::command]
async fn device(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| Ok(h.device())).await
}

/// What was last seen of one answer.
#[tauri::command]
async fn saved(
    host: State<'_, Arc<dyn Host>>,
    method: String,
    params: Value,
) -> Result<Option<Saved>, AppError> {
    blocking(host, move |h| Ok(h.saved(&method, params))).await
}

/// Pairs by scanning the code on the Mac.
#[tauri::command]
async fn pair_scan(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| h.pair_scan()).await
}

/// Pairs with a typed address and code.
#[tauri::command]
async fn pair_code(
    host: State<'_, Arc<dyn Host>>,
    address: Option<String>,
    code: String,
) -> Result<DeviceInfo, AppError> {
    blocking(host, move |h| h.pair_code(address.as_deref(), &code)).await
}

/// Stops being a companion.
#[tauri::command]
async fn pair_leave(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| h.pair_leave()).await
}

/// Opens a link outside Talaria: a page in the browser, or a new mail.
#[tauri::command]
async fn open_link(app: tauri::AppHandle, url: String) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || links::open(&app, &url))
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

    let resources = app.path().resource_dir()?;
    let engine = Arc::new(host::engine(data_dir, resources).map_err(|e| e.message)?);
    app.manage(Arc::clone(&engine));

    let settings = engine.settings();
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .initialization_script(theme::first_paint(settings.theme));
    #[cfg(target_os = "android")]
    let window = window.initialization_script(ANDROID_BRIDGE);
    // The page takes dropped files itself; Tauri's own handler would keep them from it.
    #[cfg(desktop)]
    let window = desktop::window(app.handle(), window, &settings).disable_drag_drop_handler();
    let window = window.build()?;
    #[cfg(desktop)]
    desktop::built(&window);
    #[cfg(not(desktop))]
    let _ = window;

    // The listeners must not call back into the engine or the link, so they only wake a thread.
    let (wake, changes) = mpsc::channel::<()>();
    #[cfg(desktop)]
    let link = {
        let host = engine_host::EngineHost::new(Arc::clone(&engine), app.asset_resolver());
        let link = host.link().map(Arc::clone);
        if let Some(link) = &link {
            let wake = wake.clone();
            // A code shown, cancelled or run out is said here and nowhere else.
            link.on_change(move || {
                let _ = wake.send(());
            });
            #[cfg(feature = "sandbox")]
            offer_pairing_file(link, engine.data_dir());
            app.manage(Arc::clone(link));
        }
        app.manage::<Arc<dyn Host>>(Arc::new(host));
        link
    };
    #[cfg(target_os = "android")]
    app.manage(phone::android::start(app.handle(), Arc::clone(&engine)));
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
            #[cfg(desktop)]
            if let Some(link) = &link {
                link.changed();
            }
            if let Err(e) = handle.emit(CHANGED, ()) {
                eprintln!("could not tell the interface about a change: {e}");
            }
            #[cfg(desktop)]
            desktop::follow(&handle);
        }
    });
    Ok(())
}

/// For testing a phone without its camera; see `pair_file`.
#[cfg(all(desktop, feature = "sandbox"))]
fn offer_pairing_file(link: &Arc<talaria_link::Link>, data_dir: &std::path::Path) {
    let Some(path) = pair_file::wanted(data_dir) else {
        return;
    };
    let weak = Arc::downgrade(link);
    let write = move || {
        let text = weak.upgrade().and_then(|link| link.pairing_link());
        if let Err(e) = pair_file::keep(&path, text.as_deref()) {
            eprintln!("could not write the pairing file: {e}");
        }
    };
    // Removes what an earlier run may have left.
    write();
    link.on_change(write);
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

    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        call, ready, device, saved, pair_scan, pair_code, pair_leave, open_link
    ]);
    #[cfg(target_os = "android")]
    let builder = builder.plugin(phone::android::plugin());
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
