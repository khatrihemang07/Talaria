//! The fixes: the lines the reviewer flagged, those that leave much of their last row empty and
//! those that must say something more are asked for once, all together, each with what its
//! highlight tells.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AppError, Tell};

use crate::ask::{self, data, list, object, optional_text, text};
use crate::check;
use crate::draft::{self, LeftOut};
use crate::material::{self, Material};
use crate::model::Content;
use crate::number;
use crate::paper::BEHIND;
use crate::run::Run;
use crate::sheet;
use crate::wants::Want;

/// About what one row of a bullet holds.
const ROW: f64 = 113.0;

const INSTRUCTIONS: &str = "Some lines of a resume need another go. Each is given with what its \
highlight tells, and with what is wrong with it.
- why: what a reviewer found weak. Say it again so that the fault is gone.
- room: how many more characters its last row still takes; a full row is about 113. Say more that \
the highlight tells and the line does not: the scale, the result, how, who relied on it.
- cut: where it is not null, you may instead say it in about that many characters fewer, losing \
no fact, so that the line ends with the row before.
- Keep every term and fact of the line: each name, tool, service, method and figure, and what it \
was for. You may add to them, never drop one.
- say: what the line must now say.
- missing, where given, is what the page as a whole does not say yet: say it in whichever line it \
is true of, and change no other line for it.
- Never pad, and never add what the highlight does not say. Truth comes before fullness.
- A line is not bettered by saying its result another way: say a change once, never both as \"from \
6 hours to 50 minutes\" and as \"86% shorter\".
- The verb says what was done: what they designed stays designed.
- Never bolt a word of the job onto a line, as in \"adding observability\": say what was done.
- A line is understood by someone who has never heard of the work or the project. A phrase why \
quotes as not understood is replaced by what the thing is or does, as the highlight tells it: \
that drops no fact.
- Keep every number the line has, and the estimate where it has it.
- text: the whole line, or null for a line you cannot better.
- names: every language, tool, framework, product, employer or client named in text.
Bold only as **this**. No em dashes, no stock phrases, no first person.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    lines: Vec<Fixed>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixed {
    id: String,
    text: Option<String>,
    names: Vec<String>,
}

fn schema() -> Value {
    let line = object(&[
        ("id", text()),
        ("text", optional_text()),
        ("names", list(text())),
    ]);
    object(&[("lines", list(line))])
}

/// One line to ask about.
pub(crate) struct Asked {
    id: String,
    /// The reviewer found it weak.
    flagged: bool,
    /// The number it must say.
    number: Option<number::Num>,
    /// Something is wrong with it, not only that it may take a term.
    pub wanting: bool,
    /// It is on the page, not a spare.
    pub shown: bool,
    held: Value,
}

/// All that one request asks.
pub(crate) struct Needed {
    pub lines: Vec<Asked>,
    /// What the page as a whole does not say yet.
    pub missing: Vec<String>,
}

/// A new wording for a line.
pub(crate) struct Change {
    pub id: String,
    pub wording: String,
    /// Whether it takes the place of the old one, or only stands beside it for the fit to choose.
    pub replaces: bool,
}

/// The bullets to ask about: those flagged, with why; those short of their last row; those that
/// lack an accepted number; and, where a term is missing from the page, all the others on it. Not
/// those in words the user gave, nor pinned ones.
// Characters of one row, so small and never below nothing.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn to_ask(
    material: &Material,
    content: &Content,
    flags: &HashMap<String, String>,
    numbers: &[LeftOut],
    terms_missing: bool,
) -> Result<Vec<Asked>, AppError> {
    let characters = |share: f64| (share * ROW).round() as u32;
    let loose = sheet::loose(content)?;
    Ok(content
        .lines
        .iter()
        .filter(|line| !line.pinned && !line.out)
        .filter_map(|line| {
            let highlight = line.highlight.as_ref()?;
            let h = material.highlights.iter().find(|h| &h.id == highlight)?;
            let said = sheet::wording(content, &line.id)?;
            if material.preferred.get(&h.id).is_some_and(|p| p == said) {
                return None;
            }
            let shown = content.shown.iter().any(|s| s.0 == line.id);
            let why = flags.get(&line.id);
            let short = loose.iter().find(|l| l.id == line.id);
            let number = numbers.iter().find(|n| &n.highlight == highlight && shown);
            let wanting = why.is_some() || short.is_some() || number.is_some();
            if !(wanting || terms_missing && shown) {
                return None;
            }
            let held = json!({"id": line.id, "text": said, "highlight": material::told(h),
                "why": why, "say": number.map(|n| &n.say),
                "room": short.map(|l| characters(1.0 - l.last_row)),
                "cut": short.filter(|l| l.rows > 1).map(|l| characters(l.last_row))});
            Some(Asked {
                id: line.id.clone(),
                flagged: why.is_some(),
                number: number.map(|n| n.number),
                wanting,
                shown,
                held,
            })
        })
        .collect())
}

