//! Where to put the window: the remembered place, kept on a visible screen.

use serde::{Deserialize, Serialize};

/// A rectangle in logical points, top left origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// How much of the title bar must be on a screen for the window to be left where it was.
const GRIP_WIDTH: f64 = 120.0;
const GRIP_HEIGHT: f64 = 30.0;

fn overlap(a_start: f64, a_len: f64, b_start: f64, b_len: f64) -> f64 {
    ((a_start + a_len).min(b_start + b_len) - a_start.max(b_start)).max(0.0)
}

/// The saved window fitted to the screen it is mostly on, or `None` (centre it) when its title bar
/// could not be reached on any screen, as after unplugging a display.
pub fn place(saved: Rect, screens: &[Rect], min: (f64, f64)) -> Option<Rect> {
    if ![saved.x, saved.y, saved.w, saved.h]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    let area = |s: &Rect| overlap(saved.x, saved.w, s.x, s.w) * overlap(saved.y, saved.h, s.y, s.h);
    let screen = screens
        .iter()
        .filter(|s| {
            overlap(saved.x, saved.w, s.x, s.w) >= GRIP_WIDTH
                && overlap(saved.y, GRIP_HEIGHT, s.y, s.h) >= GRIP_HEIGHT / 2.0
        })
        .max_by(|a, b| area(a).total_cmp(&area(b)))?;
    let w = saved.w.max(min.0).min(screen.w.max(min.0));
    let h = saved.h.max(min.1).min(screen.h.max(min.1));
    Some(Rect {
        x: saved.x.min(screen.x + screen.w - w).max(screen.x),
        y: saved.y.min(screen.y + screen.h - h).max(screen.y),
        w,
        h,
    })
}

/// The Sandbox is only ever used on the built-in display. A saved window centred on it stays
/// (fitted); anything else opens centred there. `None` when there is no built-in display (lid
/// closed), meaning place the window as usual.
#[cfg_attr(not(any(test, feature = "sandbox")), allow(dead_code))]
pub fn on_builtin(
    saved: Option<Rect>,
    builtin: Option<Rect>,
    size: (f64, f64),
    min: (f64, f64),
) -> Option<Rect> {
    let screen = builtin?;
    let centred_there = |r: &Rect| {
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        x >= screen.x && x < screen.x + screen.w && y >= screen.y && y < screen.y + screen.h
    };
    if let Some(kept) = saved
        .filter(centred_there)
        .and_then(|r| place(r, &[screen], min))
    {
        return Some(kept);
    }
    let w = size.0.min(screen.w).max(min.0);
    let h = size.1.min(screen.h).max(min.1);
    Some(Rect {
        x: screen.x + ((screen.w - w) / 2.0).max(0.0),
        y: screen.y + ((screen.h - h) / 2.0).max(0.0),
        w,
        h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Rect = Rect {
        x: 0.0,
        y: 25.0,
        w: 1440.0,
        h: 875.0,
    };
    const RIGHT: Rect = Rect {
        x: 1440.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };
    const MIN: (f64, f64) = (720.0, 560.0);

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn a_visible_window_stays_put() {
        let saved = rect(100.0, 80.0, 1200.0, 780.0);
        assert_eq!(place(saved, &[MAIN, RIGHT], MIN), Some(saved));
    }

    #[test]
    fn a_window_on_an_unplugged_screen_is_centred() {
        assert_eq!(
            place(rect(1800.0, 100.0, 1200.0, 780.0), &[MAIN], MIN),
            None
        );
    }

    #[test]
    fn a_window_hanging_off_an_edge_is_pulled_in() {
        assert_eq!(
            place(rect(1000.0, 500.0, 1200.0, 780.0), &[MAIN], MIN),
            Some(rect(240.0, 120.0, 1200.0, 780.0))
        );
    }

    #[test]
    fn size_is_fitted_to_the_screen_and_the_minimum() {
        assert_eq!(
            place(rect(0.0, 25.0, 3000.0, 2000.0), &[MAIN], MIN),
            Some(MAIN)
        );
        assert_eq!(
            place(rect(10.0, 40.0, 300.0, 200.0), &[MAIN], MIN),
            Some(rect(10.0, 40.0, 720.0, 560.0))
        );
    }

    #[test]
    fn a_title_bar_above_the_screen_is_not_reachable() {
        assert_eq!(
            place(rect(100.0, -200.0, 1200.0, 780.0), &[MAIN], MIN),
            None
        );
    }

    #[test]
    fn nonsense_is_ignored() {
        assert_eq!(place(rect(f64::NAN, 0.0, 800.0, 600.0), &[MAIN], MIN), None);
        assert_eq!(place(rect(0.0, 25.0, 800.0, 600.0), &[], MIN), None);
    }

    // An external main display with the built-in one to its right, as on the desk.
    const BUILTIN: Rect = Rect {
        x: 1920.0,
        y: 30.0,
        w: 1280.0,
        h: 802.0,
    };
    const DEFAULT: (f64, f64) = (1200.0, 780.0);
    const CENTRED: Rect = Rect {
        x: 1960.0,
        y: 41.0,
        w: 1200.0,
        h: 780.0,
    };

    #[test]
    fn the_sandbox_opens_on_the_built_in_display_not_the_main_one() {
        assert_eq!(on_builtin(None, Some(BUILTIN), DEFAULT, MIN), Some(CENTRED));
    }

    #[test]
    fn a_sandbox_window_saved_on_the_external_display_comes_back_to_the_built_in_one() {
        let external = rect(100.0, 80.0, 1200.0, 780.0);
        assert_eq!(
            on_builtin(Some(external), Some(BUILTIN), DEFAULT, MIN),
            Some(CENTRED)
        );
        let saved = rect(2000.0, 80.0, 900.0, 600.0);
        assert_eq!(
            on_builtin(Some(saved), Some(BUILTIN), DEFAULT, MIN),
            Some(saved)
        );
    }

    #[test]
    fn a_large_default_is_fitted_to_the_built_in_display() {
        assert_eq!(
            on_builtin(None, Some(BUILTIN), (3000.0, 2000.0), MIN),
            Some(BUILTIN)
        );
    }

    #[test]
    fn with_no_built_in_display_the_sandbox_is_placed_as_usual() {
        assert_eq!(
            on_builtin(Some(rect(100.0, 80.0, 900.0, 600.0)), None, DEFAULT, MIN),
            None
        );
    }
}
