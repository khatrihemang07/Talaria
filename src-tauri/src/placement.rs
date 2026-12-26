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
}
