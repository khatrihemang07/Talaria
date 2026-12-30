//! Everything that reads.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use talaria_core::{AppError, Figure, HomeContribution};

use crate::check;
use crate::edit::applied;
use crate::material::{Material, newest, skills};
use crate::model::{
    About, Content, Dismissed, Entry, HEADLINE, Highlight, Kind, Page, Strike, Telling, Written,
};
use crate::run::Run;
use crate::sheet;
use crate::store::Db;
use crate::types::{
    ResumeAbout, ResumeBox, ResumeChange, ResumeChanged, ResumeDrawing, ResumeEntry,
    ResumeEntryRow, ResumeFile, ResumeGap, ResumeHighlight, ResumeKind, ResumeLine, ResumeMark,
    ResumeOverview, ResumePage, ResumePageRow, ResumePageSection, ResumeSkill, ResumeSkills,
    ResumeStretched, ResumeTelling, ResumeTellingState, ResumeTellings, ResumeTellingsInput,
};

/// The most tailored pages listed.
const LISTED: usize = 100;
/// The tailored pages whose gaps are counted.
const COUNTED: usize = 20;
/// Tellings in one page of them.
const TELLINGS: usize = 30;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `2025-08` as "Aug 2025".
pub(crate) fn month_name(month: &str) -> String {
    let name = month
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.checked_sub(1)?));
    match (name, month.get(..4)) {
        (Some(name), Some(year)) => format!("{name} {year}"),
        _ => month.to_string(),
    }
}

pub(crate) fn dates(entry: &Entry) -> String {
    let start = entry.start.as_deref().map(month_name);
    let end = if entry.current {
        Some("now".to_string())
    } else {
        entry.end.as_deref().map(month_name)
    };
    match (start, end) {
        (Some(start), Some(end)) if start != end => format!("{start} to {end}"),
        (Some(one), _) | (None, Some(one)) => one,
        (None, None) => String::new(),
    }
}

/// Whether it waits for a decision or an answer.
fn open(h: &Highlight) -> bool {
    matches!(h.mark, ResumeMark::Suggested | ResumeMark::Outdated)
        || h.question.is_some()
        || h.estimate.as_ref().is_some_and(|e| !e.accepted)
}

/// Why no page can be made, in words.
pub(crate) fn missing_work(db: &Db) -> Result<Option<String>, AppError> {
    Ok(if db.about()?.name.is_empty() {
        Some("Add your name first.".into())
    } else if !db.all::<Highlight>()?.iter().any(Highlight::usable) {
        Some("Tell Talaria about some of your work first.".into())
    } else {
        None
    })
}

/// The gaps of the latest tailored pages, most wanted first.
pub(crate) fn gaps(db: &Db) -> Result<Vec<ResumeGap>, AppError> {
    let key = |name: &str| {
        let words: String = check::norm(name)
            .chars()
            .filter(|c| c.is_alphanumeric() || " +#./".contains(*c))
            .collect();
        words.trim().trim_end_matches('s').to_string()
    };
    let mut pages = db.all::<Page>()?;
    pages.retain(|p| p.posting.is_some() && p.content.is_some());
    pages.sort_by_key(|p| std::cmp::Reverse(p.made));
    pages.truncate(COUNTED);
    let of = u32::try_from(pages.len()).unwrap_or(0);
    let dismissed: Vec<String> = db.all::<Dismissed>()?.into_iter().map(|d| d.id).collect();
    let covered: Vec<String> = skills(db)?.iter().map(|s| key(&s.0)).collect();
    let mut out: Vec<ResumeGap> = Vec::new();
    // Newest first, so the latest wording of a gap is the one shown.
    for content in pages.iter().filter_map(|p| p.content.as_ref()) {
        let mut seen = Vec::new();
        for gap in &content.gaps {
            let key = key(&gap.name);
            let id = format!("g:{key}");
            if key.is_empty()
                || seen.contains(&id)
                || dismissed.contains(&id)
                || covered.contains(&key)
            {
                continue;
            }
            seen.push(id.clone());
            match out.iter_mut().find(|g| g.id == id) {
                Some(found) => found.jobs += 1,
                None => out.push(ResumeGap {
                    id,
                    name: gap.name.clone(),
                    question: gap.question.clone(),
                    jobs: 1,
                    of,
                }),
            }
        }
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.jobs));
    Ok(out)
}

pub(crate) fn gap(db: &Db, id: &str) -> Result<Option<ResumeGap>, AppError> {
    Ok(gaps(db)?.into_iter().find(|g| g.id == id))
}

