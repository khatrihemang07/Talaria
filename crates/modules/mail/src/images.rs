//! Fetching a web image a mail asks for, from the public internet and nowhere else.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::setup::Reach;

/// The most one image may weigh.
pub(crate) const MOST: usize = 2 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(8);
const HOPS: usize = 5;

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        // Shared by carriers, and Tailscale's.
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b))
        || a >= 240)
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(inner) = ip.to_ipv4_mapped() {
        return public_v4(inner);
    }
    let s = ip.segments();
    let carried =
        |high: u16, low: u16| public_v4(Ipv4Addr::from((u32::from(high) << 16) | u32::from(low)));
    // Only addresses given out for the internet, and not those that wrap another.
    match s[0] {
        0x2002 => carried(s[1], s[2]),
        0x2001 if s[1] == 0xdb8 || s[1] == 0 => false,
        0x0064 if s[1] == 0xff9b => s[2..6] == [0; 4] && carried(s[6], s[7]),
        first => (0x2000..0x4000).contains(&first),
    }
}

/// Whether an address is out on the internet.
pub(crate) fn public(address: SocketAddr) -> bool {
    match address.ip() {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

/// Looks a name up and refuses it when any of its addresses is out of reach, so what is checked
/// is what is connected to, on every hop.
struct Guard(Reach);

impl std::fmt::Debug for Guard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Guard")
    }
}

impl Resolver for Guard {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = DefaultResolver::default().resolve(uri, config, timeout)?;
        if found.iter().all(|address| (self.0)(*address)) {
            Ok(found)
        } else {
            Err(ureq::Error::HostNotFound)
        }
    }
}

/// Where a redirect leads.
fn join(from: &str, to: &str) -> Option<String> {
    let lower = to.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(to.into());
    }
    let from: Uri = from.parse().ok()?;
    let scheme = from.scheme_str()?;
    if to.starts_with("//") {
        return Some(format!("{scheme}:{to}"));
    }
    let host = from.authority()?;
    if to.starts_with('/') {
        return Some(format!("{scheme}://{host}{to}"));
    }
    let folder = &from.path()[..=from.path().rfind('/')?];
    Some(format!("{scheme}://{host}{folder}{to}"))
}

/// The bytes at `url`, without cookies or a referrer. `None` for anything that will not do.
pub(crate) fn fetch(url: &str, reach: &Reach, by: Instant) -> Option<Vec<u8>> {
    let end = by.min(Instant::now() + PATIENCE);
    let mut url = url.to_string();
    for _ in 0..HOPS {
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            return None;
        }
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(end.checked_duration_since(Instant::now())?))
            .build();
        let agent =
            ureq::Agent::with_parts(config, DefaultConnector::default(), Guard(reach.clone()));
        let response = agent.get(&url).call().ok()?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            let to = response.headers().get("location")?.to_str().ok()?;
            url = join(&url, to)?;
            continue;
        }
        let kind = response.headers().get("content-type")?.to_str().ok()?;
        if status != 200 || !kind.trim().to_ascii_lowercase().starts_with("image/") {
            return None;
        }
        return response
            .into_body()
            .into_with_config()
            .limit(MOST as u64)
            .read_to_vec()
            .ok();
    }
    None
}

/// How many pixels a picture says it has, from its own head. `None` when that cannot be read.
pub(crate) fn pixels(bytes: &[u8]) -> Option<u64> {
    let be = |at: usize, n: usize| {
        let part = bytes.get(at..at + n)?;
        Some(part.iter().fold(0_u64, |v, &b| v << 8 | u64::from(b)))
    };
    let le = |at: usize, n: usize| {
        let part = bytes.get(at..at + n)?;
        Some(part.iter().rev().fold(0_u64, |v, &b| v << 8 | u64::from(b)))
    };
    let (width, height) = match kind(bytes)? {
        "image/png" if bytes.get(12..16) == Some(b"IHDR") => (be(16, 4)?, be(20, 4)?),
        "image/gif" => (le(6, 2)?, le(8, 2)?),
        "image/jpeg" => {
            let mut at = 2;
            loop {
                if *bytes.get(at)? != 0xff {
                    return None;
                }
                let marker = *bytes.get(at + 1)?;
                match marker {
                    // A frame: its height and width.
                    0xc0..=0xcf if ![0xc4, 0xc8, 0xcc].contains(&marker) => {
                        break (be(at + 7, 2)?, be(at + 5, 2)?);
                    }
                    0xff => at += 1,
                    0x01 | 0xd0..=0xd8 => at += 2,
                    _ => at += 2 + usize::try_from(be(at + 2, 2)?).ok()?,
                }
            }
        }
        "image/webp" => match bytes.get(12..16)? {
            b"VP8 " => (le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff),
            b"VP8L" if bytes.get(20) == Some(&0x2f) => {
                let both = le(21, 4)?;
                ((both & 0x3fff) + 1, ((both >> 14) & 0x3fff) + 1)
            }
            b"VP8X" => (le(24, 3)? + 1, le(27, 3)? + 1),
            _ => return None,
        },
        _ => return None,
    };
    width.checked_mul(height).filter(|&n| n > 0)
}

/// The kind of picture, by its first bytes. Never SVG.
pub(crate) fn kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_on_the_internet_are_public() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.101.1.1",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:7f00:1::",
            "::7f00:1",
        ] {
            let ip: IpAddr = ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
            assert!(!public(SocketAddr::new(ip, 80)), "{ip}");
        }
        for ip in ["93.184.216.34", "2606:4700::1111"] {
            let ip: IpAddr = ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
            assert!(public(SocketAddr::new(ip, 443)), "{ip}");
        }
    }
}
