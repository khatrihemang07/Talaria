//! Choosing lines and wordings so that they make one full page.
//!
//! The rules, in order:
//!
//! 1. Pinned lines are always in.
//! 2. The main section is the one holding the best ranked choice of an entry (a block with a
//!    head) whose section may lead, such as the experience. Each of its entries with choices
//!    keeps its best line. Where no such entry has a choice, there is no main section.
//! 3. The two projects with the best ranked lines then get their best one each, and after that a
//!    second each, while there is room.
//! 4. Then as many lines as fit, of any entry but the projects, by rank. Work and research then
//!    take their longer wordings, then the projects theirs, which begin with their shortest, and
//!    only the room left after that goes to more lines of the
//!    projects, at most three each, and to lines that were put last. Lines of a block stand in
//!    rank order. An entry left with no line at all, fixed or chosen, loses its head, unless it
//!    stays.
//! 5. A bullet is used in a wording that fills three quarters of its last row, a row of one too.
//!    Where none does, or none that does has room, the fullest come next. A wording of several
//!    rows that ends on a few words is used only where a line has no other, or where the page
//!    still has room at the end. A line that does not
//!    fit is tried in its other wordings, and up to two weaker lines may be shortened to make
//!    room for it.
//!    Room that is left after that goes to longer wordings, whether or not they fill their rows.
//! 6. Spacing alone takes up the last bit, or saves it, by the same rule as [`draw`](super::draw),
//!    so that drawing the sheet given back gives the same page.
//!
//! When what must be on the page (rules 1 and 2) does not fit even with the shortest wordings and
//! the closest spacing, the page is given back with more than one page and nothing else added.

use std::collections::{BTreeMap, HashSet};

use super::data::Look;
use super::page::{Drawn, draw_with};
use super::{Choice, Line, PaperError, Placed, Sheet, world};

/// The share of the width a bullet's last row should use at least.
pub(crate) const FULL_ROW: f64 = 0.75;
/// Under this share, the last row of a wording of several rows is nearly empty.
const WIDOW: f64 = 0.3;
/// Normal spacing, the closest one, and the wider ones tried in turn.
const NORMAL: f64 = 1.0;
const CLOSE: f64 = 0.82;
const WIDER: [f64; 4] = [1.12, 1.24, 1.36, 1.48];
/// A page fuller than this needs no wider spacing; an emptier one than `STRETCH_FROM` is left as
/// it is.
const FULL_ENOUGH: f64 = 0.965;
const STRETCH_FROM: f64 = 0.88;
/// So many projects show whatever the ranks of other lines, each with so many of its own.
const PROJECTS: usize = 2;
const PROJECT_LINES: usize = 2;
/// The most lines a project shows, however much room there is.
const PROJECT_MOST: usize = 3;
/// From this rank on a line was put last: it is only added when nothing else fills the room.
pub(crate) const BEHIND: u32 = 1000;
/// No more drawings than this are spent on adding lines.
const MOST_DRAWINGS: usize = 90;
/// No more drawings than this are spent on longer wordings.
const MOST_LENGTHENINGS: usize = 24;
/// How many times shortening weaker lines is tried.
const MOST_SHORTENINGS: usize = 3;

/// A sheet with the lines that were chosen.
#[derive(Debug, Clone)]
pub struct Fitted {
    /// The sheet with the chosen lines in their blocks.
    pub sheet: Sheet,
    /// That sheet, drawn.
    pub drawn: Drawn,
    /// The id of each choice on the page and which wording it has, as they stand on the page.
    pub used: Vec<(String, usize)>,
    /// The ids of the choices not on the page, best rank first.
    pub left_out: Vec<String>,
}

/// The sheet with these lines, each a choice and its wording, in the order given, without the
/// entries and groups that are left empty.
pub(crate) fn placed(
    sheet: &Sheet,
    choices: &[Choice],
    on: impl IntoIterator<Item = (usize, usize)>,
) -> Sheet {
    let mut sheet = sheet.clone();
    for (i, w) in on {
        let choice = &choices[i];
        let (s, b) = choice.place;
        sheet.sections[s].blocks[b].lines.push(Line {
            id: choice.id.clone(),
            text: choice.wordings[w].clone(),
            bullet: choice.bullet,
        });
    }
    let offered: HashSet<(usize, usize)> = choices.iter().map(|c| c.place).collect();
    for (s, section) in sheet.sections.iter_mut().enumerate() {
        let mut b = 0;
        section.blocks.retain(|block| {
            let keep = !block.lines.is_empty()
                || (block.head.is_some() && (block.stays || !offered.contains(&(s, b))));
            b += 1;
            keep
        });
    }
    sheet.sections.retain(|s| !s.blocks.is_empty());
    sheet
}

