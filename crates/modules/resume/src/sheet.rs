//! What was made, as the paper draws it.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use talaria_core::{AppError, ErrorCode};

use crate::model::{Content, Page};
use crate::page::fit;
use crate::paper::{Block, Choice, Contact, Head, PaperError, Section, Sheet};
use crate::run::Run;
use crate::store::private;

pub(crate) use crate::page::draw;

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
        headline: line("headline")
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

/// The sheet as it stands, for drawing.
pub(crate) fn sheet(content: &Content) -> Result<Sheet, AppError> {
    let (sheet, choices) = parts(content);
    Ok(fit(&sheet, &choices).map_err(unfit)?.sheet)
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

/// Keeps a page's PDF beside the database, or takes away that of a page that is gone.
pub(crate) fn keep(run: &Run, id: &str, page: Option<&Page>) -> Result<(), AppError> {
    let path = pdf_path(run, id);
    let failed = |e| AppError::io("The PDF could not be kept.", e);
    let Some(page) = page.filter(|p| p.content.is_some()) else {
        let _ = fs::remove_file(path);
        return Ok(());
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    fs::write(&path, pdf(page)?).map_err(failed)?;
    private(&path);
    Ok(())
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
