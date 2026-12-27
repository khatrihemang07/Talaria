//! What the Sandbox's mail is recorded as, as AI, codes and rules would have read it: invented
//! like the mail itself.

use talaria_core::AppError;

use crate::place::{self, Reading, Source, Step, ThingKey};
use crate::record::{self, Application, Need};
use crate::run::Run;

const DAY: i64 = 24 * 60 * 60;

/// Where the older mails lie, in the order their topics come round.
const OLDER: [(&str, &str); 6] = [
    ("people", "Notes from Thursday"),
    ("shopping/delivered", "Order on its way"),
    ("people", "Saturday plans"),
    ("accounts/notices", "Holiday opening hours"),
    ("banking/payments", "Receipt for 18.50"),
    ("people", "Spare key at number 12"),
];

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

fn thing(kind: &str, key: &str, title: &str, steps: &[(&str, bool)]) -> ThingKey {
    ThingKey {
        kind: kind.into(),
        key: key.into(),
        title: title.into(),
        steps: steps
            .iter()
            .map(|(name, done)| Step {
                name: (*name).into(),
                at: String::new(),
                done: *done,
            })
            .collect(),
    }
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
    // The older ones, by what they say; who wrote each is left to the mail itself.
    for n in 0..56 {
        let (section, headline) = OLDER[n % OLDER.len()];
        let reading = Reading {
            section: Some(section.into()),
            headline: headline.into(),
            ..Reading::default()
        };
        place::place(run, &format!("t-old-{n}"), reading)?;
    }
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
            "t-statement",
            "banking/statements",
            "Lumen Energy",
            "December statement ready",
            "Collected on 4 January",
            "Nothing to do: it is paid automatically.",
        ),
        &plain,
    );
    add(
        read(
            "t-code",
            "accounts/codes",
            "Globex Careers",
            "Sign-in code",
            "Works for ten minutes",
            "A code to sign in.",
        ),
        &|r| {
            r.source = Source::Codes;
            r.facts = facts(&[("Code", "482913")]);
        },
    );
    add(
        read(
            "t-signin",
            "accounts/signins",
            "Northwind Cloud",
            "Was this you?",
            "New sign-in from a desktop",
            "A sign-in from a place not seen before.",
        ),
        &|r| r.need = Some(need("news", "Was this you?", day(1))),
    );
    add(
        read(
            "t-bill",
            "banking/to-pay",
            "Copperleaf Bank",
            "Card bill",
            "Due in five days",
            "The December card bill.",
        ),
        &|r| {
            r.source = Source::Rule;
            r.need = Some(need("money", "Due soon", day(5)));
            r.facts = facts(&[("Amount", "₹18,240"), ("Minimum", "₹912")]);
            r.state = "due".into();
        },
    );
    add(
        read(
            "t-paid",
            "banking/payments",
            "Copperleaf Bank",
            "Payment received",
            "₹2,140 for power",
            "Auto pay settled November's bill.",
        ),
        &|r| r.facts = facts(&[("Amount", "₹2,140")]),
    );
    add(
        read(
            "t-invest",
            "banking/investments",
            "Stonecrop Invest",
            "Monthly investment made",
            "38.214 units added",
            "This month's investment went through.",
        ),
        &|r| r.facts = facts(&[("Amount", "₹5,000")]),
    );
    add(
        read(
            "t-loan",
            "banking/offers",
            "Copperleaf Bank",
            "Loan offer",
            "13.5% a year",
            "A personal loan offer. Nothing to do.",
        ),
        &plain,
    );
    let order = |r: &mut Reading, state: &str, reached: usize| {
        r.state = state.into();
        let steps = ["Ordered", "Shipped", "Delivered"];
        let steps: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(n, s)| (*s, n < reached))
            .collect();
        r.thing = Some(thing("order", "CS-20418", "Headphones", &steps));
    };
    add(
        read(
            "t-order",
            "shopping/arriving",
            "Cobalt Street",
            "Headphones ordered",
            "Expected on Monday",
            "The order is in.",
        ),
        &|r| order(r, "ordered", 1),
    );
    add(
        read(
            "t-shipped",
            "shopping/arriving",
            "Cobalt Street",
            "Headphones arrive tomorrow",
            "Between 10:00 and 14:00",
            "The parcel left the depot.",
        ),
        &|r| order(r, "shipped", 2),
    );
    add(
        read(
            "t-lamp",
            "shopping/arriving",
            "Lantern Lane",
            "Reading lamp delivered",
            "Left with the guard",
            "The brass lamp arrived.",
        ),
        &|r| {
            r.state = "delivered".into();
            let steps = [("Ordered", true), ("Shipped", true), ("Delivered", true)];
            r.thing = Some(thing("order", "LL-77", "Reading lamp", &steps));
        },
    );
    add(
        read(
            "t-sale",
            "shopping/offers",
            "Thistle and Thread",
            "Sale: up to 40% off",
            "Ends in four days",
            "A year-end sale.",
        ),
        &plain,
    );
    add(
        read(
            "t-flight",
            "travel/coming",
            "Skyward Air",
            "Flight to Goa",
            "07:35 departure",
            "Web check-in opens two days before.",
        ),
        &|r| r.day = Some(day(6)),
    );
    let applied = |r: &mut Reading, state: &str, reached: usize| {
        r.state = state.into();
        let steps = ["Applied", "Test", "Interview", "Offer"];
        let steps: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(n, s)| (*s, n < reached))
            .collect();
        r.thing = Some(thing(
            "application",
            "kestrel-backend",
            "Backend Engineer",
            &steps,
        ));
        r.application = Some(Application {
            kind: "application".into(),
            company: "Kestrel Labs".into(),
            title: "Backend Engineer".into(),
            number: "KL-204".into(),
            sentence: String::new(),
        });
    };
    add(
        read(
            "t-applied",
            "jobs/applications",
            "Kestrel Labs",
            "Application received",
            "Backend Engineer",
            "They have your application.",
        ),
        &|r| applied(r, "applied", 1),
    );
    add(
        read(
            "t-test",
            "jobs/applications",
            "Kestrel Labs",
            "Coding test to take",
            "90 minutes, link works two days",
            "A coding test of 90 minutes.",
        ),
        &|r| {
            applied(r, "test", 2);
            r.need = Some(need("job", "Take the test", day(2)));
        },
    );
    add(
        read(
            "t-alerts",
            "jobs/alerts",
            "Workpath",
            "12 new jobs",
            "Backend and platform roles",
            "Openings close to a role you saved.",
        ),
        &plain,
    );
    add(
        read(
            "t-junk",
            "jobs/junk",
            "Career Winner",
            "Fake progress notice",
            "Asks for a fee",
            "Says an application advanced. None was made.",
        ),
        &plain,
    );
    add(
        read(
            "t-forum",
            "social",
            "Riverside Forum",
            "Two replies to your post",
            "About the spring planting",
            "Replies from two neighbours.",
        ),
        &plain,
    );
    add(
        Read {
            section: None,
            ..read(
                "t-unsure",
                "",
                "Quill and Co",
                "A note about your account",
                "Not clear what it is about",
                "A short note with little in it.",
            )
        },
        &plain,
    );
    all
}
