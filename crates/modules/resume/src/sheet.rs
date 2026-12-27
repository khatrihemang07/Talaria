//! What was made, as the paper draws it.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use talaria_core::{AppError, ErrorCode};

use crate::check;
use crate::draft;
use crate::model::{Content, HEADLINE, Page, SUMMARY};
use crate::paper::{
    Block, Choice, Contact, FULL_ROW, Head, PaperError, Section, Sheet, fit, placed,
};
use crate::run::Run;
use crate::store::private;
use crate::types::{ResumeEntryKind, ResumeMet};

pub(crate) use crate::paper::draw;

pub(crate) fn unfit(e: PaperError) -> AppError {
    AppError {
        details: Some(e.0),
        ..AppError::new(ErrorCode::Internal, "The page could not be drawn.")
    }
}

/// The sheet without its lines, and the lines that may stand on it.
fn parts(content: &Content) -> (Sheet, Vec<Choice>) {
    let line = |id: &str| content.lines.iter().find(|l| l.id == id && !l.out);
    let mut sheet = Sheet {
        name: content.name.clone(),
        headline: line(HEADLINE)
            .and_then(|l| l.wordings.first().cloned())
            .unwrap_or_default(),
        contacts: content
            .contacts
            .iter()
            .map(|(text, url)| Contact {
                text: text.clone(),
                url: url.clone(),
            })
            .collect(),
        sections: Vec::new(),
    };
    let mut choices = Vec::new();
    for part in &content.sections {
        let mut section = Section {
            title: part.title.clone(),
            blocks: Vec::new(),
        };
        for group in &part.blocks {
            let lines: Vec<_> = group.lines.iter().filter_map(|id| line(id)).collect();
            if group.head.is_none() && lines.is_empty() {
                continue;
            }
            let place = (sheet.sections.len(), section.blocks.len());
            section.blocks.push(Block {
                head: group.head.as_ref().map(|h| Head {
                    name: h.name.clone(),
                    about: h.about.clone(),
                    right: h.right.clone(),
                    url: h.url.clone(),
                }),
                stays: group.stays,
                // By the section, as pages stored before say it no other way.
                project: part.title == draft::heading(ResumeEntryKind::Project),
                leads: [ResumeEntryKind::Job, ResumeEntryKind::Research]
                    .iter()
                    .any(|&k| part.title == draft::heading(k)),
                lines: Vec::new(),
            });
            // Every job has a line.
            let best = group
                .must
                .then(|| lines.iter().map(|l| l.rank).min())
                .flatten();
            let mut kept = false;
            for written in lines {
                let must = !kept && best == Some(written.rank);
                kept |= must;
                choices.push(Choice {
                    id: written.id.clone(),
                    place,
                    wordings: written.wordings.clone(),
                    rank: written.rank,
                    pinned: written.pinned || written.kept || must,
                    bullet: written.bullet,
                });
            }
        }
        if !section.blocks.is_empty() {
            sheet.sections.push(section);
        }
    }
    (sheet, choices)
}

/// Chooses the lines, and notes on `content` which are on the page. Says whether it is one page.
pub(crate) fn settle(content: &mut Content) -> Result<bool, AppError> {
    let (sheet, choices) = parts(content);
    let fitted = fit(&sheet, &choices).map_err(unfit)?;
    content.shown = fitted.used;
    Ok(fitted.drawn.pages() <= 1)
}

/// A bullet on the page that fills too little of its last row.
pub(crate) struct Loose {
    pub id: String,
    pub rows: usize,
    /// The share of its last row that it uses.
    pub last_row: f64,
}

pub(crate) fn loose(content: &Content) -> Result<Vec<Loose>, AppError> {
    let drawn = draw(&sheet(content)?).map_err(unfit)?;
    let bullet = |id: &str| content.lines.iter().any(|l| l.bullet && l.id == id);
    Ok(drawn
        .lines()
        .iter()
        .filter(|p| p.last_row < FULL_ROW && bullet(&p.id))
        .map(|p| Loose {
            id: p.id.clone(),
            rows: p.rows,
            last_row: p.last_row,
        })
        .collect())
}

