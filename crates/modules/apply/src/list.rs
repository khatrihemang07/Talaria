//! The list: rows, stages, the week, groups, sorting, column filters and what a pasted line is.
//! All of it is worked out from the jobs as they are read, never from their events, so that a
//! thousand of them list at once.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use talaria_core::AppError;

use crate::heard;
use crate::line::{self, Lines};
use crate::posting;
use crate::profile;
use crate::resumes;
use crate::run::{Memory, Run, missing};
use crate::store::{self, Job};
use crate::types::{
    ApplyCheckInput, ApplyChecked, ApplyChoice, ApplyChoices, ApplyChoicesInput, ApplyColumn,
    ApplyColumnFilter, ApplyDay, ApplyGroup, ApplyGroupBy, ApplyHeard, ApplyLine, ApplyLineKind,
    ApplyList, ApplyListInput, ApplyMissing, ApplyNow, ApplyRow, ApplyScope, ApplySort, ApplyStage,
    ApplyStages, ApplyState, ApplyStop, ApplyWeek,
};
use crate::views::IMPORT;

const PAGE: usize = 50;

/// What rows need beyond their own job: the queue's places and the running job's words.
pub(crate) fn lines(
    db: &rusqlite::Connection,
    memory: &Memory,
    jobs: &[Job],
) -> rusqlite::Result<Lines> {
    let paused = store::meta(db, "paused")?.is_some();
    let words = memory
        .running
        .as_ref()
        .map(|(id, _)| *id)
        .zip(memory.live.words.clone());
    Ok(Lines {
        elapsed: memory.live.elapsed(),
        mail: memory.mail_ready.then_some(memory.round).flatten(),
        ..Lines::of(jobs, paused, words)
    })
}

/// How long the running attempt has taken.
pub(crate) fn running_for(job: &Job, lines: &Lines) -> u32 {
    lines
        .elapsed
        .filter(|(id, _)| *id == job.id && job.state == ApplyState::Running)
        .map_or(0, |(_, passed)| u32::try_from(passed).unwrap_or(u32::MAX))
}

pub(crate) fn row(run: &Run, job: &Job, lines: &Lines) -> ApplyRow {
    let seconds = job.sum.seconds.saturating_add(running_for(job, lines));
    // Said only while replies are followed: nothing tells of one otherwise.
    let silent = heard::follows(&run.ctx)
        .then(|| heard::silent(job, lines.mail, || run.now()))
        .flatten();
    let line = heard::line(run, job)
        .or_else(|| silent.map(|days| format!("No reply in {days} days")))
        .unwrap_or_else(|| line::of(job, lines));
    ApplyRow {
        id: job.key(),
        title: job.title.clone(),
        company: job.company.clone(),
        place: job.place.clone(),
        site: posting::site(&job.link),
        state: job.state,
        stop: job.stop,
        waits: job.waits(),
        stage: job.stage(),
        group: String::new(),
        line,
        number: job
            .number
            .clone()
            .or_else(|| Some(posting::tail(&job.link)))
            .filter(|n| n.chars().any(|c| c.is_ascii_digit()))
            .unwrap_or_default(),
        tail: posting::tail(&job.link),
        added: run.local(job.added),
        at: run.local(job.at),
        applied: job.applied.map(|at| run.local(at)),
        again: job.again,
        review: job.review,
        tailor: job.tailor,
        resume: job.resume.clone(),
        pay: job.pay.clone(),
        experience: job.experience.clone(),
        fit: job.fit,
        attempts: job.sum.attempts,
        seconds: (seconds > 0).then_some(seconds),
        usd: job.sum.usd,
        heard: job.replies.heard,
        quiet: silent.is_some(),
        probable: job.replies.probable.is_some(),
    }
}

/// The days from 1970 of a date written `2026-12-26` (Howard Hinnant's way).
pub(crate) fn days(date: &str) -> Option<i64> {
    let mut parts = date.get(..10)?.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let day = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some(era * 146_097 + day - 719_468)
}

fn date(days: i64) -> String {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}

/// The Monday of the week a date is in; 1970-01-01 was a Thursday.
fn monday(day: i64) -> i64 {
    day - (day + 3).rem_euclid(7)
}

/// The day part of a moment.
fn day_of(moment: &str) -> &str {
    moment.get(..10).unwrap_or(moment)
}

