//! What a row says happened: the specific thing about that job, from what is kept on the job
//! itself and on the jobs around it. A stock sentence only where nothing more is known.

use std::collections::HashMap;

use crate::posting;
use crate::run::why;
use crate::store::Job;
use crate::types::{ApplyState, ApplyStop};

/// The most of a question or a quoted sentence a line holds.
const QUOTE: usize = 160;

/// What a line needs to know beyond its own job.
#[derive(Default)]
pub(crate) struct Lines {
    /// Each queued job's place, from 1.
    pub queue: HashMap<i64, usize>,
    /// The median time of an attempt, in seconds.
    pub median: Option<u32>,
    pub paused: bool,
    /// When Mail was last asked for all it has and answered, while it can still give.
    pub mail: Option<i64>,
    /// How many jobs wait to be picked at each company.
    pub rivals: HashMap<String, usize>,
    /// The running job and the agent's latest sentence.
    pub words: Option<(i64, String)>,
    /// The running job and how long its attempt has taken.
    pub elapsed: Option<(i64, i64)>,
}

/// The order in which the queued are run: one whose turn failed lets the others go first.
pub(crate) fn turn(job: &Job) -> (u32, i64, i64) {
    (job.faults, job.rank(), job.id)
}

impl Lines {
    pub fn of(jobs: &[Job], paused: bool, words: Option<(i64, String)>) -> Self {
        let mut queued: Vec<&Job> = jobs
            .iter()
            .filter(|j| j.state == ApplyState::Queued)
            .collect();
        queued.sort_by_key(|j| turn(j));
        let mut times: Vec<u32> = jobs
            .iter()
            .filter(|j| j.sum.seconds > 0 && j.sum.attempts > 0)
            .map(|j| j.sum.seconds / j.sum.attempts)
            .collect();
        times.sort_unstable();
        let mut rivals = HashMap::new();
        for job in jobs.iter().filter(|j| picks(j)) {
            *rivals.entry(job.company_key()).or_insert(0) += 1;
        }
        Self {
            queue: queued
                .iter()
                .enumerate()
                .map(|(n, j)| (j.id, n + 1))
                .collect(),
            median: times.get(times.len() / 2).copied(),
            paused,
            mail: None,
            rivals,
            words,
            elapsed: None,
        }
    }
}

fn picks(job: &Job) -> bool {
    job.state == ApplyState::Stopped && job.stop == Some(ApplyStop::Pick)
}

/// A button's name as a person would write it: spaces tidied, without the note that it opens a
/// new tab, and not all in capitals.
pub(crate) fn button(label: &str) -> String {
    let mut name = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = name.to_ascii_lowercase();
    if let Some(at) = lower.find("opens in").or_else(|| lower.find("opens a new"))
        && ["new tab", "new window"]
            .iter()
            .any(|n| lower[at..].contains(n))
    {
        name.truncate(at);
        name = name
            .trim_end_matches([' ', '(', '[', ',', '-', '–', '|'])
            .to_string();
    }
    let shouts = !name.chars().any(char::is_lowercase)
        && name.chars().filter(|c| c.is_alphabetic()).count() > 2;
    if shouts {
        let mut letters = name.chars();
        name = letters.next().map_or_else(String::new, |first| {
            format!("{first}{}", letters.as_str().to_lowercase())
        });
    }
    name
}

fn quoted(text: &str) -> String {
    let text = text.trim().trim_end_matches('.');
    let short: String = text.chars().take(QUOTE).collect();
    let more = if short.len() < text.len() { "..." } else { "" };
    format!("“{short}{more}”")
}

