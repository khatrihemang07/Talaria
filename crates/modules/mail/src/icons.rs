//! A sender's icon, asked of its own site once, through the address checks and limits of images.

use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::{OptionalExtension, params};
use talaria_core::AppError;

use crate::items::MailIcon;
use crate::run::Run;
use crate::{html, images, read, record};

/// The most an icon may weigh, and how much of a start page is looked through.
const MOST: usize = 100 * 1024;
const PAGE: usize = 200 * 1024;
/// The most pixels an icon may unpack to.
const PIXELS: u64 = 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(8);
/// How long an answer, also none, is kept before asking again.
const AGAIN: i64 = 60 * 24 * 60 * 60;

/// How many of `SHARED` anyone can have an address at.
const FREE: usize = 23;

/// Whether anyone can have an address at a domain.
pub(crate) fn free(domain: &str) -> bool {
    SHARED[..FREE].contains(&domain)
}

/// Free mail, and services that send for many: their icon is not the sender's.
const SHARED: [&str; 30] = [
    "gmail.com",
    "googlemail.com",
    "yahoo.com",
    "yahoo.co.in",
    "yahoo.in",
    "ymail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "msn.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "zoho.com",
    "zohomail.in",
    "rediffmail.com",
    "yandex.com",
    "mail.com",
    "gmx.com",
    "fastmail.com",
    "sendgrid.net",
    "mcsv.net",
    "amazonses.com",
    "mailgun.org",
    "substack.com",
    "greenhouse-mail.io",
    "myworkday.com",
];

/// The domain a company registered: the last two parts, or three under a country's `co` and like.
pub(crate) fn registrable(domain: &str) -> Option<String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let parts: Vec<&str> = domain.split('.').collect();
    let named = parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        // Never a bare address.
        && parts.last().is_some_and(|t| t.chars().any(|c| c.is_ascii_alphabetic()));
    if !named {
        return None;
    }
    let second = parts[parts.len() - 2];
    let country = parts[parts.len() - 1].len() == 2
        && [
            "co", "com", "net", "org", "gov", "ac", "edu", "res", "gen", "ind", "firm",
        ]
        .contains(&second);
    // Every bank in India has its own name under `bank.in`.
    let bank = second == "bank" && parts[parts.len() - 1] == "in";
    let kept = if (country || bank) && parts.len() >= 3 {
        3
    } else {
        2
    };
    Some(parts[parts.len() - kept..].join("."))
}

/// An ICO whose pictures are all small: a header, then one entry for each.
fn ico(bytes: &[u8]) -> bool {
    let number = |at: usize, n: usize| -> Option<usize> {
        let part = bytes.get(at..at + n)?;
        Some(part.iter().rev().fold(0, |v, &b| v << 8 | usize::from(b)))
    };
    let small = || {
        let count = number(4, 2)?;
        if !bytes.starts_with(&[0, 0, 1, 0]) || !(1..=32).contains(&count) {
            return None;
        }
        for n in 0..count {
            let entry = 6 + 16 * n;
            let (size, at) = (number(entry + 8, 4)?, number(entry + 12, 4)?);
            let data = bytes.get(at..at.checked_add(size)?)?;
            let fits = match images::kind(data) {
                Some("image/png") => images::pixels(data)? <= PIXELS,
                // A bitmap: its width, then twice its height.
                _ => number(at + 4, 4)? <= 1024 && number(at + 8, 4)? <= 2048,
            };
            if !fits {
                return None;
            }
        }
        Some(())
    };
    small().is_some()
}

/// The kind of an icon, by its first bytes. Never SVG.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    match images::kind(bytes) {
        Some(kind @ ("image/png" | "image/jpeg" | "image/webp")) => images::pixels(bytes)
            .is_some_and(|n| n <= PIXELS)
            .then_some(kind),
        Some(_) => None,
        None => ico(bytes).then_some("image/x-icon"),
    }
}