pub(crate) fn applied_this_week(run: &Run, jobs: &[Job]) -> u32 {
    let today = days(&run.local(run.now())).unwrap_or_default();
    let from = date(monday(today));
    count(jobs.iter().filter(|j| {
        j.applied
            .is_some_and(|at| day_of(&run.local(at)) >= from.as_str())
    }))
}

pub(crate) fn count<T>(all: impl Iterator<Item = T>) -> u32 {
    u32::try_from(all.count()).unwrap_or(u32::MAX)
}

/// How many different questions are open: one meaning for one profile, company or job is one.
fn questions(jobs: &[Job]) -> u32 {
    let mut seen = HashSet::new();
    for job in jobs {
        if job.stop != Some(ApplyStop::Questions) || job.state != ApplyState::Stopped {
            continue;
        }
        for question in &job.sum.open {
            let key = profile::key(question, &job.company);
            seen.insert(match profile::scope(question, &job.company) {
                ApplyScope::Profile => (0, String::new(), key),
                ApplyScope::Company => (1, job.company_key(), key),
                ApplyScope::Job => (2, job.id.to_string(), key),
            });
        }
    }
    count(seen.into_iter())
}

/// The name an enum crosses the API with.
fn name(value: impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// A job and the row it makes.
struct Item<'a> {
    job: &'a Job,
    row: ApplyRow,
}

/// What a column's filter offers for this row: its key, not the interface's words.
fn value(column: ApplyColumn, row: &ApplyRow) -> String {
    use ApplyColumn as C;
    match column {
        C::Job => row.company.clone(),
        // Ready because the user stopped it is told from one not started.
        C::State if row.again => "stopped_by_you".into(),
        C::State => row
            .stop
            .map(name)
            // An offer asks for an answer: it is counted with what asks.
            .or_else(|| match row.heard? {
                ApplyHeard::Offer => Some(name(ApplyHeard::Asks)),
                heard => Some(name(heard)),
            })
            .unwrap_or_else(|| name(row.state)),
        C::Place => row.place.clone(),
        C::Pay => row.pay.clone().unwrap_or_default(),
        C::Experience => row.experience.clone().unwrap_or_default(),
        C::Fit => row
            .fit
            .map_or_else(String::new, |f| format!("{}/{}", f.met, f.of)),
        C::Attempts => row.attempts.to_string(),
        C::Site => row.site.clone(),
        C::Time => match row.seconds {
            None => "none",
            Some(s) if s < 60 => "under_1",
            Some(s) if s < 180 => "1_to_3",
            Some(_) => "over_3",
        }
        .into(),
        C::Cost => match row.usd {
            None => "none",
            Some(usd) if usd < 0.10 => "under_10",
            Some(usd) if usd <= 0.30 => "10_to_30",
            Some(_) => "over_30",
        }
        .into(),
        C::Line | C::Added | C::Updated | C::Applied => String::new(),
    }
}

fn passes(filter: &ApplyColumnFilter, row: &ApplyRow) -> bool {
    use ApplyColumn as C;
    let dated = |moment: Option<&str>| {
        if filter.from.is_none() && filter.to.is_none() {
            return true;
        }
        moment.map(day_of).is_some_and(|day| {
            filter.from.as_deref().is_none_or(|from| day >= from)
                && filter.to.as_deref().is_none_or(|to| day <= to)
        })
    };
    match filter.column {
        C::Added => dated(Some(&row.added)),
        C::Updated => dated(Some(&row.at)),
        C::Applied => dated(row.applied.as_deref()),
        C::Line => filter.text.as_deref().is_none_or(|text| {
            row.line
                .to_lowercase()
                .contains(&text.trim().to_lowercase())
        }),
        column => filter.values.is_empty() || filter.values.contains(&value(column, row)),
    }
}

/// The day a row counts for: when it was applied on the Applied stage, else when it changed.
fn counts_on(row: &ApplyRow, stage: Option<ApplyStage>) -> &str {
    let applied = (stage == Some(ApplyStage::Applied))
        .then_some(row.applied.as_deref())
        .flatten();
    day_of(applied.unwrap_or(&row.at))
}

