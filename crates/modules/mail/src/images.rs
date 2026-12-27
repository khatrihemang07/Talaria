//! Fetching a web image a mail asks for, from the public internet and nowhere else.

use std::io::Read as _;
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
pub(crate) fn join(from: &str, to: &str) -> Option<String> {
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
    get(url, reach, by, "image/", MOST, true).map(|(_, bytes)| bytes)
}

/// What is at `url`, or where it leads, if it says it is of `kind`: at most `most` bytes, and
/// with `whole` nothing at all of what is longer. Gives the address it was found at too.
pub(crate) fn get(
    url: &str,
    reach: &Reach,
    by: Instant,
    kind: &str,
    most: usize,
    whole: bool,
) -> Option<(String, Vec<u8>)> {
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
        let said = response.headers().get("content-type")?.to_str().ok()?;
        if status != 200 || !said.trim().to_ascii_lowercase().starts_with(kind) {
            return None;
        }
        let body = response.into_body();
        let bytes = if whole {
            body.into_with_config()
                .limit(most as u64)
                .read_to_vec()
                .ok()?
        } else {
            let mut bytes = Vec::new();
            body.into_reader()
                .take(most as u64)
                .read_to_end(&mut bytes)
                .ok()?;
            bytes
        };
        return Some((url, bytes));
    }
    None
}

fn big_endian(bytes: &[u8], at: usize, n: usize) -> Option<u64> {
    let part = bytes.get(at..at.checked_add(n)?)?;
    Some(part.iter().fold(0, |v, &b| v << 8 | u64::from(b)))
}

fn little_endian(bytes: &[u8], at: usize, n: usize) -> Option<u64> {
    let part = bytes.get(at..at.checked_add(n)?)?;
    Some(part.iter().rev().fold(0, |v, &b| v << 8 | u64::from(b)))
}

/// What a picture unpacks to: width and height, and how many frames.
type Size = (u64, u64, u64);

fn png(bytes: &[u8]) -> Option<Size> {
    if bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let (width, height) = (big_endian(bytes, 16, 4)?, big_endian(bytes, 20, 4)?);
    // A moving one says how many frames it has before its first.
    let mut frames = 1;
    let mut at = 8;
    while let (Some(length), Some(name)) = (big_endian(bytes, at, 4), bytes.get(at + 4..at + 8)) {
        match name {
            b"acTL" => frames = big_endian(bytes, at + 8, 4)?.max(1),
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        at = at.checked_add(usize::try_from(length).ok()?.checked_add(12)?)?;
    }
    Some((width, height, frames))
}

/// Where the data sub-blocks of a GIF that start at `at` end.
fn gif_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let length = usize::from(*bytes.get(at)?);
        at += 1 + length;
        if length == 0 {
            return Some(at);
        }
    }
}

/// A colour table follows a byte that says so, three bytes to a colour.
fn gif_table(packed: u8) -> usize {
    if packed & 0x80 == 0 {
        0
    } else {
        3 << ((packed & 7) + 1)
    }
}

/// Every frame of a GIF, whatever its screen says.
fn gif(bytes: &[u8]) -> Option<Size> {
    let (mut width, mut height) = (little_endian(bytes, 6, 2)?, little_endian(bytes, 8, 2)?);
    let mut at = 13 + gif_table(*bytes.get(10)?);
    let mut frames = 0;
    loop {
        match *bytes.get(at)? {
            0x21 => at = gif_blocks(bytes, at + 2)?,
            0x2c => {
                let right = little_endian(bytes, at + 1, 2)? + little_endian(bytes, at + 5, 2)?;
                let bottom = little_endian(bytes, at + 3, 2)? + little_endian(bytes, at + 7, 2)?;
                width = width.max(right);
                height = height.max(bottom);
                frames += 1;
                let table = gif_table(*bytes.get(at + 9)?);
                at = gif_blocks(bytes, at + 11 + table)?;
            }
            0x3b => break,
            _ => return None,
        }
    }
    (frames > 0).then_some((width, height, frames))
}

fn jpeg(bytes: &[u8]) -> Option<Size> {
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xff {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            _ => {
                let length = usize::try_from(big_endian(bytes, at + 2, 2)?).ok()?;
                // The whole segment has to be there.
                bytes.get(at + 1 + length)?;
                // A frame: its height and width.
                if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
                    let height = big_endian(bytes, at + 5, 2)?;
                    return Some((big_endian(bytes, at + 7, 2)?, height, 1));
                }
                at += 2 + length;
            }
        }
    }
}

/// The size a `VP8 ` or `VP8L` chunk gives for itself.
fn vp8(name: &[u8], data: &[u8]) -> Option<(u64, u64)> {
    if name == b"VP8 " {
        let side = |at| little_endian(data, at, 2).map(|n| n & 0x3fff);
        Some((side(6)?, side(8)?))
    } else if data.first() == Some(&0x2f) {
        let both = little_endian(data, 1, 4)?;
        Some(((both & 0x3fff) + 1, ((both >> 14) & 0x3fff) + 1))
    } else {
        None
    }
}

