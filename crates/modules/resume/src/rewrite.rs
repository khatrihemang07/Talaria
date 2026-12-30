//! The one rewrite of a page: the whole of it goes back with what the readings and the drawing
//! found, and code takes of the answer what it can check.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use talaria_core::{AiRequest, AppError};

use crate::ask::{self, data, list, object, optional_text, text};
use crate::check;
use crate::draft::{self, Brief, Row, Said, Stretch, Tools};
use crate::material::Material;
use crate::model::{Content, Group, HEADLINE, Highlight, Part, SUMMARY, Written, tools_id};
use crate::paper;
use crate::read::{Cold, Unsupported, says};
use crate::sheet;
use crate::wants::Want;

const INSTRUCTIONS: &str = "You wrote this one-page resume. Someone hiring for the job has now \
read it cold, its facts were checked, and its rows were measured. Give the whole page again, \
better.
- Words they did not understand are replaced by what the thing is or does. A line worth 0 is made \
worth reading from its highlights, or its text is null and it goes. Of two that say the same, one \
goes or says something else.
- Something they missed that a highlight does show is said, in the bullet it belongs to.
- Words not supported go, and nothing takes their place that the highlights do not say.
- rows: how many rows each text took and how full the last was, from 0 to 1. At most 2 rows. Where \
the last is under 0.8, say something more that is true and useful, or cut it to the row before. \
Never pad. page_full is how much of the page is used.
- numbers: figures the person accepted that no line of the page says: say each in its line.
- wanted: what the job names that is not on the page: list it as stretched if it is close to one \
they have, and put it in a skill row. Never in a line of their work.
- A line nobody faulted stays as it is. A point with their_words stays as it is.
The rules it was written by still hold:";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rewritten {
    headline: Said,
    summary: Said,
    skills: Vec<Row>,
    tech: Vec<Tools>,
    stretched: Vec<Stretch>,
    lines: Vec<Again>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Again {
    id: String,
    text: Option<String>,
    short: Option<String>,
    names: Vec<String>,
}

fn schema() -> Value {
    let line = object(&[
        ("id", text()),
        ("text", optional_text()),
        ("short", optional_text()),
        ("names", list(text())),
    ]);
    let mut all = draft::page_schema().to_vec();
    all.push(("lines", list(line)));
    object(&all)
}

/// A rewrite of the whole page has taken over a minute.
const REWRITE: Duration = Duration::from_mins(3);

/// The musts first of the named wants that do not stand on the page.
fn wanted<'a>(material: &Material, wants: &'a [Want], page: &str) -> Vec<&'a str> {
    let mut left: Vec<&Want> = wants
        .iter()
        .filter(|w| w.named && !w.word.is_empty())
        .filter(|w| !material.is_struck(&w.word) && !check::names(page, &w.word))
        .collect();
    left.sort_by_key(|w| !w.must);
    left.into_iter().map(|w| w.word.as_str()).collect()
}

/// The page as it stands and what is wrong with it.
pub(crate) fn request(
    brief: &Brief<'_>,
    content: &Content,
    cold: &Cold,
    unsupported: &[Unsupported],
) -> Result<AiRequest, AppError> {
    let material = brief.material;
    let shown = |id: &str| content.shown.iter().any(|s| s.0 == id);
    let bullets: Vec<&Written> = content.lines.iter().filter(|l| l.bullet).collect();
    let texts: Vec<(&str, bool)> = bullets
        .iter()
        .flat_map(|l| [l.wordings.first(), l.wordings.last()])
        .map(|w| (w.map_or("", String::as_str), true))
        .collect();
    let measured = paper::rows(&texts).map_err(sheet::unfit)?;
    let rows: Vec<Value> = bullets
        .iter()
        .zip(measured.chunks(2))
        .map(|(line, rows)| {
            let held = |at: usize| {
                let (rows, last) = rows.get(at).copied().unwrap_or_default();
                json!({"rows": rows, "last": (last * 100.0).round() / 100.0})
            };
            json!({"id": line.id, "text": held(0), "short": held(1)})
        })
        .collect();
    let lines: Vec<Value> = bullets
        .iter()
        .map(|l| {
            json!({"id": l.id, "text": l.wordings.first(), "short": l.wordings.last(),
                "on_page": shown(&l.id)})
        })
        .collect();
    let line = |id: &str| content.lines.iter().find(|l| l.id == id);
    let wording = |id: &str| line(id).and_then(|l| l.wordings.first());
    let other = |tools: bool| -> Vec<Value> {
        content
            .lines
            .iter()
            .filter(|l| !l.bullet && l.id != HEADLINE && l.id != SUMMARY && l.is_tools() == tools)
            .map(|l| json!({"entry": l.entry, "text": l.wordings.first()}))
            .collect()
    };
    let page = json!({"headline": wording(HEADLINE), "summary": wording(SUMMARY),
        "skills": other(false), "tech": other(true), "lines": lines,
        "stretched": content.stretched.iter().map(|s| &s.name).collect::<Vec<_>>()});
    let full = share_used(content)?;
    let numbers: Vec<String> = draft::numbers_left_out(content, material)
        .into_iter()
        .map(|n| n.say)
        .collect();
    let notes = json!({"cold": cold, "unsupported": unsupported, "rows": rows,
        "page_full": full, "numbers": numbers,
        "wanted": wanted(material, &brief.job.wants, &draft::page_words(content))});

    let mut prompt = String::new();
    draft::given(&mut prompt, brief);
    data(&mut prompt, "page", &page);
    data(&mut prompt, "notes", &notes);
    let instructions = format!("{INSTRUCTIONS}\n\n{}\n\n{}", draft::RULES, draft::GOOD);
    let mut request = ask::request("fill", &instructions, prompt, schema());
    request.time_limit = REWRITE;
    Ok(request)
}