/// Whether a row passes the stage, the search and the column filters, but the one `skip`ped.
fn matches(input: &ApplyListInput, row: &ApplyRow, skip: Option<ApplyColumn>) -> bool {
    if input.stage.is_some_and(|stage| stage != row.stage) {
        return false;
    }
    if let Some(search) = &input.search {
        let fields = [
            &row.title,
            &row.company,
            &row.place,
            &row.site,
            &row.number,
            &row.tail,
        ];
        let held = fields.map(|s| s.to_lowercase()).join(" ");
        if !search
            .to_lowercase()
            .split_whitespace()
            .all(|word| held.contains(word))
        {
            return false;
        }
    }
    input
        .filters
        .iter()
        .filter(|f| Some(f.column) != skip)
        .all(|f| passes(f, row))
}

fn on_day(input: &ApplyListInput, row: &ApplyRow) -> bool {
    input
        .day
        .as_deref()
        .is_none_or(|day| counts_on(row, input.stage) == day)
}

/// Where a stage stands in the list.
fn rank(stage: ApplyStage) -> u8 {
    match stage {
        ApplyStage::NeedsYou => 0,
        ApplyStage::Ready => 1,
        ApplyStage::Queued => 2,
        ApplyStage::Applied => 3,
        ApplyStage::Over => 4,
    }
}

/// A stage's own order: the oldest wait first, the queue and Ready as the user left them, the
/// rest newest first.
fn own(a: &Job, b: &Job) -> Ordering {
    let key = |j: &Job| match j.stage() {
        ApplyStage::NeedsYou => (0, 0, j.at, j.id),
        ApplyStage::Ready => (0, 0, j.rank(), j.id),
        ApplyStage::Queued if j.state == ApplyState::Running => (0, 0, 0, j.id),
        ApplyStage::Queued => (1, j.faults, j.rank(), j.id),
        ApplyStage::Applied => (0, 0, -j.applied.unwrap_or(j.at), -j.id),
        ApplyStage::Over => (0, 0, -j.at, -j.id),
    };
    rank(a.stage())
        .cmp(&rank(b.stage()))
        .then_with(|| key(a).cmp(&key(b)))
}

enum Key {
    Text(String),
    Number(f64),
}

/// The first number in a text, such as 12 of "12 to 18 LPA".
fn number_in(text: &str) -> Option<f64> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .find(|part| part.chars().any(|c| c.is_ascii_digit()))
        .and_then(|part| part.replace(',', "").trim_matches('.').parse().ok())
}

/// What a column sorts a job by; none for what is not known, which goes last either way.
fn key(column: ApplyColumn, item: &Item) -> Option<Key> {
    use ApplyColumn as C;
    let (job, row) = (item.job, &item.row);
    let text = |s: &str| (!s.is_empty()).then(|| Key::Text(s.to_lowercase()));
    #[allow(clippy::cast_precision_loss)]
    let moment = |at: i64| Some(Key::Number(at as f64));
    match column {
        C::Job if row.company.is_empty() && row.title.is_empty() => {
            text(&format!("{} {}", row.site, row.tail))
        }
        C::Job => text(&format!("{} {}", row.company, row.title)),
        C::State => text(&format!("{}{}", rank(row.stage), value(C::State, row))),
        C::Line => text(&row.line),
        C::Added => moment(job.added),
        C::Updated => moment(job.at),
        C::Applied => job.applied.and_then(moment),
        C::Place => text(&row.place),
        C::Pay => row.pay.as_deref().and_then(number_in).map(Key::Number),
        C::Experience => row
            .experience
            .as_deref()
            .and_then(number_in)
            .map(Key::Number),
        C::Fit => row
            .fit
            .filter(|f| f.of > 0)
            .map(|f| Key::Number(f64::from(f.met) / f64::from(f.of))),
        C::Attempts => Some(Key::Number(f64::from(row.attempts))),
        C::Site => text(&row.site),
        C::Time => row.seconds.map(|s| Key::Number(f64::from(s))),
        C::Cost => row.usd.map(Key::Number),
    }
}

