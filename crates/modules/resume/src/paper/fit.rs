//! Choosing lines and wordings so that they make one full page.
//!
//! The rules, in order:
//!
//! 1. Every line starts in its fullest wording of two rows at most. A wording of three rows or
//!    more is used only where a line has no shorter one. A project has three lines at most.
//! 2. While that does not fit at the closest spacing, the last line in the order is shortened to
//!    its next shorter wording, and else dropped. A pinned line, the best line of a job and the
//!    best line of each of the two best ranked projects are never dropped.
//! 3. Room that is left goes to longer wordings, in order, and then to the lines that were
//!    dropped, where one fits as a whole. Lines of a block stand in order. An entry left with no
//!    line at all loses its head, unless it stays.
//! 4. A bullet is used in a wording that fills three quarters of its last row, a row of one too.
//!    Where none does, the fullest come next. A wording of several rows that ends on a few words
//!    is used only where a line has no other of two rows at most.
//! 5. Spacing alone takes up the last bit, or saves it, by the same rule as [`draw`](super::draw),
//!    so that drawing the sheet given back gives the same page.
//!
//! When what may not be dropped does not fit even with the shortest wordings and the closest
//! spacing, the page is given back with more than one page and nothing else added.

use std::collections::{BTreeMap, HashSet};

use super::data::Look;
use super::page::{Drawn, draw_with};
use super::{Block, Choice, Line, PaperError, Placed, Sheet, world};

/// The share of the width a bullet's last row should use at least.
const FULL_ROW: f64 = 0.75;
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
/// So many projects keep a line.
pub(crate) const PROJECTS: usize = 2;
/// The most lines a project shows, however much room there is.
const PROJECT_MOST: usize = 3;
/// A wording takes no more rows than this where a shorter one exists.
const MOST_ROWS: usize = 2;
/// No more drawings than this are spent on adding lines back.
const MOST_DRAWINGS: usize = 90;
/// No more drawings than this are spent on longer wordings.
const MOST_LENGTHENINGS: usize = 24;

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
/// entries and groups that are left empty. A block that got a line also gets its tools line.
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
    for block in sheet.sections.iter_mut().flat_map(|s| &mut s.blocks) {
        if let Some(tools) = block.tools.take()
            && !block.lines.is_empty()
        {
            block.lines.insert(0, tools);
        }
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
    /// Of each choice, those kept back for ending on a few words: only making room takes one.
    widows: Vec<Vec<Size>>,
    /// Heights of the entries' first rows, and of their tools lines.
    heads: BTreeMap<(usize, usize), f64>,
    tools: BTreeMap<(usize, usize), f64>,
    /// The choices, best rank first.
    by_rank: Vec<usize>,
    spread: f64,
    drawings: usize,
}

/// Which wording of each choice is on the page, if any.
type Chosen = Vec<Option<usize>>;

