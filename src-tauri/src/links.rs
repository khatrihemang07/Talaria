//! Links leave Talaria: the system opens them. Only web pages and mail addresses are passed on, so
//! a mail cannot have the device open a file or start another kind of program.

use talaria_core::AppError;
use tauri::AppHandle;

/// Longer than any link worth following.
const LONGEST: usize = 8_000;

/// Whether a link may be handed to the system.
fn allowed(url: &str) -> bool {
    let starts = |scheme: &str| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    };
    url.len() <= LONGEST
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        && (starts("https://") || starts("http://") || starts("mailto:"))
}

pub(crate) fn open(app: &AppHandle, url: &str) -> Result<(), AppError> {
    if !allowed(url) {
        return Err(AppError::validation(
            "Talaria does not open that kind of link.",
        ));
    }
    hand_over(app, url)
}

#[cfg(desktop)]
fn hand_over(_app: &AppHandle, url: &str) -> Result<(), AppError> {
    // The address is one argument, and begins with a scheme, so it is never read as an option.
    let failed = |details: String| AppError {
        details: Some(details),
        ..AppError::new(talaria_core::ErrorCode::Io, "The link could not be opened.")
    };
    let status = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| failed(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(status.to_string()))
    }
}

#[cfg(target_os = "android")]
fn hand_over(app: &AppHandle, url: &str) -> Result<(), AppError> {
    crate::phone::android::open_link(app, url)
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn only_pages_and_addresses_are_opened() {
        for url in [
            "https://example.com/a?b=1#c",
            "HTTP://example.com",
            "mailto:priya@example.com?subject=Hi",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            "",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "data:text/html,hi",
            "talaria://pair",
            "-a Calculator",
            "https:/example.com",
            "https://example.com/a b",
            "https://example.com/\n",
        ] {
            assert!(!allowed(url), "{url}");
        }
        assert!(!allowed(&format!(
            "https://example.com/{}",
            "a".repeat(9_000)
        )));
    }
}