fn by_column(sort: ApplySort, a: &Item, b: &Item) -> Ordering {
    let newest = || {
        b.job
            .at
            .cmp(&a.job.at)
            .then_with(|| b.job.id.cmp(&a.job.id))
    };
    match (key(sort.by, a), key(sort.by, b)) {
        (Some(x), Some(y)) => {
            let order = match (x, y) {
                (Key::Text(x), Key::Text(y)) => x.cmp(&y),
                (Key::Number(x), Key::Number(y)) => x.total_cmp(&y),
                _ => Ordering::Equal,
            };
            let order = if sort.down { order.reverse() } else { order };
            order.then_with(newest)
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => newest(),
    }
}

/// Puts the items in the order shown, each with the group it stands in.
fn arrange(input: &ApplyListInput, items: &mut [Item]) {
    for item in items.iter_mut() {
        item.row.group = match input.group {
            ApplyGroupBy::Stage => name(item.row.stage),
            ApplyGroupBy::Date => counts_on(&item.row, input.stage).to_string(),
            ApplyGroupBy::None => String::new(),
        };
    }
    items.sort_by(|a, b| {
        let groups = match input.group {
            ApplyGroupBy::Stage => rank(a.row.stage).cmp(&rank(b.row.stage)),
            ApplyGroupBy::Date => b.row.group.cmp(&a.row.group),
            ApplyGroupBy::None => Ordering::Equal,
        };
        groups.then_with(|| match input.sort {
            Some(sort) => by_column(sort, a, b),
            None if input.group == ApplyGroupBy::Stage => own(a.job, b.job),
            None => b
                .job
                .at
                .cmp(&a.job.at)
                .then_with(|| b.job.id.cmp(&a.job.id)),
        })
    });
}

fn week(input: &ApplyListInput, today: i64, items: &[Item]) -> ApplyWeek {
    let from = monday(input.week.as_deref().and_then(days).unwrap_or(today));
    let dates: Vec<String> = (from..from + 7).map(date).collect();
    let mut counts: HashMap<&str, u32> = HashMap::new();
    // From a week that is over, one can always go forward again.
    let (mut earlier, mut later) = (false, from < monday(today));
    for item in items.iter().filter(|i| matches(input, &i.row, None)) {
        let on = counts_on(&item.row, input.stage);
        *counts.entry(on).or_insert(0) += 1;
        earlier |= on < dates[0].as_str();
        later |= on > dates[6].as_str();
    }
    ApplyWeek {
        days: dates
            .iter()
            .map(|d| ApplyDay {
                date: d.clone(),
                count: counts.get(d.as_str()).copied().unwrap_or(0),
            })
            .collect(),
        earlier,
        later,
    }
}

fn items<'a>(run: &Run, jobs: &'a [Job], lines: &Lines) -> Vec<Item<'a>> {
    jobs.iter()
        .map(|job| Item {
            job,
            row: row(run, job, lines),
        })
        .collect()
}

fn held(missing: ApplyMissing) -> &'static str {
    match missing {
        ApplyMissing::Profile => "Add your profile first.",
        ApplyMissing::Resume => "Add a resume first.",
        ApplyMissing::Import => "Check the imported profile first.",
        ApplyMissing::Browser => "ego-browser is not set up on this Mac.",
        ApplyMissing::Ai => "Claude is not set up as an AI connection.",
    }
}

