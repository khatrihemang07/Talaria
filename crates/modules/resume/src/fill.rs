//! After the first fit: the bullets that leave much of their last row empty are asked for once
//! more, all together, each with what its highlight tells.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::AppError;

use crate::ask::{self, data, list, object, optional_text, text};
use crate::check;
use crate::draft;
use crate::material::{self, Material};
use crate::model::Content;
use crate::number;
use crate::run::Run;
use crate::sheet;
use crate::wants::Want;

/// About what one row of a bullet holds.
const ROW: f64 = 113.0;

const INSTRUCTIONS: &str = "Some lines of a resume leave much of their last row empty. For each, \
say it again so that the row is full. A full row is about 113 characters.
- room: how many more characters the last row still takes. Say more that the highlight tells and \
the line does not: the scale, the result, how, who relied on it.
- cut: where it is not null, you may instead take about that many characters away, so that the \
line ends with the row before.
- Never pad, and never add what the highlight does not say. Truth comes before fullness.
- A line is not filled by saying its result another way: say a change once, never both as \"from \
6 hours to 50 minutes\" and as \"86% shorter\".
- Keep every number the line has, and the estimate where it has it.
- text: the whole line, or null for a line with nothing more to tell.
- names: every language, tool, framework, product, employer or client named in text.
Bold only as **this**. No em dashes, no stock phrases, no first person.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    lines: Vec<Filled>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Filled {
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

/// The bullets to ask about, as the request holds them: not those in words the user gave.
// Characters of one row, so small and never below nothing.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn to_ask(
    material: &Material,
    content: &Content,
) -> Result<Vec<(String, Value)>, AppError> {
    let characters = |share: f64| (share * ROW).round() as u32;
    Ok(sheet::loose(content)?
        .into_iter()
        .filter_map(|sheet::Loose { id, rows, last_row }| {
            let written = content.lines.iter().find(|l| l.id == id)?;
            let highlight = written.highlight.as_ref()?;
            let h = material.highlights.iter().find(|h| &h.id == highlight)?;
            let said = sheet::wording(content, &id)?;
            let theirs = material.preferred.get(&h.id).is_some_and(|p| p == said);
            (!written.pinned && !theirs).then(|| {
                let asked = json!({"id": id, "text": said, "highlight": material::told(h),
                    "room": characters(1.0 - last_row),
                    "cut": (rows > 1).then(|| characters(last_row))});
                (id, asked)
            })
        })
        .collect())
}

/// The wordings added, by the line's id.
pub(crate) type Added = HashMap<String, Vec<String>>;

/// Adds the rewordings that hold as further wordings of their lines, and fits the page again.
/// An answer that cannot be had leaves the page as it was.
pub(crate) fn lines(
    run: &Run,
    page: &str,
    material: &Material,
    wants: &[Want],
    content: &mut Content,
    asked: Vec<(String, Value)>,
) -> Added {
    let mut added = Added::new();
    let (ids, asked): (Vec<String>, Vec<Value>) = asked.into_iter().unzip();
    let mut prompt = String::new();
    data(&mut prompt, "lines", &asked);
    let mut request = ask::request("fill", INSTRUCTIONS, prompt, schema());
    request.time_limit = ask::PAGE;
    let Ok((answer, _)) = run.ask::<Answer>(page, request) else {
        return added;
    };
    let stretched: Vec<String> = content.stretched.iter().map(|s| s.name.clone()).collect();
    let mut next = content.clone();
    for filled in answer.lines.into_iter().filter(|f| ids.contains(&f.id)) {
        let Some(said) = sheet::wording(content, &filled.id).map(check::plain) else {
            continue;
        };
        let Some(line) = next.lines.iter_mut().find(|l| l.id == filled.id) else {
            continue;
        };
        let h = material
            .highlights
            .iter()
            .find(|h| Some(&h.id) == line.highlight.as_ref());
        let (Some(h), Some(words)) = (h, filled.text) else {
            continue;
        };
        let held = draft::line_wordings(material, wants, &stretched, h, &[&words], &filled.names);
        for wording in held {
            // A number the line had is not traded for more words.
            let numbers = number::numbers(&check::plain(&wording));
            let kept = number::numbers(&said)
                .into_iter()
                .all(|n| number::said(n, &numbers));
            if kept && !line.wordings.contains(&wording) {
                added
                    .entry(line.id.clone())
                    .or_default()
                    .push(wording.clone());
                line.wordings.push(wording);
            }
        }
        line.wordings.sort_by_key(|w| std::cmp::Reverse(w.len()));
    }
    if sheet::one_page(&mut next).is_ok() {
        *content = next;
        added
    } else {
        Added::new()
    }
}