/// Puts as many choices into the sheet as make one page, by the rules of this module.
pub fn fit(sheet: &Sheet, choices: &[Choice]) -> Result<Fitted, PaperError> {
    fit_look(sheet, choices, Look::default()).map(|(fitted, _)| fitted)
}

/// [`fit`] in one of the looks `a`, `b` or `c`, and how many drawings it took. For showing the
/// looks side by side.
#[doc(hidden)]
pub fn fit_in_look(
    sheet: &Sheet,
    choices: &[Choice],
    look: char,
) -> Result<(Fitted, usize), PaperError> {
    let look = match look {
        'b' => Look::Ruled,
        'c' => Look::Sans,
        _ => Look::Refined,
    };
    fit_look(sheet, choices, look)
}

/// Draws with the spacing that suits the sheet.
pub(super) fn settle(sheet: &Sheet, look: Look, drawings: &mut usize) -> Result<Drawn, PaperError> {
    let mut at = |spread| {
        *drawings += 1;
        draw_with(sheet, look, spread)
    };
    let mut best = at(NORMAL)?;
    if best.pages() > 1 {
        let close = at(CLOSE)?;
        return Ok(if close.pages() < best.pages() {
            close
        } else {
            best
        });
    }
    if best.full() >= STRETCH_FROM {
        for spread in WIDER {
            if best.full() >= FULL_ENOUGH {
                break;
            }
            let wider = at(spread)?;
            if wider.pages() > 1 {
                break;
            }
            best = wider;
        }
    }
    Ok(best)
}

/// What a wording takes on the page.
#[derive(Clone, Copy)]
struct Size {
    index: usize,
    height: f64,
}

struct Fitter<'a> {
    sheet: &'a Sheet,
    choices: &'a [Choice],
    look: Look,
    /// Of each choice, the wordings to use, the preferred one first.
    wordings: Vec<Vec<Size>>,
    /// Of each choice, those kept back for ending on a few words: only room to spare takes one.
    widows: Vec<Vec<Size>>,
    /// Heights of the entries' first rows.
    heads: BTreeMap<(usize, usize), f64>,
    /// The choices, best rank first.
    by_rank: Vec<usize>,
    spread: f64,
    drawings: usize,
}

/// Which wording of each choice is on the page, if any.
type Chosen = Vec<Option<usize>>;