/// Every chunk of a WebP: the canvas, or anything in it that says it is larger.
fn webp(bytes: &[u8]) -> Option<Size> {
    let (mut width, mut height, mut frames) = (0, 0, 0);
    let mut at = 12;
    while at < bytes.len() {
        let name = bytes.get(at..at + 4)?;
        let length = usize::try_from(little_endian(bytes, at + 4, 4)?).ok()?;
        let data = bytes.get(at + 8..at.checked_add(8)?.checked_add(length)?)?;
        let side = |at| little_endian(data, at, 3);
        match name {
            b"VP8X" => {
                width = width.max(side(4)? + 1);
                height = height.max(side(7)? + 1);
            }
            b"VP8 " | b"VP8L" => {
                let (w, h) = vp8(name, data)?;
                width = width.max(w);
                height = height.max(h);
            }
            b"ANMF" => {
                frames += 1;
                width = width.max(side(0)? * 2 + side(6)? + 1);
                height = height.max(side(3)? * 2 + side(9)? + 1);
                // What the frame holds may claim more than the frame.
                if let (Some(name), Some(inner)) = (data.get(16..20), data.get(24..))
                    && let Some((w, h)) = vp8(name, inner)
                {
                    width = width.max(w);
                    height = height.max(h);
                }
            }
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    Some((width, height, frames.max(1)))
}

/// How many pixels a picture unpacks to, its frames together: the largest of what it says of
/// itself and of any part of it, times its frames. `None` when that cannot be read.
pub(crate) fn pixels(bytes: &[u8]) -> Option<u64> {
    let (width, height, frames) = match kind(bytes)? {
        "image/png" => png(bytes)?,
        "image/gif" => gif(bytes)?,
        "image/jpeg" => jpeg(bytes)?,
        "image/webp" => webp(bytes)?,
        _ => return None,
    };
    width
        .checked_mul(height)?
        .checked_mul(frames)
        .filter(|&n| n > 0)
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

#[cfg(test)]
mod size_tests {
    use super::*;

    /// A GIF with a screen of 1 by 1 and these frames, as (left, top, width, height).
    fn gif(frames: &[(u16, u16, u16, u16)]) -> Vec<u8> {
        let mut out = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff".to_vec();
        for &(left, top, width, height) in frames {
            out.extend([0x21, 0xf9, 4, 0, 0, 0, 0, 0, 0x2c]);
            for n in [left, top, width, height] {
                out.extend(n.to_le_bytes());
            }
            out.extend([0, 2, 2, 0x4c, 0x01, 0]);
        }
        out.push(0x3b);
        out
    }

    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8];
        out.extend(height.to_be_bytes());
        out.extend(width.to_be_bytes());
        out.extend([1, 1, 0x11, 0, 0xff, 0xd9]);
        out
    }

    fn chunk(name: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = name.to_vec();
        out.extend(u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
        out.extend(data);
        out.resize(out.len() + data.len() % 2, 0);
        out
    }

    fn webp(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body = chunks.concat();
        let mut out = b"RIFF".to_vec();
        out.extend(u32::try_from(body.len() + 4).unwrap_or(0).to_le_bytes());
        out.extend(b"WEBP");
        out.extend(body);
        out
    }

    fn three(n: u32) -> [u8; 3] {
        let b = n.to_le_bytes();
        [b[0], b[1], b[2]]
    }

    fn lossy(width: u16, height: u16) -> Vec<u8> {
        let mut data = vec![0, 0, 0, 0x9d, 0x01, 0x2a];
        data.extend(width.to_le_bytes());
        data.extend(height.to_le_bytes());
        chunk(*b"VP8 ", &data)
    }

    fn extended(width: u32, height: u32) -> Vec<u8> {
        chunk(
            *b"VP8X",
            &[&[2, 0, 0, 0][..], &three(width - 1), &three(height - 1)].concat(),
        )
    }

    fn animation(width: u32, height: u32) -> Vec<u8> {
        let head = [
            three(0),
            three(0),
            three(width - 1),
            three(height - 1),
            three(1),
        ]
        .concat();
        chunk(*b"ANMF", &[head, vec![0], lossy(1, 1)].concat())
    }

    fn cut_short(mut bytes: Vec<u8>) -> Vec<u8> {
        bytes.truncate(bytes.len() - 6);
        bytes
    }

    #[test]
    fn a_picture_costs_its_largest_frame_times_its_frames() {
        assert_eq!(pixels(&gif(&[(0, 0, 10, 10)])), Some(100));
        // The screen says 1 by 1; a frame says otherwise.
        assert_eq!(pixels(&gif(&[(0, 0, 8000, 8000)])), Some(64_000_000));
        assert_eq!(
            pixels(&gif(&[(90, 40, 10, 10), (0, 0, 2, 2)])),
            Some(2 * 100 * 50)
        );
        assert_eq!(pixels(&gif(&[(0, 0, 1000, 1000); 200])), Some(200_000_000));
        assert_eq!(pixels(&cut_short(gif(&[(0, 0, 10, 10)]))), None);
        assert_eq!(pixels(&gif(&[])), None, "nothing to show");

        assert_eq!(pixels(&jpeg(640, 480)), Some(307_200));
        assert_eq!(pixels(&cut_short(jpeg(640, 480))), None);
        assert_eq!(pixels(&jpeg(0, 480)), None);

        assert_eq!(pixels(&webp(&[lossy(30, 20)])), Some(600));
        assert_eq!(pixels(&webp(&[extended(30, 20), lossy(30, 20)])), Some(600));
        // The canvas says little; what is in it says more.
        assert_eq!(
            pixels(&webp(&[extended(1, 1), lossy(8000, 8000)])),
            Some(64_000_000)
        );
        let moving = webp(&[extended(10, 10), animation(10, 10), animation(20, 30)]);
        assert_eq!(pixels(&moving), Some(2 * 600));
        assert_eq!(pixels(&cut_short(webp(&[lossy(30, 20)]))), None);
    }
}
