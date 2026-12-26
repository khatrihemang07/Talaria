//! The window background and first paint follow the theme, so nothing flashes.

use talaria_core::Theme;
use tauri::webview::Color;

/// `--page` in the interface's tokens, light.
#[cfg_attr(not(desktop), allow(dead_code))]
pub const LIGHT: Color = Color(0xfd, 0xfd, 0xfb, 0xff);
/// `--page` in the interface's tokens, dark.
#[cfg_attr(not(desktop), allow(dead_code))]
pub const DARK: Color = Color(0x1b, 0x1b, 0x19, 0xff);

/// Sets the saved theme on `<html>` before the interface has read its settings.
pub fn first_paint(theme: Theme) -> String {
    let choice = match theme {
        Theme::Light => "\"light\"",
        Theme::Dark => "\"dark\"",
        Theme::System => "matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'",
    };
    format!(
        "addEventListener('DOMContentLoaded', () => {{ document.documentElement.dataset.theme = {choice}; }});"
    )
}
