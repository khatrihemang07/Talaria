//! Which addresses an endpoint may have. `https` anywhere; plain `http` only for this machine, the
//! local network and Tailscale, so a key is never sent unencrypted across the internet.

use std::net::IpAddr;

use talaria_core::AppError;
use ureq::http::Uri;

/// Checks a typed address and returns it trimmed, without a trailing slash.
pub(crate) fn check(typed: &str) -> Result<String, AppError> {
    let address = typed.trim().trim_end_matches('/');
    let invalid = || AppError::validation("Enter a web address such as https://example.com/v1.");
    let uri: Uri = address.parse().map_err(|_| invalid())?;
    let host = uri
        .host()
        .filter(|host| !host.is_empty())
        .ok_or_else(invalid)?;
    if uri.query().is_some() || address.contains('#') {
        return Err(invalid());
    }
    if uri.authority().is_some_and(|a| a.as_str().contains('@')) {
        return Err(AppError::validation(
            "Take the user name and password out of the address. Put a key in the API key field.",
        ));
    }
    match uri.scheme_str() {
        Some("https") => Ok(address.to_owned()),
        Some("http") if is_local(host) => Ok(address.to_owned()),
        Some("http") => Err(AppError::validation(
            "Use https. Plain http is only for this device, your network or Tailscale.",
        )),
        _ => Err(invalid()),
    }
}

/// This machine, the local network (private, link-local and `.local` names) or Tailscale
/// (its CGNAT range, its IPv6 range and `.ts.net` names).
pub(crate) fn is_local(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                let [a, b, ..] = v4.octets();
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    // Tailscale's 100.64.0.0/10.
                    || (a == 100 && (b & 0xc0) == 64)
            }
            IpAddr::V6(v6) => {
                let first = v6.segments()[0];
                v6.is_loopback()
                    // Unique local (fc00::/7, which includes Tailscale's) and link-local.
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80
            }
        };
    }
    let name = bare.to_ascii_lowercase();
    let labels: Vec<&str> = name.split('.').collect();
    name == "localhost" || labels.last() == Some(&"local") || labels.ends_with(&["ts", "net"])
}
