//! Invented AI use over the forty days up to the sample day, so that Settings, AI, Usage has
//! something to show.

use talaria_core::SampleUse;

use crate::{NOW, local};

const DAYS: i64 = 40;

/// A connection's id, name and service.
type Over = (&'static str, &'static str, &'static str);

const CLAUDE: Over = ("sample-claude", "Claude", "claude");
const CODEX: Over = ("sample-codex", "Codex", "codex");
const CMD: Over = ("sample-cmd", "Command Code", "command_code");
const HOME: Over = ("sample-home", "Home server", "endpoint");

/// Something done with AI every so many days.
struct Habit {
    every: i64,
    from: i64,
    hour: &'static str,
    module: Option<&'static str>,
    purpose: &'static str,
    over: Over,
    model: &'static str,
    /// Read at the full price, from a cache, into a cache; written; of that, thinking.
    tokens: [u64; 5],
    /// Dollars, and whether Talaria worked them out. None is a model with no price.
    usd: Option<(f64, bool)>,
}

#[allow(clippy::too_many_arguments)] // A row of the table below.
const fn habit(
    (every, from, hour): (i64, i64, &'static str),
    (module, purpose): (&'static str, &'static str),
    over: Over,
    model: &'static str,
    tokens: [u64; 5],
    usd: Option<(f64, bool)>,
) -> Habit {
    Habit {
        every,
        from,
        hour,
        module: Some(module),
        purpose,
        over,
        model,
        tokens,
        usd,
    }
}

const HABITS: [Habit; 9] = [
    habit(
        (1, 0, "07:05"),
        ("mail", "read"),
        CLAUDE,
        "claude-haiku-5-5",
        [4_200, 18_000, 2_100, 900, 0],
        Some((0.0013, false)),
    ),
    habit(
        (3, 0, "07:30"),
        ("apply", "read"),
        CLAUDE,
        "claude-sonnet-5-6",
        [6_000, 21_000, 4_000, 1_500, 200],
        Some((0.04, false)),
    ),
    habit(
        (3, 0, "07:40"),
        ("apply", "apply"),
        CLAUDE,
        "claude-sonnet-5-6",
        [12_000, 640_000, 31_000, 9_000, 1_800],
        Some((0.29, false)),
    ),
    habit(
        (5, 1, "08:00"),
        ("resume", "write"),
        CLAUDE,
        "claude-opus-5-6",
        [9_000, 52_000, 14_000, 6_500, 2_400],
        Some((0.25, false)),
    ),
    habit(
        (5, 1, "08:10"),
        ("resume", "judge"),
        CLAUDE,
        "claude-opus-5-6",
        [3_000, 40_000, 6_000, 2_000, 700],
        Some((0.09, false)),
    ),
    habit(
        (4, 1, "08:20"),
        ("mail", "reply"),
        CODEX,
        "gpt-5.6-terra",
        [5_000, 12_000, 0, 700, 100],
        Some((0.0208, true)),
    ),
    habit(
        (6, 2, "08:30"),
        ("mail", "ask"),
        CMD,
        "deepseek/deepseek-v4.1-flash",
        [14_000, 30_000, 0, 800, 150],
        Some((0.0027, true)),
    ),
    habit(
        (7, 4, "08:40"),
        ("apply", "message"),
        HOME,
        "sample-local",
        [2_400, 0, 0, 300, 0],
        None,
    ),
    habit(
        (8, 3, "08:50"),
        ("resume", "tell"),
        CMD,
        "deepseek/deepseek-v4.1-flash",
        [8_000, 16_000, 0, 1_900, 600],
        Some((0.0024, true)),
    ),
];

/// Oldest first.
pub(crate) fn past() -> Vec<SampleUse> {
    let mut past = Vec::new();
    for day in 0..DAYS {
        let date = local(NOW - (DAYS - 1 - day) * 86_400);
        let date = &date[..10];
        // Some days are busier than others.
        let times = [1, 2, 1, 3, 1][usize::try_from(day % 5).unwrap_or_default()];
        let mut asked = |habit: &Habit| {
            let used = SampleUse {
                module: habit.module,
                purpose: habit.purpose,
                connection: habit.over,
                model: habit.model,
                at: format!("{date}T{}", habit.hour),
                outcome: "done",
                tokens: Some(habit.tokens.map(|count| count * u64::from(times))),
                usd: habit.usd.map(|(usd, _)| usd * f64::from(times)),
                worked_out: habit.usd.is_some_and(|(_, worked_out)| worked_out),
                seconds: 8 * times,
            };
            past.push(used);
        };
        for habit in &HABITS {
            if day % habit.every == habit.from {
                asked(habit);
            }
        }
        // One that ran out of time and said nothing, and a connection tried.
        if day % 13 == 5 {
            past.push(SampleUse {
                outcome: "timed_out",
                tokens: None,
                usd: None,
                ..plain(date, "09:10", Some("apply"), "read", CLAUDE)
            });
        }
        if day % 17 == 3 {
            past.push(plain(date, "09:20", None, "connection_test", CODEX));
        }
    }
    past
}

/// A short request that came to next to nothing.
fn plain(
    date: &str,
    hour: &str,
    module: Option<&'static str>,
    purpose: &'static str,
    over: Over,
) -> SampleUse {
    SampleUse {
        module,
        purpose,
        connection: over,
        model: if over.2 == "codex" {
            "gpt-5.6-terra"
        } else {
            "claude-sonnet-5-6"
        },
        at: format!("{date}T{hour}"),
        outcome: "done",
        tokens: Some([300, 0, 0, 5, 0]),
        usd: Some(0.000_66),
        worked_out: true,
        seconds: 3,
    }
}