pub(crate) fn row(run: &Run, page: &Page, print: &str) -> ResumePageRow {
    ResumePageRow {
        id: page.id.clone(),
        name: page.name.clone(),
        company: page.company.clone(),
        state: page.state,
        note: page.note.clone(),
        at: run.local(page.made),
        stale: page.content.as_ref().is_some_and(|c| c.print != print),
        taken: page.taken,
    }
}

/// The days since 1970 of a local moment such as `2026-12-26T09:42`.
fn day(local: &str) -> Option<i64> {
    let part = |at: std::ops::Range<usize>| local.get(at)?.parse::<i64>().ok();
    let (year, month, day) = (part(0..4)?, part(5..7)?, part(8..10)?);
    // Howard Hinnant's date-to-days.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468)
}

/// Tailored pages made since Monday.
fn this_week(run: &Run, pages: &[Page]) -> u32 {
    let today = day(&run.local(run.now())).unwrap_or_default();
    // 1 January 1970 was a Thursday.
    let monday = today - (today + 3).rem_euclid(7);
    let count = pages
        .iter()
        .filter(|p| p.posting.is_some() && p.content.is_some())
        .filter(|p| day(&run.local(p.made)).is_some_and(|d| d >= monday))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub(crate) fn home(run: &Run) -> Result<HomeContribution, AppError> {
    let count = run.db(|db| Ok(this_week(run, &db.all::<Page>()?)))?;
    let figure = (count > 0).then(|| Figure {
        value: count.to_string(),
        unit: if count == 1 { "resume" } else { "resumes" }.into(),
        detail: Some("Tailored this week".into()),
        bar: None,
        link: None,
    });
    Ok(HomeContribution {
        figures: figure.into_iter().collect(),
        ..HomeContribution::default()
    })
}

pub(crate) fn overview(run: &Run) -> Result<ResumeOverview, AppError> {
    let ai = run.ctx.ai().ready().err().map(|e| e.message);
    run.db(|db| {
        let print = Material::read(db)?.print();
        let highlights = db.all::<Highlight>()?;
        let mut entries = db.all::<Entry>()?;
        entries.sort_by_key(|e| std::cmp::Reverse(newest(e)));
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let entries = entries
            .into_iter()
            .map(|e| {
                let held: Vec<&Highlight> = highlights.iter().filter(|h| h.entry == e.id).collect();
                ResumeEntryRow {
                    dates: dates(&e),
                    highlights: count(held.iter().filter(|h| h.usable()).count()),
                    open: count(held.iter().filter(|h| open(h)).count()),
                    fresh: held
                        .iter()
                        .any(|h| matches!(h.mark, ResumeMark::New | ResumeMark::Changed)),
                    id: e.id,
                    kind: e.kind,
                    name: e.name,
                    role: e.role,
                }
            })
            .collect();
        let pages = db.all::<Page>()?;
        let general = db
            .all::<Kind>()?
            .into_iter()
            .map(|k| ResumeKind {
                page: pages
                    .iter()
                    .find(|p| p.kind.as_ref() == Some(&k.id))
                    .map(|p| row(run, p, &print)),
                id: k.id,
                name: k.name,
                about: k.about,
            })
            .collect();
        let tailored = pages
            .iter()
            .rev()
            .filter(|p| p.posting.is_some())
            .take(LISTED)
            .map(|p| row(run, p, &print))
            .collect();
        let mut adding = gaps(db)?;
        adding.truncate(3);
        Ok(ResumeOverview {
            entries,
            general,
            tailored,
            tailored_this_week: this_week(run, &pages),
            adding,
            missing: missing_work(db)?.or(ai),
            suggested: count(
                highlights
                    .iter()
                    .filter(|h| h.mark == ResumeMark::Suggested)
                    .count(),
            ),
            telling: db
                .all::<Telling>()?
                .iter()
                .any(|t| t.state == ResumeTellingState::Working),
        })
    })
}

fn highlight(h: Highlight) -> ResumeHighlight {
    ResumeHighlight {
        strong: !h.did.is_empty() && !h.result.is_empty(),
        id: h.id,
        entry: h.entry,
        title: h.title,
        before: h.before,
        did: h.did,
        with: h.with,
        result: h.result,
        details: h.details,
        reads_as: h.reads_as,
        question: h.question,
        estimate: h.estimate,
        mark: h.mark,
        suggestion: h.suggestion,
    }
}

pub(crate) fn entry(run: &Run, id: &str) -> Result<ResumeEntry, AppError> {
    run.db(|db| {
        let e = db.get::<Entry>(id)?;
        let readings: Vec<Telling> = db
            .all::<Telling>()?
            .into_iter()
            .filter(|t| t.repo.is_some() && t.entry.as_deref() == Some(id))
            .collect();
        let last = readings.last();
        Ok(ResumeEntry {
            dates: dates(&e),
            reading: readings
                .iter()
                .any(|t| t.state == ResumeTellingState::Working),
            trouble: last
                .filter(|t| t.state == ResumeTellingState::Failed)
                .map(|t| t.answer.clone()),
            repo_read: e.repo_read.map(|at| run.local(at)),
            highlights: db
                .all::<Highlight>()?
                .into_iter()
                .filter(|h| h.entry == id)
                .map(highlight)
                .collect(),
            id: e.id,
            kind: e.kind,
            name: e.name,
            role: e.role,
            place: e.place,
            start: e.start,
            end: e.end,
            current: e.current,
            link: e.link,
            repo: e.repo,
        })
    })
}

pub(crate) fn tellings(run: &Run, input: ResumeTellingsInput) -> Result<ResumeTellings, AppError> {
    run.db(|db| {
        let mut all = db.all::<Telling>()?;
        if let Some(entry) = &input.entry {
            all.retain(|t| t.entry.as_ref() == Some(entry) || t.entries.contains(entry));
        }
        if let Some(before) = &input.before {
            let end = all.iter().position(|t| &t.id == before).unwrap_or(0);
            all.truncate(end);
        }
        let start = all.len().saturating_sub(TELLINGS);
        let shown = all.split_off(start);
        let next = (start > 0).then(|| shown.first().map(|t| t.id.clone()));
        let tellings = shown
            .into_iter()
            .map(|t| ResumeTelling {
                at: run.local(t.at),
                with: t.file.clone().or_else(|| {
                    let repo = t.repo.as_deref()?.trim_end_matches('/');
                    repo.rsplit('/').next().map(Into::into)
                }),
                undoable: t.state == ResumeTellingState::Done && !t.changes.is_empty(),
                id: t.id,
                text: t.text,
                state: t.state,
                answer: t.answer,
                entries: t.entries,
            })
            .collect();
        Ok(ResumeTellings {
            tellings,
            next: next.flatten(),
        })
    })
}

fn line(written: &Written, text: Option<&str>) -> ResumeLine {
    ResumeLine {
        id: written.id.clone(),
        text: text
            .or_else(|| written.wordings.first().map(String::as_str))
            .unwrap_or_default()
            .to_string(),
        under: written.under.clone(),
        entry: written.entry.clone(),
        highlight: written.title.clone(),
        editable: true,
        pinned: written.pinned,
    }
}

/// Stretched skills with whether each is struck now.
fn stretched(db: &Db, list: &[ResumeStretched]) -> Result<Vec<ResumeStretched>, AppError> {
    let struck: Vec<String> = db.all::<Strike>()?.into_iter().map(|s| s.id).collect();
    Ok(list
        .iter()
        .map(|s| ResumeStretched {
            struck: struck.contains(&check::norm(&s.name)),
            ..s.clone()
        })
        .collect())
}

/// The stretched skills listed beside a page: those on it, and those struck since it was made.
fn beside(db: &Db, content: &Content) -> Result<Vec<ResumeStretched>, AppError> {
    let mut out = stretched(db, &content.stretched)?;
    for mut skill in stretched(db, &content.struck)? {
        let id = check::norm(&skill.name);
        if out.iter().any(|s| check::norm(&s.name) == id) {
            continue;
        }
        // Allowing it does not write it back onto this page.
        if !skill.struck {
            skill.why = "Allowed again. It may be listed when this is made again.".into();
        }
        out.push(skill);
    }
    Ok(out)
}

pub(crate) fn page(run: &Run, id: &str) -> Result<ResumePage, AppError> {
    run.db(|db| {
        let page = db.get::<Page>(id)?;
        let content = page.content.clone().unwrap_or_default();
        let find = |id: &str| content.lines.iter().find(|l| l.id == id);
        let shown = |id: &str| content.shown.iter().any(|s| s.0 == id);
        let mut sections = Vec::new();
        if let Some(headline) = find(HEADLINE).filter(|l| !l.out) {
            sections.push(ResumePageSection {
                title: "Headline".into(),
                lines: vec![line(headline, None)],
            });
        }
        for part in &content.sections {
            let lines: Vec<ResumeLine> = part
                .blocks
                .iter()
                .flat_map(|g| &g.lines)
                .filter(|id| shown(id))
                .filter_map(|id| Some(line(find(id)?, sheet::wording(&content, id))))
                .collect();
            if !lines.is_empty() {
                sections.push(ResumePageSection {
                    title: part.title.clone(),
                    lines,
                });
            }
        }
        let mut spare: Vec<&Written> = content
            .lines
            .iter()
            // A line of what was used goes and comes with its entry: it is not offered.
            .filter(|l| l.id != HEADLINE && !l.is_tools() && !shown(&l.id))
            .filter(|l| !l.removed && !l.wordings.is_empty())
            .collect();
        spare.sort_by_key(|l| l.rank);
        let change = page.change.as_ref().map(|change| {
            let lines = change
                .edits
                .iter()
                .map(|edit| ResumeChanged {
                    was: edit
                        .line
                        .as_deref()
                        // One that was not on the page is added, not changed.
                        .filter(|id| *id == HEADLINE || shown(id))
                        .and_then(|id| sheet::wording(&content, id))
                        .unwrap_or_default()
                        .to_string(),
                    now: edit.text.clone().unwrap_or_default(),
                })
                .collect();
            ResumeChange {
                asked: change.asked.clone(),
                working: change.working,
                failed: change.failed.clone(),
                note: change.note.clone(),
                lines,
            }
        });
        Ok(ResumePage {
            row: row(run, &page, &Material::read(db)?.print()),
            sections,
            spare: spare.into_iter().map(|l| line(l, None)).collect(),
            wants: content.wants.clone(),
            stretched: beside(db, &content)?,
            remarks: content.remarks.clone(),
            posting: page.posting.clone(),
            change,
        })
    })
}

pub(crate) fn drawing(run: &Run, id: &str) -> Result<ResumeDrawing, AppError> {
    let page = run.db(|db| db.get::<Page>(id))?;
    let mut content = page
        .content
        .ok_or_else(|| AppError::not_found("That resume has not been made."))?;
    if let Some(change) = page.change.filter(|c| !c.working && !c.edits.is_empty()) {
        content = applied(content, &change.edits)?;
    }
    let drawn = sheet::draw(&sheet::sheet(&content)?).map_err(sheet::unfit)?;
    Ok(ResumeDrawing {
        svg: drawn.svg(),
        width: drawn.width(),
        height: drawn.height(),
        boxes: drawn
            .lines()
            .iter()
            .filter(|l| l.page == 0)
            .map(|l| ResumeBox {
                line: l.id.clone(),
                x: l.x,
                y: l.y,
                w: l.w,
                h: l.h,
            })
            .collect(),
    })
}

pub(crate) fn file(run: &Run, id: &str) -> Result<ResumeFile, AppError> {
    let page = run.db(|db| db.get::<Page>(id))?;
    Ok(ResumeFile {
        name: format!("{}.pdf", sheet::title(&page)),
        data: STANDARD.encode(sheet::kept(run, &page)?),
    })
}

pub(crate) fn about(run: &Run) -> Result<ResumeAbout, AppError> {
    let about: About = run.db(Db::about)?;
    Ok(ResumeAbout {
        name: about.name,
        title: about.title,
        place: about.place,
        email: about.email,
        phone: about.phone,
        links: about.links,
    })
}

pub(crate) fn skill_list(run: &Run) -> Result<ResumeSkills, AppError> {
    run.db(|db| {
        let mut all: Vec<ResumeStretched> = Vec::new();
        // Newest first: the latest reason is shown.
        for page in db.all::<Page>()?.into_iter().rev() {
            let listed = page
                .content
                .into_iter()
                .flat_map(|c| c.stretched.into_iter().chain(c.struck));
            for s in listed {
                if !all
                    .iter()
                    .any(|a| check::norm(&a.name) == check::norm(&s.name))
                {
                    all.push(s);
                }
            }
        }
        for s in db.all::<Strike>()? {
            if !all.iter().any(|a| check::norm(&a.name) == s.id) {
                all.push(ResumeStretched {
                    name: s.name,
                    from: s.from,
                    why: s.why,
                    struck: true,
                });
            }
        }
        Ok(ResumeSkills {
            skills: skills(db)?
                .into_iter()
                .map(|(name, highlights, told)| ResumeSkill {
                    name,
                    highlights,
                    told,
                })
                .collect(),
            stretched: stretched(db, &all)?,
        })
    })
}