impl Fitter<'_> {
    /// The sheet with the chosen lines, best rank first.
    fn build(&self, chosen: &Chosen) -> Sheet {
        let on = self
            .by_rank
            .iter()
            .filter_map(|&i| chosen[i].map(|w| (i, w)));
        placed(self.sheet, self.choices, on)
    }

    fn draw(&mut self, chosen: &Chosen) -> Result<Drawn, PaperError> {
        self.drawings += 1;
        draw_with(&self.build(chosen), self.look, self.spread)
    }

    /// Takes `next` for `chosen` if it still makes one page.
    fn accept(
        &mut self,
        chosen: &mut Chosen,
        drawn: &mut Drawn,
        next: Chosen,
    ) -> Result<bool, PaperError> {
        let tried = self.draw(&next)?;
        let fits = tried.pages() == 1;
        if fits {
            (*chosen, *drawn) = (next, tried);
        }
        Ok(fits)
    }

    /// The room left at the foot of the page, in points.
    fn room(drawn: &Drawn) -> f64 {
        (1.0 - drawn.full()) * drawn.usable()
    }

    /// The least room that adding this wording takes.
    fn needs(&self, chosen: &Chosen, i: usize, size: Size) -> f64 {
        let place = self.choices[i].place;
        let shown = self.sheet.sections[place.0].blocks[place.1].head.is_none()
            || self.sheet.sections[place.0].blocks[place.1].stays
            || !self.sheet.sections[place.0].blocks[place.1]
                .lines
                .is_empty()
            || chosen
                .iter()
                .zip(self.choices)
                .any(|(c, o)| c.is_some() && o.place == place);
        size.height
            + if shown {
                0.0
            } else {
                self.heads.get(&place).copied().unwrap_or(0.0)
            }
    }

    /// Tries each wording of `i`, the preferred one first.
    fn add(
        &mut self,
        chosen: &mut Chosen,
        drawn: &mut Drawn,
        i: usize,
    ) -> Result<bool, PaperError> {
        for size in self.wordings[i].clone() {
            if self.drawings >= MOST_DRAWINGS {
                break;
            }
            if self.needs(chosen, i, size) > Self::room(drawn) + 0.5 {
                continue;
            }
            let mut next = chosen.clone();
            next[i] = Some(size.index);
            if self.accept(chosen, drawn, next)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Makes room for `i` by shortening up to two lines, the weakest first.
    fn shorten_for(
        &mut self,
        chosen: &mut Chosen,
        drawn: &mut Drawn,
        i: usize,
    ) -> Result<bool, PaperError> {
        let Some(&shortest) = self.wordings[i]
            .iter()
            .min_by(|a, b| a.height.total_cmp(&b.height))
        else {
            return Ok(false);
        };
        let mut next = chosen.clone();
        next[i] = Some(shortest.index);
        let mut saved = Self::room(drawn);
        let mut shortened = 0;
        for &other in self.by_rank.iter().rev() {
            if shortened == 2 || saved >= self.needs(chosen, i, shortest) {
                break;
            }
            let Some(now) =
                next[other].and_then(|w| self.wordings[other].iter().find(|s| s.index == w))
            else {
                continue;
            };
            let shorter = self.wordings[other]
                .iter()
                .find(|s| s.height + 1.0 < now.height);
            if let Some(shorter) = shorter.filter(|_| other != i) {
                saved += now.height - shorter.height;
                next[other] = Some(shorter.index);
                shortened += 1;
            }
        }
        if shortened == 0 || saved < self.needs(chosen, i, shortest) {
            return Ok(false);
        }
        self.accept(chosen, drawn, next)
    }

    /// Draws every wording of every choice once, and notes which to use and what they take.
    fn measure(&mut self) -> Result<(), PaperError> {
        let mut all = self.sheet.clone();
        for (i, choice) in self.choices.iter().enumerate() {
            let (s, b) = choice.place;
            for (w, text) in choice.wordings.iter().enumerate() {
                all.sections[s].blocks[b].lines.push(Line {
                    id: format!("\u{1}{i}/{w}"),
                    text: text.clone(),
                    bullet: choice.bullet,
                });
            }
        }
        self.drawings += 1;
        let drawn = draw_with(&all, self.look, NORMAL)?;
        let placed: BTreeMap<&str, &Placed> =
            drawn.lines().iter().map(|p| (p.id.as_str(), p)).collect();
        for (i, choice) in self.choices.iter().enumerate() {
            let (mut good, mut poor, mut widows) = (Vec::new(), Vec::new(), Vec::new());
            for index in 0..choice.wordings.len() {
                let Some(p) = placed.get(format!("\u{1}{i}/{index}").as_str()) else {
                    return Err(PaperError("a wording was not drawn".into()));
                };
                let size = Size { index, height: p.h };
                let widow = p.rows > 1 && p.last_row < WIDOW;
                if widow {
                    widows.push((p.last_row, size));
                } else if !choice.bullet || p.last_row >= FULL_ROW {
                    good.push(size);
                } else {
                    poor.push((p.last_row, size));
                }
            }
            // The fullest last row first, among those that fill too little.
            let fullest = |mut all: Vec<(f64, Size)>| {
                all.sort_by(|a, b| b.0.total_cmp(&a.0));
                all.into_iter().map(|(_, s)| s)
            };
            good.extend(fullest(poor));
            let mut widows: Vec<Size> = fullest(widows).collect();
            if good.is_empty() {
                good.append(&mut widows);
            }
            self.wordings.push(good);
            self.widows.push(widows);
        }
        // Blocks left out of the drawing for having nothing have no lines here either.
        for choice in self.choices {
            let (s, b) = choice.place;
            if let Some(height) = drawn.head_height(s, b) {
                self.heads.insert(choice.place, height);
            }
        }
        Ok(())
    }

    /// It is a line of a project.
    fn project(&self, i: usize) -> bool {
        let (s, b) = self.choices[i].place;
        self.sheet.sections[s].blocks[b].project
    }

    /// It is a line of paid work or research.
    fn leads(&self, i: usize) -> bool {
        let (s, b) = self.choices[i].place;
        self.sheet.sections[s].blocks[b].leads
    }

    /// The lines that must be on the page, the others in the order they are to be added, and those
    /// that only take the room left once the work is told in full: more of a project, and what was
    /// put last.
    fn order(&self) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let headed = |i: usize| {
            let (s, b) = self.choices[i].place;
            self.sheet.sections[s].blocks[b].head.is_some()
        };
        let project = |(s, b): (usize, usize)| self.sheet.sections[s].blocks[b].project;
        // Only paid work and research can be main: a main section holds all its entries on the page.
        let main = self
            .by_rank
            .iter()
            .find(|&&i| headed(i) && self.leads(i))
            .map(|&i| self.choices[i].place.0);
        let mut served: HashSet<(usize, usize)> = self
            .choices
            .iter()
            .filter(|c| c.pinned)
            .map(|c| c.place)
            .collect();
        let (mut must, mut others) = (Vec::new(), Vec::new());
        for &i in &self.by_rank {
            let choice = &self.choices[i];
            let place = choice.place;
            // Pinned, or the best line of an entry of the main section.
            if choice.pinned || headed(i) && Some(place.0) == main && served.insert(place) {
                must.push(i);
            } else {
                others.push(i);
            }
        }

        // How many lines each of the two projects shows. One with a pinned line shows already.
        let mut shown: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for &i in &must {
            let place = self.choices[i].place;
            if project(place) {
                *shown.entry(place).or_default() += 1;
            }
        }
        for &i in &others {
            let place = self.choices[i].place;
            if shown.len() < PROJECTS && project(place) {
                shown.entry(place).or_default();
            }
        }
        // Each of the two gets one line, then each a second, before anything else.
        let mut first = Vec::new();
        for lines in 1..=PROJECT_LINES {
            others.retain(|&i| {
                let Some(count) = shown.get_mut(&self.choices[i].place) else {
                    return true;
                };
                let take = *count < lines && (lines == 1 || self.choices[i].rank < BEHIND);
                if take {
                    *count += 1;
                    first.push(i);
                }
                !take
            });
        }
        let mut extra = Vec::new();
        for i in others {
            let place = self.choices[i].place;
            if project(place) {
                let count = shown.entry(place).or_default();
                if *count < PROJECT_MOST {
                    *count += 1;
                    extra.push(i);
                }
            } else if self.choices[i].rank < BEHIND {
                first.push(i);
            } else {
                extra.push(i);
            }
        }
        // What was put last comes last, whatever it is about.
        extra.sort_by_key(|&i| self.choices[i].rank);
        (must, first, extra)
    }

    fn choose(&mut self) -> Result<Chosen, PaperError> {
        let (must, queue, extra) = self.order();
        let mut chosen: Chosen = vec![None; self.choices.len()];
        for &i in &must {
            chosen[i] = self.wordings[i].first().map(|s| s.index);
        }
        let mut drawn = self.draw(&chosen)?;
        if drawn.pages() > 1 {
            for &i in &must {
                chosen[i] = self.wordings[i]
                    .iter()
                    .min_by(|a, b| a.height.total_cmp(&b.height))
                    .map(|s| s.index);
            }
            drawn = self.draw(&chosen)?;
        }
        if drawn.pages() > 1 {
            self.spread = CLOSE;
            drawn = self.draw(&chosen)?;
            if drawn.pages() > 1 {
                return Ok(chosen);
            }
        }

        // The most of the queue that fits with every line in its preferred wording.
        let with = |fitter: &Self, base: &Chosen, n: usize| {
            let mut next = base.clone();
            for &i in &queue[..n] {
                // A project begins with its shortest, and says more once the work is told.
                let all = fitter.wordings[i].iter();
                let first = if fitter.project(i) {
                    all.min_by(|a, b| a.height.total_cmp(&b.height))
                } else {
                    fitter.wordings[i].first()
                };
                next[i] = first.map(|s| s.index);
            }
            next
        };
        let base = chosen.clone();
        let (mut fits, mut over) = (0, queue.len() + 1);
        while over - fits > 1 {
            let middle = usize::midpoint(fits, over);
            let next = with(self, &base, middle);
            if self.accept(&mut chosen, &mut drawn, next)? {
                fits = middle;
            } else {
                over = middle;
            }
        }

        // Then whatever still has room, best rank first.
        let mut shortenings = 0;
        for &i in &queue[fits..] {
            if !self.add(&mut chosen, &mut drawn, i)?
                && shortenings < MOST_SHORTENINGS
                && self.drawings < MOST_DRAWINGS
            {
                shortenings += 1;
                self.shorten_for(&mut chosen, &mut drawn, i)?;
            }
        }
        // Work and research are told in full before a project says more.
        let work: Vec<usize> = self
            .by_rank
            .iter()
            .copied()
            .filter(|&i| self.leads(i))
            .collect();
        self.lengthen(&mut chosen, &mut drawn, &work)?;
        let all = self.by_rank.clone();
        self.lengthen(&mut chosen, &mut drawn, &all)?;
        for i in extra {
            self.add(&mut chosen, &mut drawn, i)?;
        }
        self.lengthen(&mut chosen, &mut drawn, &all)?;
        Ok(chosen)
    }

    /// While the page has room, `lines` take longer wordings in their order, however their last
    /// rows end: a full page matters more than a full row.
    fn lengthen(
        &mut self,
        chosen: &mut Chosen,
        drawn: &mut Drawn,
        lines: &[usize],
    ) -> Result<(), PaperError> {
        let last = self.drawings + MOST_LENGTHENINGS;
        for &i in lines {
            let mut longer = [self.wordings[i].as_slice(), &self.widows[i]].concat();
            let Some(now) = chosen[i].and_then(|w| longer.iter().find(|s| s.index == w).copied())
            else {
                continue;
            };
            longer.retain(|s| s.height > now.height + 1.0);
            longer.sort_by(|a, b| b.height.total_cmp(&a.height));
            for size in longer {
                if drawn.full() >= FULL_ENOUGH || self.drawings >= last {
                    return Ok(());
                }
                if size.height - now.height > Self::room(drawn) + 0.5 {
                    continue;
                }
                let mut next = chosen.clone();
                next[i] = Some(size.index);
                if self.accept(chosen, drawn, next)? {
                    break;
                }
            }
        }
        Ok(())
    }
}