/// Asks once for all of them and gives the new wordings that hold. An answer that cannot be had
/// gives none.
pub(crate) fn lines(
    run: &Run,
    page: &str,
    material: &Material,
    wants: &[Want],
    content: &Content,
    needed: &Needed,
    tell: &Tell,
) -> Vec<Change> {
    let mut prompt = String::new();
    let held: Vec<&Value> = needed.lines.iter().map(|a| &a.held).collect();
    data(&mut prompt, "lines", &held);
    if !needed.missing.is_empty() {
        data(&mut prompt, "missing", &needed.missing);
    }
    let mut request = ask::request("fill", INSTRUCTIONS, prompt, schema());
    request.time_limit = ask::PAGE;
    let Ok((answer, _)) = run.ask_told::<Answer>(page, request, tell) else {
        return Vec::new();
    };
    let stretched: Vec<String> = content.stretched.iter().map(|s| s.name.clone()).collect();
    let mut changes: Vec<Change> = Vec::new();
    for fixed in answer.lines {
        let Some(asked) = needed.lines.iter().find(|a| a.id == fixed.id) else {
            continue;
        };
        if changes.iter().any(|c| c.id == fixed.id) {
            continue;
        }
        let Some(said) = sheet::wording(content, &fixed.id).map(check::plain) else {
            continue;
        };
        let Some(line) = content.lines.iter().find(|l| l.id == fixed.id) else {
            continue;
        };
        let h = material
            .highlights
            .iter()
            .find(|h| Some(&h.id) == line.highlight.as_ref());
        let (Some(h), Some(words)) = (h, fixed.text) else {
            continue;
        };
        let held = draft::line_wordings(material, wants, &stretched, h, &[&words], &fixed.names);
        let Some(wording) = held.into_iter().next() else {
            continue;
        };
        let plain = check::plain(&wording);
        let numbers = number::numbers(&plain);
        // A number the line had is not traded for more words.
        let kept = number::numbers(&said)
            .into_iter()
            .all(|n| number::said(n, &numbers));
        if !kept || line.wordings.contains(&wording) {
            continue;
        }
        let gains_number = asked.number.is_some_and(|n| number::said(n, &numbers));
        let gains_term = wants
            .iter()
            .flat_map(|w| &w.terms)
            .any(|t| check::shows(&plain, t) && !check::shows(&said, t));
        let replaces = asked.flagged || gains_number || gains_term;
        // A line asked only because a term is missing is changed only to say one.
        if replaces || asked.wanting {
            changes.push(Change {
                id: fixed.id,
                wording,
                replaces,
            });
        }
    }
    changes
}

/// Takes the changes into the page and puts the flagged lines that got no better one last, then
/// fits it again. Gives how many lines of the page have a new wording; a page that no longer fits
/// stays as it was.
pub(crate) fn apply(
    material: &Material,
    content: &mut Content,
    changes: &[Change],
    asked: &[Asked],
) -> usize {
    let mut next = content.clone();
    for line in &mut next.lines {
        let change = changes.iter().find(|c| c.id == line.id);
        if let Some(change) = change {
            if change.replaces {
                line.wordings = vec![change.wording.clone()];
            } else {
                line.wordings.push(change.wording.clone());
                line.wordings.sort_by_key(|w| std::cmp::Reverse(w.len()));
            }
        }
        let flagged = asked.iter().any(|a| a.flagged && a.id == line.id);
        if flagged && !change.is_some_and(|c| c.replaces) {
            line.rank = line.rank.saturating_add(BEHIND);
        }
    }
    // The order of an entry's lines follows their ranks.
    let rank = |id: &String| {
        next.lines
            .iter()
            .find(|l| &l.id == id)
            .map_or(0, |l| l.rank)
    };
    for group in next.sections.iter_mut().flat_map(|s| &mut s.blocks) {
        if group.entry.is_some() {
            group.lines.sort_by_key(rank);
        }
    }
    draft::every_job(&mut next, material);
    if sheet::one_page(&mut next).is_err() {
        return 0;
    }
    *content = next;
    changes
        .iter()
        .filter(|c| content.shown.iter().any(|s| s.0 == c.id))
        .filter(|c| sheet::wording(content, &c.id) == Some(c.wording.as_str()))
        .count()
}
