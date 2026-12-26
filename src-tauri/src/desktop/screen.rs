//! Sandbox only: the built-in display's usable area, so testing never lands on an external one.

use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::CGDisplayIsBuiltin;
use objc2_foundation::{NSNumber, NSString};

use crate::placement::Rect;

/// In logical points from the primary display's top left, as windows are placed. `None` when
/// the lid is closed, or off the main thread.
pub fn builtin() -> Option<Rect> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    // Cocoa measures upwards from the bottom of the primary display, which is listed first.
    let top = screens.iter().next()?.frame().size.height;
    let key = NSString::from_str("NSScreenNumber");
    screens.iter().find_map(|screen| {
        let number = screen.deviceDescription().objectForKey(&key)?;
        let display = number.downcast::<NSNumber>().ok()?.unsignedIntValue();
        if !CGDisplayIsBuiltin(display) {
            return None;
        }
        let area = screen.visibleFrame();
        Some(Rect {
            x: area.origin.x,
            y: top - area.origin.y - area.size.height,
            w: area.size.width,
            h: area.size.height,
        })
    })
}