fn check(sheet: &Sheet, choices: &[Choice]) -> Result<(), PaperError> {
    for choice in choices {
        let (s, b) = choice.place;
        if sheet
            .sections
            .get(s)
            .and_then(|s| s.blocks.get(b))
            .is_none()
        {
            return Err(PaperError(format!("choice {} has no block", choice.id)));
        }
        if choice.wordings.is_empty() {
            return Err(PaperError(format!("choice {} has no wording", choice.id)));
        }
    }
    Ok(())
}

fn fit_look(sheet: &Sheet, choices: &[Choice], look: Look) -> Result<(Fitted, usize), PaperError> {
    check(sheet, choices)?;
    let mut by_rank: Vec<usize> = (0..choices.len()).collect();
    by_rank.sort_by_key(|&i| choices[i].rank);
    let mut fitter = Fitter {
        sheet,
        choices,
        look,
        wordings: Vec::new(),
        widows: Vec::new(),
        heads: BTreeMap::new(),
        by_rank,
        spread: NORMAL,
        drawings: 0,
    };
    let result = (|| {
        fitter.measure()?;
        let chosen = fitter.choose()?;
        let sheet = fitter.build(&chosen);
        let drawn = settle(&sheet, look, &mut fitter.drawings)?;
        Ok((chosen, sheet, drawn))
    })();
    world::forget(0);
    let (chosen, sheet, drawn) = result?;

    let index: BTreeMap<&str, usize> = choices
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let used = drawn
        .lines()
        .iter()
        .filter_map(|p| {
            let &i = index.get(p.id.as_str())?;
            Some((p.id.clone(), chosen[i]?))
        })
        .collect();
    let left_out = fitter
        .by_rank
        .iter()
        .filter(|&&i| chosen[i].is_none())
        .map(|&i| choices[i].id.clone())
        .collect();
    Ok((
        Fitted {
            sheet,
            drawn,
            used,
            left_out,
        },
        fitter.drawings,
    ))
}
