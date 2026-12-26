//! The one window: its remembered place, its theme, and closing that only hides it.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use talaria_core::{CoreSettings, Theme};
use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent, Wry};

use crate::placement::{self, Rect};
use crate::{SANDBOX, theme};

const SIZE: (f64, f64) = (1200.0, 780.0);
const MIN: (f64, f64) = (720.0, 560.0);
/// A page that never says it is ready is shown anyway, so the app is never invisible.
const PATIENCE: Duration = Duration::from_millis(1500);
const FILE: &str = "window.json";

/// The last normal (not full screen, not minimised) place of the window.
#[derive(Default)]
pub struct Geometry(Mutex<Option<Rect>>);

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join(FILE))
}

fn saved(app: &AppHandle) -> Option<Rect> {
    let text = fs::read_to_string(file(app)?).ok()?;
    let saved = serde_json::from_str(&text).ok()?;
    let screens: Vec<Rect> = app
        .available_monitors()
        .ok()?
        .iter()
        .map(|m| {
            let (area, scale) = (m.work_area(), m.scale_factor());
            Rect {
                x: f64::from(area.position.x) / scale,
                y: f64::from(area.position.y) / scale,
                w: f64::from(area.size.width) / scale,
                h: f64::from(area.size.height) / scale,
            }
        })
        .collect();
    placement::place(saved, &screens, MIN)
}

/// Writes the remembered place.
pub fn save(app: &AppHandle) {
    let geometry = *app
        .state::<Geometry>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (Some(rect), Some(path)) = (geometry, file(app)) else {
        return;
    };
    let written = serde_json::to_string(&rect)
        .map_err(std::io::Error::other)
        .and_then(|text| {
            let temporary = path.with_extension("json.tmp");
            fs::write(&temporary, text)?;
            fs::rename(temporary, path)
        });
    if let Err(e) = written {
        eprintln!("could not remember the window's place: {e}");
    }
}

fn remember(window: &Window) {
    if window.is_fullscreen().unwrap_or(true) || window.is_minimized().unwrap_or(true) {
        return;
    }
    let (Ok(scale), Ok(position), Ok(size)) = (
        window.scale_factor(),
        window.outer_position(),
        window.inner_size(),
    ) else {
        return;
    };
    let rect = Rect {
        x: f64::from(position.x) / scale,
        y: f64::from(position.y) / scale,
        w: f64::from(size.width) / scale,
        h: f64::from(size.height) / scale,
    };
    let geometry = window.state::<Geometry>();
    *geometry.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(rect);
}

fn native_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

fn paint(window: &WebviewWindow) {
    let dark = window.theme().is_ok_and(|t| t == tauri::Theme::Dark);
    if let Err(e) = window.set_background_color(Some(if dark { theme::DARK } else { theme::LIGHT }))
    {
        eprintln!("could not colour the window: {e}");
    }
}

/// Theme, background and traffic lights as the settings say.
pub fn apply(app: &AppHandle, settings: &CoreSettings) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if let Err(e) = window.set_theme(native_theme(settings.theme)) {
        eprintln!("could not set the theme: {e}");
    }
    paint(&window);
    #[cfg(target_os = "macos")]
    super::lights::place(&window, settings.sidebar_collapsed);
}

/// Adds the Mac window's shape to the builder.
pub fn window<'a>(
    app: &AppHandle,
    builder: WebviewWindowBuilder<'a, Wry, tauri::App>,
    settings: &CoreSettings,
) -> WebviewWindowBuilder<'a, Wry, tauri::App> {
    let title = if SANDBOX {
        "Talaria Sandbox"
    } else {
        "Talaria"
    };
    let dark = matches!(settings.theme, Theme::Dark);
    let mut builder = builder
        .title(title)
        .min_inner_size(MIN.0, MIN.1)
        .theme(native_theme(settings.theme))
        .background_color(if dark { theme::DARK } else { theme::LIGHT })
        // Hidden until the interface has painted its first frame: see `reveal`.
        .visible(false);
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true);
    }
    builder = match saved(app) {
        Some(r) => builder.inner_size(r.w, r.h).position(r.x, r.y),
        None => builder.inner_size(SIZE.0, SIZE.1).center(),
    };
    builder
}

/// Whether the window has been shown since launch.
#[derive(Default)]
pub struct Revealed(AtomicBool);

/// Notes that the window has been shown, and says whether that is news.
pub fn mark_revealed(app: &AppHandle) -> bool {
    !app.state::<Revealed>().0.swap(true, Ordering::SeqCst)
}

/// Shows the window the first time; later calls leave a window the user has closed alone.
pub fn reveal(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !mark_revealed(app) {
        return;
    }
    if let Err(e) = window.show().and_then(|()| window.set_focus()) {
        eprintln!("could not show the window: {e}");
    }
    #[cfg(target_os = "macos")]
    super::lights::place(
        &window,
        app.state::<std::sync::Arc<talaria_core::Engine>>()
            .settings()
            .sidebar_collapsed,
    );
}

/// Colours the still hidden window from the theme it resolved to, and starts the fallback.
pub fn built(window: &WebviewWindow) {
    paint(window);
    let app = window.app_handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(PATIENCE);
        reveal(&app);
    });
}

/// Window events: remember the place, hide instead of closing, keep the traffic lights put.
pub fn on_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            remember(window);
            save(window.app_handle());
            // The engine keeps working; the Dock icon brings the window back.
            api.prevent_close();
            if let Err(e) = window.hide() {
                eprintln!("could not hide the window: {e}");
            }
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember(window),
        WindowEvent::ThemeChanged(_) | WindowEvent::Focused(_) => {}
        _ => return,
    }
    // AppKit puts the traffic lights back where it likes on most of these.
    if let Some(webview) = window.get_webview_window(window.label()) {
        if matches!(event, WindowEvent::ThemeChanged(_)) {
            paint(&webview);
        }
        #[cfg(target_os = "macos")]
        if let Some(engine) = window.try_state::<std::sync::Arc<talaria_core::Engine>>() {
            super::lights::place(&webview, engine.settings().sidebar_collapsed);
        }
    }
}
