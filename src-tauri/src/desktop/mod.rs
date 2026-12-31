//! Mac behaviour: one instance, the app menu, the menu bar icon, login item, and closing that
//! hides rather than quits.

use std::sync::{Arc, Mutex, PoisonError};

use talaria_core::{Changes, CoreSettings, Engine};
use talaria_link::Link;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use crate::count;
use crate::held::Held;

#[cfg(target_os = "macos")]
mod lights;
#[cfg(all(target_os = "macos", feature = "sandbox"))]
mod screen;
mod window;

pub use window::{built, reveal, window};

const OPEN: &str = "open";
const SETTINGS: &str = "settings";
const TRAY: &str = "main";

/// Brings the window back and to the front.
fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    window::mark_revealed(app);
    window::keep_to_builtin(app);
    let shown = window
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus());
    if let Err(e) = shown {
        eprintln!("could not show the window: {e}");
    }
    release(app);
}

/// Whether the window has been shown and is now closed or minimised. Only covered by another
/// app, it is not away. Main thread only.
fn away(app: &AppHandle) -> bool {
    window::was_revealed(app)
        && app.get_webview_window("main").is_some_and(|window| {
            !window.is_visible().unwrap_or(true) || window.is_minimized().unwrap_or(false)
        })
}

/// Tells the interface what changed, or keeps it for when the window is back. Everything about
/// that happens on the main thread, as the window's own events do, so nothing slips between.
fn on_main(
    app: &AppHandle,
    take: impl FnOnce(&mut Held, bool) -> Option<Changes> + Send + 'static,
) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        let away = away(&handle);
        let due = take(
            &mut handle
                .state::<Mutex<Held>>()
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            away,
        );
        if let Some(changes) = due
            && let Err(e) = handle.emit(crate::CHANGED, changes)
        {
            eprintln!("could not tell the interface about a change: {e}");
        }
    });
    if let Err(e) = queued {
        eprintln!("could not tell the interface about a change: {e}");
    }
}

/// Something changed.
pub fn tell(app: &AppHandle, changes: Changes) {
    on_main(app, move |held, away| held.hear(&changes, away));
}

/// The window may be back.
fn release(app: &AppHandle) {
    on_main(app, Held::back);
}

/// Plugins and menus, before the app is built.
pub fn configure(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        // First, so a second launch does nothing but raise this one.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(window::Geometry::default())
        .manage(window::Revealed::default())
        .manage(Mutex::new(Held::default()))
        .on_window_event(window::on_event)
        .menu(app_menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => show(app),
            SETTINGS => {
                show(app);
                // The same key press the interface already answers.
                let press = "document.body.dispatchEvent(new KeyboardEvent('keydown', \
                             { key: ',', metaKey: true, bubbles: true }))";
                if let Some(window) = app.get_webview_window("main")
                    && let Err(e) = window.eval(press)
                {
                    eprintln!("could not open Settings: {e}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
}

fn app_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let name = app.package_info().name.clone();
    let about = AboutMetadata {
        name: Some(name.clone()),
        version: Some(app.package_info().version.to_string()),
        ..AboutMetadata::default()
    };
    let application = Submenu::with_items(
        app,
        name,
        true,
        &[
            &PredefinedMenuItem::about(app, None, Some(about))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("CmdOrCtrl+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[&PredefinedMenuItem::fullscreen(app, None)?],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&application, &edit, &view, &window])
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let name = app.package_info().name.clone();
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, OPEN, format!("Open {name}"), true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(tauri::image::Image::from_bytes(include_bytes!(
            "../../icons/tray.png"
        ))?)
        .tooltip(name)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .build(app)?;
    Ok(())
}

fn menu_bar(app: &AppHandle, engine: &Engine, settings: &CoreSettings) -> tauri::Result<()> {
    if !settings.menu_bar_icon {
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    if app.tray_by_id(TRAY).is_none() {
        tray(app)?;
    }
    // Counting waits for the modules, and this is the main thread at launch. Their start is a
    // change, after which this runs again.
    if let Some(icon) = app.tray_by_id(TRAY)
        && engine.started()
    {
        // An empty title clears it; `None` leaves the old one in place on macOS.
        icon.set_title(Some(
            count::text(engine.home().waiting.len()).unwrap_or_default(),
        ))?;
    }
    Ok(())
}

/// Registers or removes the login item only when it differs from the setting, which is off
/// until the user turns it on.
fn login_item(app: &AppHandle, wanted: bool) {
    let login = app.autolaunch();
    let result = login
        .is_enabled()
        .and_then(|enabled| match (enabled, wanted) {
            (false, true) => login.enable(),
            (true, false) => login.disable(),
            _ => Ok(()),
        });
    if let Err(e) = result {
        eprintln!("could not change opening at login: {e}");
    }
}

/// Matches everything outside the interface to the settings and the engine as they are now.
pub fn follow(app: &AppHandle) {
    let engine = Arc::clone(&app.state::<Arc<Engine>>());
    let settings = engine.settings();
    if let Err(e) = menu_bar(app, &engine, &settings) {
        eprintln!("could not update the menu bar icon: {e}");
    }
    login_item(app, settings.open_at_login);
    window::apply(app, &settings);
}

/// Closing, reopening from the Dock and quitting.
pub fn on_run_event(app: &AppHandle, event: &RunEvent) {
    match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show(app),
        RunEvent::Exit => {
            window::save(app);
            // Companions first, so none asks a stopped engine.
            if let Some(link) = app.try_state::<Arc<Link>>() {
                link.stop();
            }
            if let Some(engine) = app.try_state::<Arc<Engine>>() {
                engine.shutdown();
            }
        }
        _ => {}
    }
}
