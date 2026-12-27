//! What the Sandbox's mail is recorded as, as AI, codes and rules would have read it: invented
//! like the mail itself.

use talaria_core::AppError;

use super::{icons, samples};
use crate::place::{self, Reading};
use crate::record::{self, Need};
use crate::run::Run;

const DAY: i64 = 24 * 60 * 60;

struct Read<'a> {
    thread: &'a str,
    section: Option<&'a str>,
    who: &'a str,
    headline: &'a str,
    detail: &'a str,
    summary: &'a str,
}

impl Read<'_> {
    fn reading(&self) -> Reading {
        Reading {
            section: self.section.map(Into::into),
            who: self.who.into(),
            headline: self.headline.into(),
            detail: self.detail.into(),
            summary: self.summary.into(),
            ..Reading::default()
        }
    }
}

fn read<'a>(
    thread: &'a str,
    section: &'a str,
    who: &'a str,
    headline: &'a str,
    detail: &'a str,
    summary: &'a str,
) -> Read<'a> {
    Read {
        thread,
        section: Some(section),
        who,
        headline,
        detail,
        summary,
    }
}

fn need(why: &str, say: &str, by: String) -> Need {
    Need {
        why: why.into(),
        say: say.into(),
        by: Some(by),
    }
}

fn facts(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(l, v)| ((*l).into(), (*v).into()))
        .collect()
}

/// Records the invented mail and turns sorting on, so that the Sandbox shows it.
pub(crate) fn place_all(run: &Run) -> Result<(), AppError> {
    let day = |from_now: i64| {
        let at = run.local(run.now() + from_now * DAY);
        at.get(..10).unwrap_or_default().to_string()
    };
    for (thread, reading) in readings(&day) {
        place::place(run, thread, reading)?;
    }
    for fixture in samples::fixtures() {
        let Some(value) = fixture.record else {
            continue;
        };
        // A record that does not read is left out, and the tests find the conversation unsure.
        if let Ok(reading) = serde_json::from_value::<Reading>(value) {
            place::place(run, &fixture.thread, reading)?;
        }
    }
    let now = run.now();
    let address = run.known_address().unwrap_or_default().to_lowercase();
    run.db(|db| {
        for (domain, picture) in icons::ICONS {
            if let Some(domain) = crate::icons::registrable(domain) {
                db.execute(
                    "INSERT OR REPLACE INTO icon VALUES (?1, ?2, ?3)",
                    rusqlite::params![domain, picture, now],
                )?;
            }
        }
        // Reading was let start long ago.
        record::set_flag(db, &address, crate::read::STARTED, Some("yes"))?;
        // One sender the user keeps from AI.
        crate::undo::quiet(db, &address, "frontdesk@willowclinic.example", true)
    })?;
    let address = run.known_address().unwrap_or_default().to_lowercase();
    run.db(|db| record::set_flag(db, &address, "sorting", Some("on")))
}

#[allow(clippy::too_many_lines)] // One fixture after another.
fn readings(day: &dyn Fn(i64) -> String) -> Vec<(&'static str, Reading)> {
    let mut all = Vec::new();
    let mut add = |read: Read<'static>, more: &dyn Fn(&mut Reading)| {
        let mut reading = read.reading();
        more(&mut reading);
        all.push((read.thread, reading));
    };
    let plain = |_: &mut Reading| {};

    add(
        read(
            "t-interview",
            "jobs/to-do",
            "Priya Raman",
            "Pick an interview time",
            "Tuesday at 14:00 or 16:30",
            "Two times on Tuesday for a call of 45 minutes. Say which one works.",
        ),
        &|r| {
            r.need = Some(need("job", "Choose a time", day(1)));
            r.facts = facts(&[("Length", "45 minutes"), ("With", "Priya and Daniel")]);
        },
    );
    add(
        read(
            "t-contract",
            "people",
            "Jonas Weld",
            "Confirm the start date",
            "Contract, second pass",
            "Notice is four weeks on both sides. Only the start date is open.",
        ),
        &|r| r.need = Some(need("person", "Confirm by Wednesday", day(3))),
    );
    add(
        read(
            "t-table",
            "reading",
            "The Weekend Table",
            "Four slow recipes",
            "Beans, sage and a long afternoon",
            "Recipes for the quiet days.",
        ),
        &plain,
    );
    add(
        read(
            "t-night",
            "reading",
            "Night Sky Letter",
            "January's night sky",
            "Three stars in a row",
            "What to look for in the first week.",
        ),
        &plain,
    );
    add(
        read(
            "t-dentist",
            "accounts/notices",
            "Harbour Dental",
            "Dentist on 12 January",
            "08:40, arrive early",
            "A check-up. Bring your list of medicines.",
        ),
        &plain,
    );
    add(
        read(
            "t-photos",
            "people",
            "Aiko Mori",
            "Photos from the ridge",
            "A longer walk in spring?",
            "Photos of the walk, and a question about spring.",
        ),
        &plain,
    );
    add(
        read(
            "t-desk",
            "people",
            "Tomas Lind",
            "A desk to collect",
            "Any evening after the holidays",
            "Tomas says the desk is yours if you collect it.",
        ),
        &plain,
    );
    all
}