/// The share of the page that is used.
fn share_used(content: &Content) -> Result<f64, AppError> {
    let drawn = sheet::draw(&sheet::sheet(content)?).map_err(sheet::unfit)?;
    Ok((drawn.full() * 100.0).round() / 100.0)
}

/// The entries that keep a line whatever is said of it: every job, and the two best projects.
fn owed(content: &Content) -> HashSet<String> {
    let mut owed = HashSet::new();
    let mut projects: Vec<(u32, &str)> = Vec::new();
    for part in &content.sections {
        for group in &part.blocks {
            let Some(entry) = &group.entry else {
                continue;
            };
            if group.must {
                owed.insert(entry.clone());
            }
            if part.title == draft::heading(crate::types::ResumeEntryKind::Project) {
                let best = content
                    .lines
                    .iter()
                    .filter(|l| l.bullet && !l.out && l.entry.as_ref() == Some(entry))
                    .map(|l| l.rank)
                    .min();
                projects.extend(best.map(|rank| (rank, entry.as_str())));
            }
        }
    }
    projects.sort_unstable();
    let best = projects.into_iter().take(paper::PROJECTS);
    owed.extend(best.map(|p| p.1.to_string()));
    owed
}

/// Takes a line off the page altogether, and with the last one of an entry that needs a line,
/// the entry.
fn remove(content: &mut Content, id: &str) {
    content.lines.retain(|l| l.id != id);
    let bullets: HashSet<&String> = content
        .lines
        .iter()
        .filter(|l| l.bullet)
        .map(|l| &l.id)
        .collect();
    for section in &mut content.sections {
        section.blocks.retain_mut(|group| {
            let held = group.lines.iter().any(|l| l == id);
            group.lines.retain(|l| l != id);
            !held || group.stays || group.lines.iter().any(|l| bullets.contains(l))
        });
    }
    content.sections.retain(|s| !s.blocks.is_empty());
}

fn wording_of<'a>(content: &'a Content, id: &str) -> Option<&'a Vec<String>> {
    content
        .lines
        .iter()
        .find(|l| l.id == id)
        .map(|l| &l.wordings)
}

fn set(content: &mut Content, id: &str, wordings: Vec<String>) {
    if let Some(line) = content.lines.iter_mut().find(|l| l.id == id) {
        line.wordings = wordings;
    }
}

/// The new summary, on a page that may have had none.
fn set_summary(content: &mut Content, summary: String) {
    if wording_of(content, SUMMARY).is_some() {
        set(content, SUMMARY, vec![summary]);
        return;
    }
    content.lines.push(Written {
        id: SUMMARY.into(),
        wordings: vec![summary],
        kept: true,
        ..Written::default()
    });
    content.sections.insert(
        0,
        Part {
            title: "Summary".into(),
            blocks: vec![Group {
                lines: vec![SUMMARY.into()],
                ..Group::default()
            }],
        },
    );
}

/// The names a row of skills lists.
fn listed(row: &str) -> HashSet<String> {
    let names = row.split_once(":** ").map_or(row, |r| r.1);
    names.split(", ").map(check::norm).collect()
}

/// The new rows of skills in the old ones' place. A want a row showed is shown by the new row
/// that lists most of its names, and by no row where none lists any.
fn set_rows(content: &mut Content, months: u32, rows: Vec<String>) {
    let ids: Vec<String> = content
        .sections
        .iter()
        .filter(|s| s.title == "Skills")
        .flat_map(|s| &s.blocks)
        .flat_map(|g| g.lines.clone())
        .collect();
    let old: Vec<(&String, HashSet<String>)> = ids
        .iter()
        .filter_map(|id| Some((id, listed(wording_of(content, id)?.first()?))))
        .collect();
    let new: Vec<HashSet<String>> = rows.iter().map(|r| listed(r)).collect();
    for by in &mut content.shown_by {
        let Some((_, names)) = old.iter().find(|o| by.as_ref() == Some(o.0)) else {
            continue;
        };
        let shared = new.iter().map(|n| n.intersection(names).count());
        // The first of those that share most.
        let best = shared
            .enumerate()
            .filter(|s| s.1 > 0)
            .min_by_key(|s| Reverse(s.1));
        *by = best.map(|(at, _)| draft::row_id(at));
    }
    content.sections.retain(|s| s.title != "Skills");
    content.lines.retain(|l| !ids.contains(&l.id));
    draft::add_skills(content, months, rows);
}

