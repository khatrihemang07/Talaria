//! A drawn page: where its lines lie, and the page as SVG, PDF and text.

use std::collections::HashMap;

use typst::foundations::Smart;
use typst::layout::{Frame, FrameItem, Point};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;
use typst_svg::SvgOptions;

use super::data::{self, Look};
use super::fit::settle;
use super::{Block, Line, PaperError, Placed, Section, Sheet, world};

/// The page's margin on every side, in points. Half an inch.
const MARGIN: f64 = 36.0;
/// How far a bullet line's text stands from its left edge. As in the template.
const INDENT: f64 = 11.0;
/// Text closer than this in height is one row.
const SAME_ROW: f64 = 1.5;

/// A drawn page.
#[derive(Debug, Clone)]
pub struct Drawn {
    document: PagedDocument,
    lines: Vec<Placed>,
    /// The entries' first rows, by section and block of the sheet.
    heads: HashMap<String, f64>,
    text: String,
    width: f64,
    height: f64,
    full: f64,
}

/// Draws the sheet as it is. Spacing alone is set a little closer when that keeps it on one page,
/// or a little wider when the page is nearly full.
pub fn draw(sheet: &Sheet) -> Result<Drawn, PaperError> {
    let drawn = settle(sheet, Look::default(), &mut 0);
    world::forget(0);
    drawn
}

/// Draws in a given look and spacing, keeping Typst's memory for the next drawing.
pub(super) fn draw_with(sheet: &Sheet, look: Look, spread: f64) -> Result<Drawn, PaperError> {
    let (json, ids) = data::page(sheet, look, spread);
    let document = json.and_then(world::compile).map_err(PaperError)?;
    let bullets: HashMap<String, bool> = sheet
        .sections
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.lines)
        .map(|l| (l.id.clone(), l.bullet))
        .collect();

    let mut found = Vec::new();
    for (page, p) in document.pages().iter().enumerate() {
        walk(&p.frame, Point::zero(), &mut |label, at, frame| {
            found.push((label, page, at, measure(frame, at)));
        });
    }

    let mut lines = Vec::new();
    let mut heads = HashMap::new();
    let mut bottom = MARGIN;
    let (mut width, mut height) = (0.0, 0.0);
    if let Some(p) = document.pages().first() {
        (width, height) = (p.frame.width().to_pt(), p.frame.height().to_pt());
    }
    for (
        label,
        page,
        at,
        Measured {
            size,
            rows,
            last_right,
        },
    ) in found
    {
        if page == 0 {
            bottom = f64::max(bottom, at.y.to_pt() + size.1);
        }
        if let Some(head) = label.strip_prefix('H') {
            heads.insert(head.to_owned(), size.1);
        } else if let Some(id) = label
            .strip_prefix('L')
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| ids.get(n))
        {
            let indent = if bullets.get(id).copied().unwrap_or(false) {
                INDENT
            } else {
                0.0
            };
            let x = at.x.to_pt();
            // Centred text does not start at the left edge; only its width matters here.
            let used = last_right.map_or(0.0, |(left, right)| {
                let start = if id == "headline" { left } else { x + indent };
                ((right - start) / (size.0 - indent)).clamp(0.0, 1.0)
            });
            lines.push(Placed {
                id: id.clone(),
                page,
                x,
                y: at.y.to_pt(),
                w: size.0,
                h: size.1,
                rows,
                last_row: used,
            });
        }
    }

    Ok(Drawn {
        full: ((bottom - MARGIN) / (height - 2.0 * MARGIN)).clamp(0.0, 1.0),
        document,
        lines,
        heads,
        text: data::text(sheet),
        width,
        height,
    })
}

/// How many rows each of these texts takes on the page, and how much of its width the last one
/// uses, in the order given. One drawing for all of them.
pub(crate) fn rows(texts: &[(&str, bool)]) -> Result<Vec<(usize, f64)>, PaperError> {
    let lines = texts.iter().enumerate().map(|(i, (text, bullet))| Line {
        id: i.to_string(),
        text: (*text).to_string(),
        bullet: *bullet,
    });
    let sheet = Sheet {
        sections: vec![Section {
            title: String::new(),
            blocks: vec![Block {
                lines: lines.collect(),
                ..Block::default()
            }],
        }],
        ..Sheet::default()
    };
    let drawn = draw_with(&sheet, Look::default(), 1.0);
    world::forget(0);
    let drawn = drawn?;
    (0..texts.len())
        .map(|i| {
            let id = i.to_string();
            let line = drawn.lines().iter().find(|p| p.id == id);
            line.map(|p| (p.rows, p.last_row))
                .ok_or_else(|| PaperError("a line was not drawn".into()))
        })
        .collect()
}

