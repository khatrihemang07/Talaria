//! The window background and first paint follow the theme, so nothing flashes.

use talaria_core::Theme;
use tauri::webview::Color;

/// `--page` in the interface's tokens, light.
#[cfg_attr(not(desktop), allow(dead_code))]
pub const LIGHT: Color = Color(0xfd, 0xfd, 0xfb, 0xff);
/// `--page` in the interface's tokens, dark.
#[cfg_attr(not(desktop), allow(dead_code))]
pub const DARK: Color = Color(0x1b, 0x1b, 0x19, 0xff);

/// Whether the window should be dark: the saved choice, or else how the system looks.
#[cfg_attr(not(desktop), allow(dead_code))]
pub fn dark(choice: Theme, system_dark: bool) -> bool {
    match choice {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => system_dark,
    }
}

/// Sets the saved theme on `<html>` before anything is drawn (ui/index.html has the colours), and
/// again once parsed, over what the interface guessed from its last run.
pub fn first_paint(theme: Theme) -> String {
    let choice = match theme {
        Theme::Light => "\"light\"",
        Theme::Dark => "\"dark\"",
        Theme::System => "matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'",
    };
    format!(
        "(() => {{ const paint = () => {{ const root = document.documentElement; \
         if (root) root.dataset.theme = {choice}; }}; \
         paint(); addEventListener('DOMContentLoaded', paint); }})();"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_choice_beats_the_system_and_system_follows_it() {
        for system_dark in [false, true] {
            assert!(!dark(Theme::Light, system_dark));
            assert!(dark(Theme::Dark, system_dark));
            assert_eq!(dark(Theme::System, system_dark), system_dark);
        }
    }
}
