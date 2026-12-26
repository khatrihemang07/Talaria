//! The built interface, as the link serves it to browsers: only files that are in the build.

use std::collections::HashSet;

use talaria_link::{WebFile, WebFiles};
use tauri::{AssetResolver, Runtime};

/// Tauri's embedded interface.
pub struct Embedded<R: Runtime> {
    resolver: AssetResolver<R>,
    known: HashSet<String>,
}

impl<R: Runtime> Embedded<R> {
    /// Lists what the build holds.
    pub fn new(resolver: AssetResolver<R>) -> Self {
        let known = resolver.iter().map(|(path, _)| path.into_owned()).collect();
        Self { resolver, known }
    }
}

impl<R: Runtime> WebFiles for Embedded<R> {
    fn get(&self, path: &str) -> Option<WebFile> {
        // Tauri answers any unknown path with the front page, so only exact files are asked for.
        let path = self.known.get(path)?;
        Some(WebFile {
            content_type: content_type(path).into(),
            body: self.resolver.get(path.clone())?.bytes,
        })
    }
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("webmanifest") => "application/manifest+json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interfaces_files_have_their_types() {
        assert_eq!(content_type("/index.html"), "text/html; charset=utf-8");
        assert_eq!(
            content_type("/assets/index-Ab12.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            content_type("/assets/index-Cd34.css"),
            "text/css; charset=utf-8"
        );
        assert_eq!(content_type("/assets/figtree.woff2"), "font/woff2");
        assert_eq!(content_type("/assets/unknown"), "application/octet-stream");
    }
}