/// Calls `found` for every labelled group, with its place on the page.
fn walk(frame: &Frame, origin: Point, found: &mut impl FnMut(String, Point, &Frame)) {
    for (pos, item) in frame.items() {
        let FrameItem::Group(group) = item else {
            continue;
        };
        let at = origin + *pos + Point::new(group.transform.tx, group.transform.ty);
        if let Some(label) = group.label {
            found(label.resolve().to_string(), at, &group.frame);
        }
        walk(&group.frame, at, found);
    }
}

struct Measured {
    size: (f64, f64),
    rows: usize,
    /// Left and right edge of the text in the last row.
    last_right: Option<(f64, f64)>,
}

fn measure(frame: &Frame, at: Point) -> Measured {
    let mut runs = Vec::new();
    texts(frame, at, &mut runs);
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows = 0;
    let mut baseline = f64::NEG_INFINITY;
    let mut last: Option<(f64, f64)> = None;
    for (y, left, right) in runs {
        if y - baseline > SAME_ROW {
            rows += 1;
            baseline = y;
            last = Some((left, right));
        } else if let Some(row) = &mut last {
            *row = (row.0.min(left), row.1.max(right));
        }
    }
    Measured {
        size: (frame.width().to_pt(), frame.height().to_pt()),
        rows,
        last_right: last,
    }
}

/// The baseline, left and right edge of every run of text.
fn texts(frame: &Frame, origin: Point, out: &mut Vec<(f64, f64, f64)>) {
    for (pos, item) in frame.items() {
        let at = origin + *pos;
        match item {
            FrameItem::Group(group) => {
                texts(
                    &group.frame,
                    at + Point::new(group.transform.tx, group.transform.ty),
                    out,
                );
            }
            FrameItem::Text(text) => {
                out.push((at.y.to_pt(), at.x.to_pt(), (at.x + text.width()).to_pt()));
            }
            _ => {}
        }
    }
}

/// The frame without its links, so that the SVG refers to nothing outside itself.
fn unlinked(frame: &Frame) -> Frame {
    let mut out = Frame::new(frame.size(), frame.kind());
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Link(..) => {}
            FrameItem::Group(group) => {
                let mut group = group.clone();
                group.frame = unlinked(&group.frame);
                out.push(*pos, FrameItem::Group(group));
            }
            other => out.push(*pos, other.clone()),
        }
    }
    out
}

/// The same SVG in fewer bytes: short names for the glyphs, and no attributes that say what is
/// so anyway. The text on the page is outlines, so nothing of the user's can be changed by this.
fn shorter(svg: &str) -> String {
    let svg = svg
        .replace(" fill-rule=\"nonzero\"", "")
        .replace(" y=\"0\"", "");
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg.as_str();
    // Glyphs are named `g` and 32 hexadecimal digits, where defined and where used.
    while let Some(found) = rest
        .find("\"#g")
        .map(|i| i + 2)
        .into_iter()
        .chain(rest.find("id=\"g").map(|i| i + 4))
        .min()
    {
        let (before, after) = rest.split_at(found);
        out.push_str(before);
        let end = after.find('"').unwrap_or(after.len());
        let next = names.len();
        let number = *names.entry(&after[..end]).or_insert(next);
        out.push('g');
        out.push_str(&number.to_string());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

impl Drawn {
    /// Every line by id, and the headline as `headline`.
    pub fn lines(&self) -> &[Placed] {
        &self.lines
    }

    /// How many pages it takes.
    pub fn pages(&self) -> usize {
        self.document.pages().len()
    }

    /// The share of the first page's usable height that is used, from 0 to 1.
    pub fn full(&self) -> f64 {
        self.full
    }

    /// The page's width in points.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The page's height in points.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// The first page as SVG: glyph outlines only, with no script, link or outside reference.
    pub fn svg(&self) -> String {
        let Some(page) = self.document.pages().first() else {
            return String::new();
        };
        let mut page = page.clone();
        page.frame = unlinked(&page.frame);
        shorter(&typst_svg::svg(&page, &SvgOptions::default()))
    }

    /// The pages as a PDF with real text, the fonts in it, links, and this title and author.
    pub fn pdf(&self, title: &str, author: &str) -> Result<Vec<u8>, PaperError> {
        let mut document = self.document.clone();
        let info = document.info_mut();
        info.title = Some(data::plain(title).into());
        info.author = vec![data::plain(author).into()];
        let options = PdfOptions {
            creator: Smart::Custom(Some("Talaria".into())),
            ..PdfOptions::default()
        };
        let pdf = typst_pdf::pdf(&document, &options).map_err(|errors| {
            PaperError(
                errors
                    .iter()
                    .map(|e| e.message.to_string())
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        });
        world::forget(0);
        pdf
    }

    /// The page's text in reading order, without markers.
    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// The height of the first row of an entry, by `section-block` of the sheet drawn.
    pub(super) fn head_height(&self, section: usize, block: usize) -> Option<f64> {
        self.heads.get(&format!("{section}-{block}")).copied()
    }

    /// The usable height of a page in points.
    pub(super) fn usable(&self) -> f64 {
        self.height - 2.0 * MARGIN
    }
}