/// Gives up as little as makes it one page: shorter wordings, then the lines of older jobs, then
/// those of older positions and achievements. Says so when even that is not enough.
pub(crate) fn one_page(content: &mut Content) -> Result<(), AppError> {
    if settle(content)? {
        return Ok(());
    }
    for line in &mut content.lines {
        if let Some(short) = line.wordings.iter().min_by_key(|w| w.len()).cloned() {
            line.wordings = vec![short];
        }
    }
    if settle(content)? {
        return Ok(());
    }
    // As few groups as will do, found by halves: each try draws the page several times over.
    let groups: Vec<Vec<String>> = older(content)
        .into_iter()
        .filter(|g| !g.is_empty())
        .collect();
    let without = |n: usize| {
        let mut trial = content.clone();
        for line in &mut trial.lines {
            line.out |= groups[..n].iter().any(|g| g.contains(&line.id));
        }
        settle(&mut trial).map(|fits| fits.then_some(trial))
    };
    if let Some(mut best) = without(groups.len())? {
        let (mut over, mut fits) = (0, groups.len());
        while fits - over > 1 {
            let middle = usize::midpoint(over, fits);
            match without(middle)? {
                Some(trial) => (best, fits) = (trial, middle),
                None => over = middle,
            }
        }
        *content = best;
        return Ok(());
    }
    Err(AppError::validation(
        "It does not fit on one page. Remove or shorten something you have listed, then make it \
         again.",
    ))
}

/// The lines of the groups that may lose theirs, in the order they do: jobs but the current and
/// latest, oldest first, then positions and achievements. A job's head stays.
fn older(content: &mut Content) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut latest = true;
    for group in content.sections.iter_mut().flat_map(|s| &mut s.blocks) {
        if !group.must {
            continue;
        }
        if !group.current && !std::mem::replace(&mut latest, false) {
            group.must = false;
            group.stays = true;
            out.push(group.lines.clone());
        }
        latest &= !group.current;
    }
    out.reverse();
    for title in ["Positions of responsibility", "Achievements"] {
        let part = content.sections.iter().find(|s| s.title == title);
        let groups = part.into_iter().flat_map(|s| s.blocks.iter().rev());
        out.extend(groups.map(|g| g.lines.clone()));
    }
    out
}

/// Takes struck skills out of what was made: from the rows, and the sentences of the headline and
/// summary that name one. Says whether anything went.
pub(crate) fn strike(content: &mut Content, struck: &[String]) -> bool {
    let named = |text: &str| struck.iter().any(|s| check::shows(&check::plain(text), s));
    let mut gone = false;
    let fallback = content.fallback.clone();
    for line in &mut content.lines {
        let row = line.highlight.is_none() && line.id != HEADLINE && line.id != SUMMARY;
        if line.highlight.is_some() {
            continue;
        }
        for wording in &mut line.wordings {
            if !named(wording) {
                continue;
            }
            gone = true;
            *wording = if line.id == HEADLINE {
                Some(fallback.clone())
                    .filter(|f| !named(f))
                    .unwrap_or_default()
            } else if row {
                let (label, listed) = wording.split_once(":** ").unwrap_or(("**Skills", wording));
                let left: Vec<&str> = listed.split(", ").filter(|n| !named(n)).collect();
                if left.is_empty() {
                    String::new()
                } else {
                    format!("{label}:** {}", left.join(", "))
                }
            } else {
                let sentences = wording.split_inclusive(". ").filter(|s| !named(s));
                check::bold(sentences.collect::<String>().trim())
            };
        }
        line.wordings.retain(|w| !w.is_empty());
        line.out |= line.wordings.is_empty();
    }
    let (out, kept): (Vec<_>, Vec<_>) = content.stretched.drain(..).partition(|s| {
        struck
            .iter()
            .any(|x| check::norm(x) == check::norm(&s.name))
    });
    content.stretched = kept;
    let any_out = !out.is_empty();
    content.struck.extend(out);
    for want in &mut content.wants {
        if want.met == ResumeMet::Stretched && named(&want.text) {
            want.met = ResumeMet::Gap;
        }
    }
    gone || any_out
}