fn ordinal(n: usize) -> String {
    let end = match (n % 10, n % 100) {
        (1, rest) if rest != 11 => "st",
        (2, rest) if rest != 12 => "nd",
        (3, rest) if rest != 13 => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

fn ready(job: &Job) -> String {
    if job.again {
        return match &job.sum.page {
            _ if job.sum.attempts == 0 => "You stopped it before it started".into(),
            Some(page) => format!("You stopped it at “{page}”. Nothing was sent"),
            None => "You stopped it before the form. Nothing was sent".into(),
        };
    }
    let mut line = String::from("Not started");
    if job.review {
        line.push_str(", you see it before it is sent");
    }
    if job.tailor {
        line.push_str(", with a resume made for it");
    }
    line
}

fn queued(job: &Job, lines: &Lines) -> String {
    let mut place = lines.queue.get(&job.id).map_or_else(
        || "In line".to_string(),
        |n| format!("{} in line", ordinal(*n)),
    );
    if lines.paused {
        place.push_str(", the queue is paused");
    } else if let (Some(n), Some(median)) = (lines.queue.get(&job.id), lines.median) {
        let minutes = (u64::from(median) * *n as u64).div_ceil(60).max(1);
        place = format!("{place}, about {minutes} min");
    }
    match job.before.last() {
        Some(before) if job.fresh => format!("{place}. Last time: {before}"),
        _ if job.approved => format!("To be sent as you saw it. {place}"),
        _ => place,
    }
}

fn running(job: &Job, lines: &Lines) -> String {
    match &lines.words {
        Some((id, words)) if *id == job.id => words.clone(),
        _ => job.sum.step.clone().unwrap_or_else(|| {
            if job.read {
                "Filling the form".into()
            } else {
                "Reading the posting".into()
            }
        }),
    }
}

fn stopped(job: &Job, stop: ApplyStop, lines: &Lines) -> String {
    use ApplyStop as S;
    if !job.why.is_empty() {
        return job.why.clone();
    }
    let sum = &job.sum;
    let stock = || why(stop).to_string();
    match stop {
        S::Questions => match sum.open.as_slice() {
            [] => stock(),
            [one] => quoted(one),
            // The count first: a table cuts a long line at its end.
            [first, ..] => format!("{} questions: {}", sum.open.len(), quoted(first)),
        },
        S::Review => match sum.answered {
            0 => "Filled, waiting for you to look".into(),
            1 => "Filled with 1 answer, waiting for you to look".into(),
            n => format!("Filled with {n} answers, waiting for you to look"),
        },
        S::Captcha => match &sum.page {
            Some(page) => format!("A check only you can do, at “{page}”"),
            None => stock(),
        },
        S::Unclear => match (sum.click.as_deref(), &sum.trouble) {
            // The desk's own word for a click the session only reported.
            (Some("unclear") | None, Some(trouble)) => {
                format!("{trouble}. It may have been sent")
            }
            (Some("unclear") | None, None) => "It may have been sent, and no page says".into(),
            (Some(label), Some(trouble)) => format!("Pressed “{}”, then: {trouble}", button(label)),
            (Some(label), None) => format!("Pressed “{}”, and no page confirms it", button(label)),
        },
        S::Stuck => sum
            .page
            .as_ref()
            .map_or_else(stock, |page| format!("Stuck at “{page}”")),
        S::Trouble => sum.trouble.clone().unwrap_or_else(stock),
        S::Pick => match lines.rivals.get(&job.company_key()) {
            Some(n) if *n > 1 => format!("One of {n} jobs waiting at {}", job.company),
            _ => stock(),
        },
        // The rule about a place is in our own words, the others in the posting's.
        S::NotEligible => match &job.rule {
            Some(rule) if job.rule_ours => rule.clone(),
            Some(rule) => match &job.limit {
                Some(limit) => format!("{}, {limit}", quoted(rule)),
                None => quoted(rule),
            },
            None => stock(),
        },
        S::CompanyLimit if !job.company.is_empty() => {
            format!("{} takes no more applications for now", job.company)
        }
        S::AlreadyApplied if !job.company.is_empty() => {
            format!("{} says you applied before", job.company)
        }
        S::Closed => format!("The posting on {} is closed", posting::site(&job.link)),
        S::NoWay => format!("No way to apply was found on {}", posting::site(&job.link)),
        S::Code | S::CompanyLimit | S::AlreadyApplied | S::NotApplying => stock(),
    }
}

/// The line of a job as it stands. One that was sent and is not applied now, as while a second
/// application is made or after it stopped, says so first.
pub(crate) fn of(job: &Job, lines: &Lines) -> String {
    let line = as_it_stands(job, lines);
    let again = job.applied.is_some()
        && matches!(
            job.state,
            ApplyState::Ready | ApplyState::Queued | ApplyState::Stopped
        );
    if again {
        format!("Sent before. {line}")
    } else {
        line
    }
}

fn as_it_stands(job: &Job, lines: &Lines) -> String {
    match job.state {
        ApplyState::Ready => ready(job),
        ApplyState::Queued => queued(job, lines),
        ApplyState::Running => running(job, lines),
        ApplyState::Applied => job
            .confirmation
            .as_deref()
            .map_or_else(|| "You marked it applied".into(), quoted),
        ApplyState::Stopped => job
            .stop
            .map(|stop| stopped(job, stop, lines))
            .unwrap_or_default(),
    }
}

/// How an attempt that leaves the job like this ended. `hold` is why the queue now waits.
pub(crate) fn ended(job: &Job, hold: Option<&str>) -> String {
    if job.removed {
        return "You removed it".into();
    }
    match job.state {
        // Back in the queue: what sent it there, not its place.
        ApplyState::Queued | ApplyState::Running => hold
            .map(String::from)
            .or_else(|| job.before.last().cloned())
            .unwrap_or_else(|| "Put back in the queue".into()),
        _ => of(job, &Lines::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_named_as_a_person_would_write_it() {
        for (label, said) in [
            ("APPLY  (OPENS IN A NEW TAB)", "Apply"),
            ("Apply now (opens in new window)", "Apply now"),
            ("  Submit\n application ", "Submit application"),
            ("SAVE AND CONTINUE", "Save and continue"),
            ("Continue, opens in a new tab", "Continue"),
            ("OK", "OK"),
            ("Apply (2 open roles)", "Apply (2 open roles)"),
        ] {
            assert_eq!(button(label), said, "{label}");
        }
    }
}