pub(crate) fn list(run: &Run, input: &ApplyListInput) -> Result<ApplyList, AppError> {
    let importing = run.ctx.data_dir().join(IMPORT).exists();
    let start: usize = input
        .before
        .as_deref()
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let today = days(&run.local(run.now())).unwrap_or_default();
    let linked = resumes::allowed(&run.ctx);
    let mut look = false;
    let list = run.with(|db, memory| {
        // Just turned on: the queue looks whether Resume can.
        look = linked && memory.resume_ready.is_none();
        let tailoring = linked && memory.resume_ready == Some(true);
        let jobs = store::jobs(db)?;
        let lines = lines(db, memory, &jobs)?;
        let mut lacking = missing(db, memory, linked)?;
        let waiting = jobs.iter().any(|j| j.state == ApplyState::Queued);
        let held = (!lines.paused && waiting)
            .then(|| {
                let lack = lacking.first().copied().map(|l| held(l).to_string());
                lack.or_else(|| memory.hold.as_ref().map(|h| h.reason.clone()))
            })
            .flatten();
        if importing {
            lacking.push(ApplyMissing::Import);
        }
        let mut stages = ApplyStages::default();
        for job in &jobs {
            stages.startable += u32::from(
                job.state == ApplyState::Ready && !job.again && job.applied.is_none(),
            );
            *match job.stage() {
                ApplyStage::Ready => &mut stages.ready,
                ApplyStage::Queued => &mut stages.queued,
                ApplyStage::NeedsYou => &mut stages.needs_you,
                ApplyStage::Applied => &mut stages.applied,
                ApplyStage::Over => &mut stages.over,
            } += 1;
        }
        let now = jobs
            .iter()
            .find(|j| j.state == ApplyState::Running)
            .map(|job| ApplyNow {
                id: job.key(),
                title: job.title.clone(),
                company: job.company.clone(),
                site: posting::site(&job.link),
                seconds: running_for(job, &lines),
                line: line::of(job, &lines),
            });
        let mut items = items(run, &jobs, &lines);
        let week = week(input, today, &items);
        items.retain(|i| matches(input, &i.row, None) && on_day(input, &i.row));
        arrange(input, &mut items);
        let matched = count(items.iter());
        let mut groups: Vec<ApplyGroup> = Vec::new();
        for item in &items {
            match groups.last_mut() {
                Some(group) if group.id == item.row.group => group.count += 1,
                _ => groups.push(ApplyGroup {
                    id: item.row.group.clone(),
                    count: 1,
                }),
            }
        }
        items.retain(|i| !input.folded.contains(&i.row.group));
        let next = (items.len() > start + PAGE).then(|| (start + PAGE).to_string());
        Ok(ApplyList {
            today: date(today),
            stages,
            week,
            now,
            applied_this_week: applied_this_week(run, &jobs),
            questions: questions(&jobs),
            paused: lines.paused,
            held,
            missing: lacking,
            tailoring,
            matched,
            groups,
            rows: items
                .into_iter()
                .skip(start)
                .take(PAGE)
                .map(|i| i.row)
                .collect(),
            next,
        })
    })?;
    if look {
        run.ring();
    }
    Ok(list)
}

pub(crate) fn choices(run: &Run, input: &ApplyChoicesInput) -> Result<ApplyChoices, AppError> {
    let ApplyChoicesInput { column, list } = input;
    let column = *column;
    run.with(|db, memory| {
        let jobs = store::jobs(db)?;
        let lines = lines(db, memory, &jobs)?;
        let mut counts: HashMap<String, u32> = HashMap::new();
        // Dates and the line are typed, not chosen.
        let chosen = !matches!(
            column,
            ApplyColumn::Line | ApplyColumn::Added | ApplyColumn::Updated | ApplyColumn::Applied
        );
        for item in items(run, &jobs, &lines) {
            if chosen && matches(list, &item.row, Some(column)) && on_day(list, &item.row) {
                *counts.entry(value(column, &item.row)).or_insert(0) += 1;
            }
        }
        let mut choices: Vec<ApplyChoice> = counts
            .into_iter()
            .map(|(value, count)| ApplyChoice { value, count })
            .collect();
        choices.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.value.cmp(&b.value)));
        Ok(ApplyChoices { choices })
    })
}

/// The job already here at this address. Only the very same address counts: nothing is read. A
/// removed one that was, or may have been, sent still counts.
pub(crate) fn here<'a>(jobs: &'a [Job], address: &str) -> Option<&'a Job> {
    jobs.iter().find(|job| {
        (job.address == address || posting::address(&job.link) == address)
            && (!job.removed || job.applied.is_some() || job.sum.click.is_some())
    })
}

pub(crate) fn check(run: &Run, input: &ApplyCheckInput) -> Result<ApplyChecked, AppError> {
    run.with(|db, memory| {
        let all = store::all_jobs(db)?;
        let shown: Vec<Job> = all.iter().filter(|j| !j.removed).cloned().collect();
        let rows = lines(db, memory, &shown)?;
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for text in input.text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let links = posting::links(text);
            if links.is_empty() {
                found.push(ApplyLine {
                    text: text.into(),
                    kind: ApplyLineKind::NotALink,
                    job: None,
                });
            }
            for link in links {
                let address = posting::address(&link);
                let old = here(&all, &address);
                let kind = if old.is_some() {
                    ApplyLineKind::Here
                } else if seen.contains(&address) {
                    ApplyLineKind::Twice
                } else {
                    ApplyLineKind::New
                };
                seen.insert(address);
                found.push(ApplyLine {
                    text: link,
                    kind,
                    job: old.filter(|j| !j.removed).map(|j| row(run, j, &rows)),
                });
            }
        }
        Ok(ApplyChecked { lines: found })
    })
}