/// The sheet as it stands, for drawing: the lines and wordings it lists, so that a page does not
/// change when the rules for choosing do. One that lists none is fitted.
pub(crate) fn sheet(content: &Content) -> Result<Sheet, AppError> {
    let (sheet, choices) = parts(content);
    if content.shown.is_empty() {
        return Ok(fit(&sheet, &choices).map_err(unfit)?.sheet);
    }
    let on = content.shown.iter().filter_map(|(id, wording)| {
        let at = choices.iter().position(|c| &c.id == id)?;
        let held = choices[at].wordings.len();
        (held > 0).then_some((at, if *wording < held { *wording } else { 0 }))
    });
    Ok(placed(&sheet, &choices, on))
}

/// The words of a shown line.
pub(crate) fn wording<'a>(content: &'a Content, id: &str) -> Option<&'a str> {
    let index = content.shown.iter().find(|s| s.0 == id).map(|s| s.1);
    let line = content.lines.iter().find(|l| l.id == id)?;
    line.wordings
        .get(index.unwrap_or(0))
        .or_else(|| line.wordings.first())
        .map(String::as_str)
}

pub(crate) fn pdf_path(run: &Run, id: &str) -> PathBuf {
    run.ctx.data_dir().join("pages").join(format!("{id}.pdf"))
}

/// The PDF's title: whose it is and what for.
pub(crate) fn title(page: &Page) -> String {
    let name = page.content.as_ref().map_or("", |c| &c.name);
    let what = if page.company.is_empty() {
        &page.name
    } else {
        &page.company
    };
    format!("{name} - {what}")
        .chars()
        .map(|c| if "/\\:\n\r\t".contains(c) { ' ' } else { c })
        .take(120)
        .collect()
}

pub(crate) fn pdf(page: &Page) -> Result<Vec<u8>, AppError> {
    let content = page
        .content
        .as_ref()
        .ok_or_else(|| AppError::not_found("That resume has not been made."))?;
    draw(&sheet(content)?)
        .map_err(unfit)?
        .pdf(&title(page), &content.name)
        .map_err(unfit)
}

/// Writes a PDF beside the database, whole or not at all.
pub(crate) fn write(run: &Run, id: &str, bytes: &[u8]) -> Result<(), AppError> {
    let path = pdf_path(run, id);
    let failed = |e| AppError::io("The PDF could not be kept.", e);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let beside = path.with_extension("part");
    fs::write(&beside, bytes).map_err(failed)?;
    private(&beside);
    fs::rename(beside, path).map_err(failed)
}

/// Takes a page's PDF away. Done before a page is changed, so that the file never says other
/// than the database: what is missing is drawn again when it is read.
pub(crate) fn forget(run: &Run, id: &str) {
    // A PDF left behind is only clutter.
    let _ = fs::remove_file(pdf_path(run, id));
}

/// A page's PDF, from its file, drawn and kept again if that is not there.
pub(crate) fn kept(run: &Run, page: &Page) -> Result<Vec<u8>, AppError> {
    if page.content.is_some()
        && let Ok(bytes) = fs::read(pdf_path(run, &page.id))
    {
        return Ok(bytes);
    }
    let bytes = pdf(page)?;
    write(run, &page.id, &bytes)?;
    Ok(bytes)
}

/// Writes a new PDF named after `title`, never over a file that is there. Gives the name used.
pub(crate) fn save(folder: &Path, title: &str, bytes: &[u8]) -> io::Result<String> {
    fs::create_dir_all(folder)?;
    let title = title.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let title = if title.is_empty() { "Resume" } else { title };
    for number in 1..1000 {
        let name = if number == 1 {
            format!("{title}.pdf")
        } else {
            format!("{title} {number}.pdf")
        };
        let path = folder.join(&name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(name);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}