fn icon_at(run: &Run, url: &str, by: Instant) -> Option<Vec<u8>> {
    let (_, bytes) = images::get(url, &run.setup.reach, by, "image/", MOST, true)?;
    kind(&bytes).map(|_| bytes)
}

/// The icon of a site: its `favicon.ico`, or else one its start page names.
fn fetch(run: &Run, domain: &str) -> Option<Vec<u8>> {
    let by = Instant::now() + PATIENCE.min(run.setup.pace.images);
    let site = (run.setup.site)(domain);
    if let Some(found) = icon_at(run, &format!("{site}/favicon.ico"), by) {
        return Some(found);
    }
    let start = format!("{site}/");
    let (at, page) = images::get(&start, &run.setup.reach, by, "text/html", PAGE, false)?;
    let secure = site.starts_with("https://");
    html::icon_links(&String::from_utf8_lossy(&page))
        .iter()
        .filter_map(|link| images::join(&at, link))
        .filter(|url| !secure || url.starts_with("https://"))
        .take(3)
        .find_map(|url| icon_at(run, &url, by))
}

/// The next domain whose icon is to be asked for.
fn next(run: &Run) -> Result<Option<String>, AppError> {
    let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
        return Ok(None);
    };
    let old = run.now() - AGAIN;
    run.db(|db| {
        if !record::sorting(db, &address)? {
            return Ok(None);
        }
        let mut statement = db.prepare(
            "SELECT DISTINCT domain FROM record WHERE address = ?1 AND trashed = 0
             AND section IS NOT NULL AND section != 'jobs/junk' AND section NOT IN (
                 SELECT id FROM folder WHERE folder.address = ?1 AND form = 'code')
             ORDER BY at DESC",
        )?;
        let domains = statement
            .query_map([&address], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for domain in domains.iter().filter_map(|d| registrable(d)) {
            let asked: Option<i64> = db
                .query_row("SELECT asked FROM icon WHERE domain = ?1", [&domain], |r| {
                    r.get(0)
                })
                .optional()?;
            if !SHARED.contains(&domain.as_str()) && asked.is_none_or(|at| at < old) {
                return Ok(Some(domain));
            }
        }
        Ok(None)
    })
}

/// Asks for one icon at a time. The invented mailbox never goes to the web.
pub(crate) fn worker() -> impl FnMut(&Arc<Run>) -> Duration + Send {
    // What was written, and in which hour, when there was none to ask for. An icon grows old by
    // time alone.
    let mut none_at = None;
    move |run| {
        if run.service.local() || !read::switched_on(run, "icons") {
            return run.nap();
        }
        let Ok(written) = run.changes() else {
            return run.tick();
        };
        let look = (written, run.now().div_euclid(60 * 60));
        if none_at == Some(look) {
            return run.nap();
        }
        let domain = match next(run) {
            Ok(Some(domain)) => domain,
            Ok(None) => {
                none_at = Some(look);
                return run.nap();
            }
            Err(_) => return run.tick(),
        };
        let picture = fetch(run, &domain);
        let now = run.now();
        let kept = run.db(|db| {
            db.execute(
                "INSERT OR REPLACE INTO icon VALUES (?1, ?2, ?3)",
                params![domain, picture, now],
            )
        });
        if kept.is_err() {
            return run.tick();
        }
        if picture.is_some() {
            run.changed();
        }
        Duration::from_millis(1)
    }
}

/// The icon kept for a sender's domain.
pub(crate) fn get(run: &Run, domain: &str) -> Result<MailIcon, AppError> {
    let domain = registrable(domain);
    let shown = read::switched_on(run, "icons");
    let picture = match domain.filter(|_| shown) {
        Some(domain) => run.db(|db| {
            db.query_row(
                "SELECT picture FROM icon WHERE domain = ?1",
                [&domain],
                |r| r.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()
        })?,
        None => None,
    };
    let picture = picture.flatten().and_then(|bytes| {
        Some(format!(
            "data:{};base64,{}",
            kind(&bytes)?,
            STANDARD.encode(&bytes)
        ))
    });
    Ok(MailIcon { picture })
}