/// One step of making room: a shorter wording for a line, or none.
type Cut = (usize, Option<usize>);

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

    fn block(&self, place: (usize, usize)) -> &Block {
        &self.sheet.sections[place.0].blocks[place.1]
    }

    /// How many lines the block of `i` has on the page.
    fn held(&self, chosen: &Chosen, place: (usize, usize)) -> usize {
        let choices = chosen.iter().zip(self.choices);
        choices
            .filter(|(c, o)| c.is_some() && o.place == place)
            .count()
    }

    /// The least room that adding this wording takes.
    fn needs(&self, chosen: &Chosen, i: usize, size: Size) -> f64 {
        let place = self.choices[i].place;
        let block = self.block(place);
        if self.held(chosen, place) > 0 {
            return size.height;
        }
        let offered = block.head.is_some() && !block.stays && block.lines.is_empty();
        let head = self.heads.get(&place).filter(|_| offered);
        let tools = self.tools.get(&place);
        size.height + head.unwrap_or(&0.0) + tools.unwrap_or(&0.0)
    }

    /// Tries each wording of `i`, the preferred one first.
    fn add(&mut self, chosen: &mut Chosen, drawn: &mut Drawn, i: usize) -> Result<(), PaperError> {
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
                break;
            }
        }
        Ok(())
    }

    /// Draws every wording of every choice once, and notes which to use and what they take.
    fn measure(&mut self) -> Result<(), PaperError> {
        let mut all = self.sheet.clone();
        for block in all.sections.iter_mut().flat_map(|s| &mut s.blocks) {
            if let Some(tools) = block.tools.take() {
                block.lines.push(tools);
            }
        }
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
        let drawn = draw_with(&all, self.look, self.spread)?;
        let placed: BTreeMap<&str, &Placed> =
            drawn.lines().iter().map(|p| (p.id.as_str(), p)).collect();
        for (i, choice) in self.choices.iter().enumerate() {
            let (mut good, mut poor, mut widows) = (Vec::new(), Vec::new(), Vec::new());
            let mut long = Vec::new();
            for index in 0..choice.wordings.len() {
                let Some(p) = placed.get(format!("\u{1}{i}/{index}").as_str()) else {
                    return Err(PaperError("a wording was not drawn".into()));
                };
                let size = Size { index, height: p.h };
                let widow = p.rows > 1 && p.last_row < WIDOW;
                if p.rows > MOST_ROWS {
                    long.push(size);
                } else if widow {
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
            if good.is_empty() {
                long.sort_by(|a, b| a.height.total_cmp(&b.height));
                good = long;
            }
            self.wordings.push(good);
            self.widows.push(widows);
        }
        for (s, section) in self.sheet.sections.iter().enumerate() {
            for (b, block) in section.blocks.iter().enumerate() {
                if let Some(height) = drawn.head_height(s, b) {
                    self.heads.insert((s, b), height);
                }
                let tools = block.tools.as_ref();
                if let Some(p) = tools.and_then(|t| placed.get(t.id.as_str())) {
                    self.tools.insert((s, b), p.h);
                }
            }
        }
        Ok(())
    }

    /// Every line there is room for in principle: all, but three of a project at most.
    fn first(&self) -> Chosen {
        let mut chosen: Chosen = vec![None; self.choices.len()];
        let mut held: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        // Pinned ones are counted first.
        let mut order = self.by_rank.clone();
        order.sort_by_key(|&i| !self.choices[i].pinned);
        for i in order {
            let choice = &self.choices[i];
            let count = held.entry(choice.place).or_default();
            if choice.pinned || !self.block(choice.place).project || *count < PROJECT_MOST {
                *count += 1;
                chosen[i] = self.wordings[i].first().map(|s| s.index);
            }
        }
        chosen
    }

    /// The lines that are never dropped.
    fn owed(&self) -> HashSet<usize> {
        let pinned: HashSet<(usize, usize)> = self
            .choices
            .iter()
            .filter(|c| c.pinned)
            .map(|c| c.place)
            .collect();
        let mut owed: HashSet<usize> = (0..self.choices.len())
            .filter(|&i| self.choices[i].pinned)
            .collect();
        let mut jobs = HashSet::new();
        let mut projects = HashSet::new();
        for &i in &self.by_rank {
            let place = self.choices[i].place;
            let block = self.block(place);
            let best_of_job = block.job && jobs.insert(place);
            // One with a pinned line has its line, and counts as one of the two.
            let best_of_project =
                block.project && projects.len() < PROJECTS && projects.insert(place);
            if (best_of_job || best_of_project) && !pinned.contains(&place) {
                owed.insert(i);
            }
        }
        owed
    }

    /// The steps that make room, the last line in the order first.
    fn cuts(&self, chosen: &Chosen) -> Vec<Cut> {
        let owed = self.owed();
        let mut cuts = Vec::new();
        for &i in self.by_rank.iter().rev() {
            let all = [self.wordings[i].as_slice(), &self.widows[i]].concat();
            let Some(mut now) = chosen[i].and_then(|w| all.iter().find(|s| s.index == w).copied())
            else {
                continue;
            };
            // The next shorter one is the tallest under it, the preferred among equals.
            while let Some(shorter) = all
                .iter()
                .rev()
                .filter(|s| s.height + 1.0 < now.height)
                .max_by(|a, b| a.height.total_cmp(&b.height))
            {
                now = *shorter;
                cuts.push((i, Some(now.index)));
            }
            if !owed.contains(&i) {
                cuts.push((i, None));
            }
        }
        cuts
    }

    fn choose(&mut self) -> Result<Chosen, PaperError> {
        let all = self.first();
        let mut chosen = all.clone();
        let mut drawn = self.draw(&chosen)?;
        if drawn.pages() > 1 {
            let cuts = self.cuts(&all);
            let after = |n: usize| {
                let mut next = all.clone();
                for &(i, wording) in &cuts[..n] {
                    next[i] = wording;
                }
                next
            };
            // As few steps as will do, found by halves.
            chosen = after(cuts.len());
            drawn = self.draw(&chosen)?;
            if drawn.pages() > 1 {
                return Ok(chosen);
            }
            let (mut over, mut fits) = (0, cuts.len());
            while fits - over > 1 {
                let middle = usize::midpoint(over, fits);
                if self.accept(&mut chosen, &mut drawn, after(middle))? {
                    fits = middle;
                } else {
                    over = middle;
                }
            }
        }
        let order = self.by_rank.clone();
        self.lengthen(&mut chosen, &mut drawn, &order)?;
        for &i in &order {
            let place = self.choices[i].place;
            let full = self.block(place).project && self.held(&chosen, place) >= PROJECT_MOST;
            if chosen[i].is_none() && !full {
                self.add(&mut chosen, &mut drawn, i)?;
            }
        }
        Ok(chosen)
    }

    /// While the page has room, `lines` take longer wordings in their order, but none that ends on
    /// a few words: wider spacing fills a page better.
    fn lengthen(
        &mut self,
        chosen: &mut Chosen,
        drawn: &mut Drawn,
        lines: &[usize],
    ) -> Result<(), PaperError> {
        let last = self.drawings + MOST_LENGTHENINGS;
        for &i in lines {
            let mut longer = self.wordings[i].clone();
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
        tools: BTreeMap::new(),
        by_rank,
        spread: CLOSE,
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
    let tools: HashSet<&str> = fitter
        .sheet
        .sections
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| b.tools.as_ref())
        .map(|t| t.id.as_str())
        .collect();
    let used = drawn
        .lines()
        .iter()
        .filter_map(|p| {
            if tools.contains(p.id.as_str()) {
                return Some((p.id.clone(), 0));
            }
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
