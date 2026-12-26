//! Places the traffic lights to suit the sidebar: inset when it is open, centred and closer
//! together in the 64 point rail. The system only offers one fixed position, so this moves them.

use objc2_app_kit::{NSView, NSWindow, NSWindowButton};
use tauri::WebviewWindow;

const RAIL: f64 = 64.0;
/// Gap between the buttons in the rail, tighter than the system's so all three fit.
const RAIL_GAP: f64 = 4.0;
const OPEN_LEFT: f64 = 16.0;
/// Distance from the top of the window to the buttons' centres, matching the sidebar's top row.
const OPEN_CENTRE: f64 = 26.0;
const RAIL_CENTRE: f64 = 18.0;

/// Moves the buttons on the main thread.
pub fn place(window: &WebviewWindow, rail: bool) {
    let target = window.clone();
    let moved = window.run_on_main_thread(move || {
        if !target.is_fullscreen().unwrap_or(true)
            && let Ok(pointer) = target.ns_window()
        {
            move_buttons(pointer, rail);
        }
    });
    if let Err(e) = moved {
        eprintln!("could not place the window buttons: {e}");
    }
}

#[allow(unsafe_code)]
fn move_buttons(pointer: *mut std::ffi::c_void, rail: bool) {
    // SAFETY: Tauri hands out the live NSWindow, and this runs on the main thread.
    let Some(window) = (unsafe { pointer.cast::<NSWindow>().as_ref() }) else {
        return;
    };
    let buttons = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .map(|kind| window.standardWindowButton(kind));
    let [Some(close), Some(minimise), Some(zoom)] = buttons else {
        return;
    };
    // SAFETY: the buttons sit in the title bar view, inside its container; both outlive this call.
    let Some(container) = (unsafe { close.superview().and_then(|v| v.superview()) }) else {
        return;
    };
    let size = NSView::frame(&close).size;
    let (left, step, centre) = if rail {
        let step = size.width + RAIL_GAP;
        ((RAIL - (2.0 * step + size.width)) / 2.0, step, RAIL_CENTRE)
    } else {
        // AppKit's own spacing, from before any of our moves or after it reset them.
        (OPEN_LEFT, size.width + 9.0, OPEN_CENTRE)
    };

    let mut bar = NSView::frame(&container);
    bar.size.height = 2.0 * centre;
    bar.origin.y = window.frame().size.height - bar.size.height;
    container.setFrame(bar);
    for (button, position) in [close, minimise, zoom].iter().zip([0.0, 1.0, 2.0]) {
        let mut origin = NSView::frame(button).origin;
        origin.x = left + position * step;
        origin.y = centre - size.height / 2.0;
        button.setFrameOrigin(origin);
    }
}
