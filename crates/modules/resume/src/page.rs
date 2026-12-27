//! The one door to drawing and fitting a page.
//!
//! STAND-IN: `paper::draw` and `paper::fit` are being built apart from this. Once they are there,
//! delete the module below and this file becomes:
//!
//! ```ignore
//! pub(crate) use crate::paper::{draw, fit};
//! ```

pub(crate) use stand_in::{draw, fit};

/// A plain layout with the same calls as `paper`: rows of so many letters, one A4 page.
mod stand_in {
    // It answers as `paper` will, whether or not this layout needs to.
    #![allow(clippy::unused_self, clippy::unnecessary_wraps)]

    use std::fmt::Write;

    use crate::paper::{Choice, Line, PaperError, Placed, Sheet};

    const WIDTH: f64 = 595.0;
    const HEIGHT: f64 = 842.0;
    const EDGE: f64 = 36.0;
    const ROW: f64 = 13.0;
    const LETTERS: usize = 100;

    pub(crate) struct Drawn {
        /// Each row's text, top to bottom.
        rows: Vec<String>,
        lines: Vec<Placed>,
    }

    impl Drawn {
        pub fn lines(&self) -> &[Placed] {
            &self.lines
        }
        pub fn pages(&self) -> usize {
            self.rows.len().div_ceil(rows_per_page()).max(1)
        }
        pub fn width(&self) -> f64 {
            WIDTH
        }
        pub fn height(&self) -> f64 {
            HEIGHT
        }
        pub fn svg(&self) -> String {
            let mut out = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" \
                 font-family=\"sans-serif\" font-size=\"10\"><rect width=\"100%\" height=\"100%\" \
                 fill=\"white\"/>"
            );
            for (i, row) in self.rows.iter().take(rows_per_page()).enumerate() {
                let row = row
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let _ = write!(
                    out,
                    "<text x=\"{EDGE}\" y=\"{}\">{row}</text>",
                    top(i) + 10.0
                );
            }
            out.push_str("</svg>");
            out
        }
        pub fn pdf(&self, title: &str, author: &str) -> Result<Vec<u8>, PaperError> {
            let safe = |s: &str| {
                s.chars()
                    .map(|c| {
                        if c.is_ascii() && !c.is_control() {
                            c
                        } else {
                            '?'
                        }
                    })
                    .collect::<String>()
                    .replace('\\', "\\\\")
                    .replace('(', "\\(")
                    .replace(')', "\\)")
            };
            let mut page = String::from("BT /F1 9 Tf\n");
            for (i, row) in self.rows.iter().take(rows_per_page()).enumerate() {
                let y = HEIGHT - top(i) - 10.0;
                let _ = writeln!(page, "1 0 0 1 {EDGE} {y} Tm ({}) Tj", safe(row));
            }
            page.push_str("ET");
            Ok(format!(
                "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
                 2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
                 3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 {WIDTH} {HEIGHT}]/Contents 4 0 R\
                 /Resources<</Font<</F1<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>>>>>>>endobj\n\
                 4 0 obj<</Length {}>>stream\n{page}\nendstream endobj\n\
                 5 0 obj<</Title({})/Author({})>>endobj\n\
                 trailer<</Root 1 0 R/Info 5 0 R>>\n%%EOF\n",
                page.len(),
                safe(title),
                safe(author)
            )
            .into_bytes())
        }
        pub fn text(&self) -> String {
            self.rows.join("\n")
        }
    }

    #[allow(dead_code)] // The same fields as `paper::Fitted`, of which not all are read.
    pub(crate) struct Fitted {
        pub sheet: Sheet,
        pub drawn: Drawn,
        pub used: Vec<(String, usize)>,
        pub left_out: Vec<String>,
    }

    fn rows_per_page() -> usize {
        // A whole number of rows: 59.
        59
    }

    fn top(row: usize) -> f64 {
        EDGE + ROW * f64::from(u32::try_from(row).unwrap_or(0))
    }

    fn wrap(text: &str) -> Vec<String> {
        let mut rows = vec![String::new()];
        for word in text.replace("**", "").split_whitespace() {
            let last = rows.len() - 1;
            if !rows[last].is_empty() && rows[last].len() + word.len() >= LETTERS {
                rows.push(word.into());
            } else {
                if !rows[last].is_empty() {
                    rows[last].push(' ');
                }
                rows[last].push_str(word);
            }
        }
        rows
    }

    pub(crate) fn draw(sheet: &Sheet) -> Result<Drawn, PaperError> {
        let mut rows = vec![sheet.name.clone(), sheet.headline.clone()];
        let contacts: Vec<&str> = sheet.contacts.iter().map(|c| c.text.as_str()).collect();
        rows.push(contacts.join("  |  "));
        let mut lines = Vec::new();
        for section in sheet.sections.iter().filter(|s| !s.blocks.is_empty()) {
            rows.push(String::new());
            rows.push(section.title.to_uppercase());
            for block in &section.blocks {
                if let Some(head) = &block.head {
                    rows.push(format!("{}  {}  {}", head.name, head.about, head.right));
                }
                for line in &block.lines {
                    let mark = if line.bullet { "- " } else { "" };
                    let wrapped = wrap(&format!("{mark}{}", line.text));
                    let last = wrapped.last().map_or(0, String::len);
                    lines.push(Placed {
                        id: line.id.clone(),
                        page: rows.len() / rows_per_page(),
                        x: EDGE,
                        y: top(rows.len() % rows_per_page()),
                        w: WIDTH - 2.0 * EDGE,
                        h: ROW * f64::from(u32::try_from(wrapped.len()).unwrap_or(1)),
                        rows: wrapped.len(),
                        last_row: f64::from(u32::try_from(last.min(LETTERS)).unwrap_or(0)) / 100.0,
                    });
                    rows.extend(wrapped);
                }
            }
        }
        Ok(Drawn { rows, lines })
    }

    /// Pinned lines first, then the best ranked, while they fit on the page.
    pub(crate) fn fit(sheet: &Sheet, choices: &[Choice]) -> Result<Fitted, PaperError> {
        let mut order: Vec<usize> = (0..choices.len()).collect();
        order.sort_by_key(|&i| (!choices[i].pinned, choices[i].rank));
        let build = |taken: &[usize]| {
            let mut sheet = sheet.clone();
            for (i, choice) in choices.iter().enumerate() {
                let block = sheet
                    .sections
                    .get_mut(choice.place.0)
                    .and_then(|s| s.blocks.get_mut(choice.place.1));
                if let (true, Some(block)) = (taken.contains(&i), block) {
                    block.lines.push(Line {
                        id: choice.id.clone(),
                        text: choice.wordings.first().cloned().unwrap_or_default(),
                        bullet: choice.bullet,
                    });
                }
            }
            sheet
        };
        let mut taken = Vec::new();
        let mut left_out = Vec::new();
        for i in order {
            taken.push(i);
            if !choices[i].pinned && draw(&build(&taken))?.pages() > 1 {
                taken.pop();
                left_out.push(choices[i].id.clone());
            }
        }
        let sheet = build(&taken);
        let drawn = draw(&sheet)?;
        let used = choices
            .iter()
            .enumerate()
            .filter(|(i, _)| taken.contains(i))
            .map(|(_, c)| (c.id.clone(), 0))
            .collect();
        Ok(Fitted {
            sheet,
            drawn,
            used,
            left_out,
        })
    }
}
