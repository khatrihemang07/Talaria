//! What the row of a job says that waits for a code or link sent by mail: to whom and when, when
//! the page said, and else the page's own words.

use crate::run::squash;

/// The most of the page's sentence that is quoted.
const QUOTE: usize = 160;

/// An address with all but its first letter left out of the name: `s…@example.com`.
fn masked(word: &str) -> Option<String> {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let (name, domain) = word.split_once('@')?;
    let first = name.chars().next()?;
    (domain.contains('.') && !domain.contains('@')).then(|| format!("{first}…@{domain}"))
}

/// The line, from the text of the page that asks and the time of day it was reached, `09:12`.
pub(crate) fn line(page: &str, time: &str) -> Option<String> {
    let sentence = page
        .split('\n')
        .flat_map(|line| line.split_inclusive(['.', '!', '?']))
        // A full stop inside an address ends no sentence.
        .fold(Vec::<String>::new(), |mut all, part| {
            match all.last_mut() {
                Some(last) if !part.starts_with(char::is_whitespace) && last.contains('@') => {
                    last.push_str(part);
                }
                _ => all.push(part.to_string()),
            }
            all
        })
        .into_iter()
        .map(|s| s.trim().trim_end_matches('.').to_string())
        .find(|s| {
            let s = squash(s);
            let mailed = ["sent", "mail"].iter().any(|w| s.contains(w));
            s.contains("code") || s.contains("link") && mailed
        })?;
    let what = if squash(&sentence).contains("code") {
        "Code"
    } else {
        "Link"
    };
    if squash(&sentence).contains("sent")
        && let Some(address) = sentence.split_whitespace().find_map(masked)
    {
        return Some(format!("{what} sent to {address} at {time}"));
    }
    let short: String = sentence.chars().take(QUOTE).collect();
    let more = if short.len() < sentence.len() {
        "..."
    } else {
        ""
    };
    Some(format!("“{short}{more}”"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_who_the_code_went_to_or_quotes_the_page() {
        for (page, said) in [
            (
                "Verify\nWe sent a code to sam@mail.example.co.in. Enter it below.",
                Some("Code sent to s…@mail.example.co.in at 09:12"),
            ),
            (
                "Enter the code we sent you",
                Some("“Enter the code we sent you”"),
            ),
            (
                "We have sent a sign-in link to sam@example.com",
                Some("Link sent to s…@example.com at 09:12"),
            ),
            ("Welcome back", None),
        ] {
            assert_eq!(line(page, "09:12").as_deref(), said, "{page}");
        }
    }
}