/// The page with what of the answer holds: a line whose new wordings do not hold keeps its old
/// ones. The user's own words are never changed.
pub(crate) fn apply(
    brief: &Brief<'_>,
    content: &Content,
    answer: Rewritten,
) -> Result<Content, AppError> {
    let material = brief.material;
    let wants = &brief.job.wants;
    let mut next = content.clone();
    for skill in draft::allowed_stretches(material, answer.stretched) {
        let norm = check::norm(&skill.name);
        if !next.stretched.iter().any(|s| check::norm(&s.name) == norm) {
            next.stretched.push(skill);
        }
    }
    let stretched: Vec<String> = next.stretched.iter().map(|s| s.name.clone()).collect();

    let said = answer.headline;
    let overall = |said: &Said| {
        draft::overall_text(
            material,
            wants,
            &stretched,
            brief.months,
            &said.text,
            &said.names,
        )
    };
    let headline = overall(&said);
    if !headline.is_empty() {
        set(&mut next, HEADLINE, vec![headline]);
    }
    let summary = draft::cut(&overall(&answer.summary));
    if !summary.is_empty() {
        set_summary(&mut next, summary);
    }
    let rows = draft::skill_rows(material, wants, &stretched, brief.months, answer.skills);
    if !rows.is_empty() {
        set_rows(
            &mut next,
            brief.months,
            rows.into_iter().map(|r| r.1).collect(),
        );
    }

    let owed = owed(content);
    let mut seen = HashSet::new();
    for again in answer.lines {
        if !seen.insert(again.id.clone()) {
            continue;
        }
        let Some(line) = next.lines.iter().find(|l| l.id == again.id && l.bullet) else {
            continue;
        };
        let highlights: Vec<&Highlight> = line
            .rests_on()
            .iter()
            .filter_map(|id| material.highlight(id))
            .collect();
        let own = highlights.iter().any(|h| {
            let preferred = material.preference(&h.id);
            preferred.is_some_and(|p| line.wordings.first() == Some(&p.text))
        });
        if highlights.is_empty() || own || line.pinned {
            continue;
        }
        let Some(long) = again.text else {
            let entry = line.entry.clone();
            let others = next
                .lines
                .iter()
                .any(|l| l.bullet && l.id != again.id && l.entry == entry);
            if others || !entry.is_some_and(|e| owed.contains(&e)) {
                remove(&mut next, &again.id);
            }
            continue;
        };
        let both = [Some(long.as_str()), again.short.as_deref()];
        let both: Vec<&str> = both.into_iter().flatten().collect();
        let held = draft::line_wordings(
            material,
            wants,
            &stretched,
            &highlights,
            &both,
            &again.names,
        );
        // Where only the short one holds, the line would lose what the old one tells.
        let whole = held.len() == 2
            || again.short.is_none()
            || long == again.short.clone().unwrap_or_default();
        if !held.is_empty() && whole {
            set(&mut next, &again.id, held);
        }
    }

    let lists: Vec<(String, Vec<String>)> = answer
        .tech
        .iter()
        .filter(|t| next.lines.iter().any(|l| l.id == tools_id(&t.entry)))
        .map(|t| {
            let names = draft::tool_names(material, &t.entry, &t.names);
            (t.entry.clone(), names)
        })
        .collect();
    for (entry, text) in draft::tool_lines(&lists)? {
        set(&mut next, &tools_id(&entry), vec![text]);
    }
    Ok(next)
}

/// The lines whose words the rewrite changed, to be checked again.
pub(crate) fn changed(content: &Content, next: &Content) -> Vec<String> {
    next.lines
        .iter()
        .filter(|l| l.bullet || l.id == HEADLINE || l.id == SUMMARY)
        .filter(|l| wording_of(content, &l.id) != Some(&l.wordings))
        .map(|l| l.id.clone())
        .collect()
}

/// Puts a changed line that claims too much back in its old wording, which was read.
pub(crate) fn take_back(
    content: &Content,
    next: &mut Content,
    changed: &[String],
    unsupported: &[Unsupported],
) {
    for id in changed {
        let claimed = wording_of(next, id).is_some_and(|wordings| {
            let mut claims = unsupported.iter().filter(|c| &c.id == id);
            claims.any(|c| says(wordings, &c.words))
        });
        if !claimed {
            continue;
        }
        match wording_of(content, id) {
            Some(old) => set(next, id, old.clone()),
            None => remove(next, id),
        }
    }
}
