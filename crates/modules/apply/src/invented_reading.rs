//! What the Sandbox's invented postings say, in the shape a real reading has. Every word is made
//! up.

use crate::reading::Reading;
use crate::types::{ApplyNeed, ApplyNeedMet, ApplyNoted};

fn noted(name: &str, value: &str, quote: &str) -> ApplyNoted {
    ApplyNoted {
        name: name.into(),
        value: value.into(),
        quote: Some(quote.into()),
    }
}

fn need(need: &str, how: ApplyNeedMet, why: &str) -> ApplyNeed {
    ApplyNeed {
        need: need.into(),
        how,
        why: why.into(),
    }
}

fn lines(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_string()).collect()
}

/// What a few postings warn of that the others do not.
fn watched(company: &str) -> Vec<ApplyNoted> {
    let (name, value, quote) = match company {
        "Lumen Harbor" | "Ostrander" | "Pinecrest" => (
            "bond",
            "18 months",
            "New joiners agree to stay for 18 months.",
        ),
        "Quillon" | "Marlow Bay" => (
            "shifts",
            "Evenings one week a month",
            "One week a month the team covers evenings.",
        ),
        "Greyhollow" => (
            "travel",
            "A week each quarter",
            "Expect a week of travel each quarter.",
        ),
        _ => return Vec::new(),
    };
    vec![noted(name, value, quote)]
}

/// A few ask for what the profile does not have, and a few say little.
fn vary(reading: &mut Reading, company: &str) {
    if matches!(company, "Lumen Harbor" | "Marlow Bay" | "Cinderpath") {
        reading.must.push("Kubernetes in production".into());
        reading.fit.push(need(
            "Kubernetes in production",
            ApplyNeedMet::Missing,
            "Neither your profile nor your resume names it",
        ));
    }
    if matches!(company, "Sundial" | "Tidewater" | "Tessera") {
        reading.facts.truncate(1);
        reading.duties.truncate(1);
        reading.must.truncate(2);
        reading.nice.clear();
        reading.company.clear();
        reading.fit.truncate(2);
    }
}

/// The posting of a job. `seed` varies what one says from the next; `rule` is a sentence that
/// rules it out, when one does.
pub(crate) fn of(company: &str, title: &str, site: &str, seed: usize, rule: &str) -> Reading {
    const PAY: [&str; 3] = ["12 to 16 LPA", "9 to 12 LPA", "18 to 24 LPA"];
    const YEARS: [&str; 3] = ["1+ years", "0 to 2 years", "2 to 4 years"];
    let years = if rule.is_empty() {
        YEARS[seed % 3]
    } else {
        "8+ years"
    };
    let asks = if rule.is_empty() {
        format!("You have {years} of experience with web services.")
    } else {
        rule.to_string()
    };
    let office = "Three days a week in the Pune office.";
    let posted = "Posted on 14 December 2026.";
    let mut facts = vec![
        noted("experience", years, &asks),
        noted("office", "Hybrid", office),
        noted("kind", "Full time", "This is a full time role."),
        noted("posted", "14 December 2026", posted),
    ];
    let mut pay = String::new();
    if seed % 3 != 2 {
        pay = format!("The pay is {}.", PAY[seed % 3]);
        facts.push(noted("pay", PAY[seed % 3], &pay));
    }
    if seed.is_multiple_of(4) {
        let who = "Questions go to Asha Verma, hiring lead.";
        facts.push(noted("contact", "Asha Verma, hiring lead", who));
    }
    let watch = watched(company);
    let experience = if rule.is_empty() {
        need(
            "Experience",
            ApplyNeedMet::Met,
            "1.5 years of full-time work",
        )
    } else {
        need("Experience", ApplyNeedMet::Missing, "You have 1.5 years")
    };
    let summary = format!(
        "{company} is hiring a {title} in Pune to build the tools its customers use every day. \
         The team is six people who ship each week."
    );
    let original = format!(
        "{summary}\n\nWhat you will do\nBuild and run services in Go and PostgreSQL.\nReview the \
         work of others.\n\n{asks}\n{office}\nThis is a full time role.\n{pay}\n{posted}"
    );
    let quoted: Vec<&str> = watch.iter().filter_map(|w| w.quote.as_deref()).collect();
    let original = [original.as_str(), &quoted.join("\n")].join("\n");
    let mut reading = Reading {
        site: site.into(),
        summary,
        duties: lines(&[
            "Build features from a sketch to production",
            "Keep the services you own running well",
            "Review the work of others",
        ]),
        must: lines(&[years, "Go or a language like it", "SQL"]),
        nice: lines(&["React", "Having run a service in production"]),
        skills: lines(&["Go", "PostgreSQL", "React"]),
        company: format!("{company} makes software for small shops. It has about 60 people."),
        original,
        facts,
        watch,
        fit: vec![
            experience,
            need(
                "Go or a language like it",
                ApplyNeedMet::Met,
                "Your resume says so",
            ),
            need("SQL", ApplyNeedMet::Met, "PostgreSQL at Lanternfish"),
            need(
                "React",
                ApplyNeedMet::Partly,
                "Used for web interfaces only",
            ),
        ],
        ..Reading::default()
    };
    vary(&mut reading, company);
    reading
}

/// The company's own version of a posting first read on a job board.
pub(crate) fn theirs(company: &str, title: &str, site: &str, seed: usize) -> Reading {
    let first = of(company, title, "linkedin.example", seed, "");
    let mut own = of(company, title, site, seed + 1, "");
    own.differences = lines(&[
        "The company asks for 2 to 4 years; the job board says 1 or more.",
        "The company says the team is six people; the job board does not.",
    ]);
    first.led_by(own)
}
