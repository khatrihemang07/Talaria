//! From a [`Sheet`] to what the template reads, and to plain text.

use serde::Serialize;

use super::{Head, Sheet};

/// Longer words than this get places where they may be broken, so that none leaves the page.
const LONG_WORD: usize = 40;
/// The same for a contact, about what a row holds: an address copied from the page must be the
/// one typed.
const LONG_CONTACT: usize = 80;
/// How many characters stand between two such places.
const BREAK_EVERY: usize = 20;
/// No link longer than this is followed.
const LONG_URL: usize = 2000;

/// A stretch of text and whether it is bold.
pub(super) type Run = (bool, String);

/// The faces of the page. The first is the default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Look {
    /// Serif, centred headings between rules.
    #[default]
    Refined,
    /// Serif, headings at the left with a rule under them.
    Ruled,
    /// Sans, headings at the left with a rule after them.
    Sans,
}

#[derive(Debug, Serialize)]
struct Page {
    look: Look,
    spread: f64,
    name: Vec<Run>,
    headline: Vec<Run>,
    contacts: Vec<Contact>,
    sections: Vec<Section>,
}

#[derive(Debug, Serialize)]
struct Contact {
    runs: Vec<Run>,
    url: Option<String>,
}

#[derive(Debug, Serialize)]
struct Section {
    title: Vec<Run>,
    blocks: Vec<Block>,
}

#[derive(Debug, Serialize)]
struct Block {
    head: Option<Row>,
    lines: Vec<Line>,
}

#[derive(Debug, Serialize)]
struct Row {
    label: String,
    name: Vec<Run>,
    about: Vec<Run>,
    right: Vec<Run>,
    url: Option<String>,
}

#[derive(Debug, Serialize)]
struct Line {
    label: String,
    runs: Vec<Run>,
    bullet: bool,
}

/// White space and control characters become single spaces.
fn clean(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Splits at pairs of `**`. A marker without a partner stays as it is.
fn marked(text: &str) -> Vec<Run> {
    let mut parts: Vec<&str> = text.split("**").collect();
    // An odd number of markers: the last one is text.
    let tail = if parts.len().is_multiple_of(2) {
        parts.pop()
    } else {
        None
    };
    let mut runs: Vec<Run> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let bold = i % 2 == 1;
        // `****` holds nothing to make bold, so it is shown.
        let part = if bold && part.is_empty() {
            "****"
        } else {
            part
        };
        if !part.is_empty() {
            runs.push((bold && part != "****", part.to_owned()));
        }
    }
    if let Some(tail) = tail {
        runs.push((false, format!("**{tail}")));
    }
    runs
}

/// Gives very long words places to break at.
fn breakable(runs: Vec<Run>, longest: usize) -> Vec<Run> {
    let mut length = 0;
    runs.into_iter()
        .map(|(bold, text)| {
            let mut out = String::with_capacity(text.len());
            let long = text.split(' ').any(|w| w.chars().count() > longest);
            for c in text.chars() {
                length = if c == ' ' { 0 } else { length + 1 };
                if long && length > BREAK_EVERY && length % BREAK_EVERY == 1 {
                    out.push('\u{200b}');
                }
                out.push(c);
            }
            (bold, out)
        })
        .collect()
}

/// The text in runs; a word longer than `longest` gets places to break at.
fn runs(text: &str, longest: usize) -> Vec<Run> {
    breakable(marked(&clean(text)), longest)
}

/// The text as a reader sees it, without markers.
pub(super) fn plain(text: &str) -> String {
    marked(&clean(text)).into_iter().map(|(_, t)| t).collect()
}

/// Only web, mail and phone links are followed.
fn link(url: Option<&String>) -> Option<String> {
    let url = url?.trim();
    let scheme = url.split_once(':')?.0.to_ascii_lowercase();
    let known = matches!(scheme.as_str(), "http" | "https" | "mailto" | "tel");
    (known && url.len() <= LONG_URL && url.len() > scheme.len() + 1).then(|| url.to_owned())
}

fn row(head: &Head, label: String) -> Row {
    Row {
        label,
        name: runs(&head.name, LONG_WORD),
        about: runs(&head.about, LONG_WORD),
        right: runs(&head.right, LONG_WORD),
        url: link(head.url.as_ref()),
    }
}

/// The page as JSON, and the ids of its lines: line `n` is labelled `L<n>`.
pub(super) fn page(
    sheet: &Sheet,
    look: Look,
    spread: f64,
) -> (Result<Vec<u8>, String>, Vec<String>) {
    let mut ids = vec!["headline".to_owned()];
    let sections = sheet
        .sections
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.blocks
                .iter()
                .any(|b| b.head.is_some() || !b.lines.is_empty())
        })
        .map(|(s, section)| Section {
            title: runs(&section.title, LONG_WORD),
            blocks: section
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| b.head.is_some() || !b.lines.is_empty())
                .map(|(b, block)| Block {
                    head: block.head.as_ref().map(|h| row(h, format!("H{s}-{b}"))),
                    lines: block
                        .lines
                        .iter()
                        .map(|l| {
                            ids.push(l.id.clone());
                            Line {
                                label: format!("L{}", ids.len() - 1),
                                runs: runs(&l.text, LONG_WORD),
                                bullet: l.bullet,
                            }
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    let page = Page {
        look,
        spread,
        name: runs(&sheet.name, LONG_WORD),
        headline: runs(&sheet.headline, LONG_WORD),
        contacts: sheet
            .contacts
            .iter()
            .map(|c| Contact {
                runs: runs(&c.text, LONG_CONTACT),
                url: link(c.url.as_ref()),
            })
            .filter(|c| !c.runs.is_empty())
            .collect(),
        sections,
    };
    (serde_json::to_vec(&page).map_err(|e| e.to_string()), ids)
}

/// Everything on the page in reading order.
pub(super) fn text(sheet: &Sheet) -> String {
    let mut out = Vec::new();
    let mut push = |line: String| {
        if !line.is_empty() {
            out.push(line);
        }
    };
    push(plain(&sheet.name));
    push(plain(&sheet.headline));
    let contacts: Vec<String> = sheet
        .contacts
        .iter()
        .map(|c| plain(&c.text))
        .filter(|c| !c.is_empty())
        .collect();
    push(contacts.join(" | "));
    for section in &sheet.sections {
        if section
            .blocks
            .iter()
            .all(|b| b.head.is_none() && b.lines.is_empty())
        {
            continue;
        }
        push(plain(&section.title));
        for block in &section.blocks {
            if let Some(head) = &block.head {
                let title = [plain(&head.name), plain(&head.about)];
                let title: Vec<String> = title.into_iter().filter(|t| !t.is_empty()).collect();
                let row = [title.join(", "), plain(&head.right)];
                let row: Vec<String> = row.into_iter().filter(|t| !t.is_empty()).collect();
                push(row.join(" | "));
            }
            for line in &block.lines {
                let bullet = if line.bullet { "• " } else { "" };
                push(format!("{bullet}{}", plain(&line.text)));
            }
        }
    }
    out.join("\n")
}
