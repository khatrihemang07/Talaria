//! Writes a page for an invented person in each look, as PDF and SVG:
//! `cargo run -p talaria-resume --example looks -- <outdir>`. It also says how long fitting took.
#![allow(clippy::print_stdout)]

use std::error::Error;
use std::path::PathBuf;
use std::time::Instant;

use talaria_resume::paper::{Block, Choice, Contact, Head, Line, Section, Sheet, fit_in_look};

fn line(id: &str, text: &str) -> Line {
    Line {
        id: id.into(),
        text: text.into(),
        bullet: false,
    }
}

fn plain(lines: &[(&str, &str)]) -> Block {
    Block {
        head: None,
        stays: false,
        project: false,
        job: false,
        tools: None,
        lines: lines.iter().map(|(id, text)| line(id, text)).collect(),
    }
}

fn entry(name: &str, about: &str, right: &str, url: Option<&str>) -> Block {
    let head = Head {
        name: name.into(),
        about: about.into(),
        right: right.into(),
        url: url.map(Into::into),
    };
    Block {
        head: Some(head),
        stays: false,
        project: false,
        job: false,
        tools: None,
        lines: Vec::new(),
    }
}

fn contact(text: &str, url: Option<&str>) -> Contact {
    Contact {
        text: text.into(),
        url: url.map(Into::into),
    }
}

fn section(title: &str, blocks: Vec<Block>) -> Section {
    let project = title == "Projects";
    Section {
        title: title.into(),
        blocks: blocks
            .into_iter()
            .map(|b| Block {
                project,
                job: title == "Experience",
                ..b
            })
            .collect(),
    }
}

fn sheet() -> Sheet {
    Sheet {
        name: "Sam Carter".into(),
        headline: "Software Engineer | Go, Rust, TypeScript, Kafka | B.S. Computer Science".into(),
        contacts: vec![
            contact("Portland, OR", None),
            contact("sam@example.com", Some("mailto:sam@example.com")),
            contact("+1 555 010 0142", Some("tel:+15550100142")),
            contact(
                "github.com/samc-example",
                Some("https://github.com/samc-example"),
            ),
            contact(
                "samcarter.example.com",
                Some("https://samcarter.example.com"),
            ),
        ],
        sections: vec![
            section(
                "Summary",
                vec![plain(&[(
                    "summary",
                    "Software engineer with **5 years** building the order and billing systems behind \
                 online shops. Owns the event pipeline at **Maplewood** (**3M events a day**), cut \
                 its failed orders by **92%**, and likes making slow things fast and quiet things \
                 visible.",
                )])],
            ),
            section(
                "Experience",
                vec![
                    entry(
                        "Maplewood",
                        "Senior Software Engineer, Portland",
                        "Mar 2024 – present",
                        Some("https://maplewood.example.com"),
                    ),
                    entry(
                        "Birchfield Labs",
                        "Software Engineer, Remote",
                        "Jul 2021 – Feb 2024",
                        None,
                    ),
                    entry(
                        "Harbor Analytics",
                        "Software Engineering Intern",
                        "Jun 2020 – Sep 2020",
                        None,
                    ),
                ],
            ),
            section(
                "Projects",
                vec![
                    entry(
                        "Lantern",
                        "offline-first field notes for Android and macOS",
                        "2025",
                        Some("https://github.com/samc-example/lantern"),
                    ),
                    entry(
                        "Kettle",
                        "a small job queue on SQLite",
                        "2023",
                        Some("https://github.com/samc-example/kettle"),
                    ),
                ],
            ),
            section(
                "Skills",
                vec![plain(&[
                    ("s1", "**Languages:** Go, Rust, TypeScript, Python, SQL"),
                    (
                        "s2",
                        "**Systems:** event-driven design, Kafka, gRPC, REST, OAuth 2.0, webhooks",
                    ),
                    (
                        "s3",
                        "**Data:** PostgreSQL, MySQL, Redis, SQLite, ClickHouse",
                    ),
                    (
                        "s4",
                        "**Operations:** AWS, Docker, Terraform, GitHub Actions, OpenTelemetry, Grafana",
                    ),
                ])],
            ),
            section(
                "Education",
                vec![entry(
                    "Cascade State University",
                    "B.S. in Computer Science",
                    "2017 – 2021",
                    None,
                )],
            ),
        ],
    }
}

/// Block, rank, long wording, short wording.
const CHOICES: &[((usize, usize), u32, &str, &str)] = &[
    (
        (1, 0),
        0,
        "Designed an event-driven order pipeline on **Kafka** that carries **3M events a day**, with idempotent consumers and replay from any point in the last seven days.",
        "Designed a **Kafka** order pipeline carrying **3M events a day**, with safe replay.",
    ),
    (
        (1, 0),
        1,
        "Cut failed orders by **92%** by replacing a chain of synchronous calls with an outbox and retries that each step owns.",
        "Cut failed orders by **92%** with an outbox and per-step retries.",
    ),
    (
        (1, 0),
        3,
        "Brought the p99 latency of checkout from **1.8 s to 240 ms** by moving tax and fraud checks off the request path and caching price rules.",
        "Cut checkout p99 latency from **1.8 s to 240 ms**.",
    ),
    (
        (1, 0),
        6,
        "Led four engineers through the split of a Rails monolith into **6 Go services**, with no day of downtime.",
        "Led four engineers splitting a monolith into **6 Go services**, with no downtime.",
    ),
    (
        (1, 0),
        9,
        "Added tracing and error budgets with **OpenTelemetry** and Grafana, which took the median time to find a fault from hours to **12 minutes**.",
        "Added tracing that took fault finding from hours to **12 minutes**.",
    ),
    (
        (1, 0),
        13,
        "Wrote the internal library for idempotency keys and dead-letter queues that **9 teams** now publish through.",
        "Wrote the idempotency library **9 teams** publish through.",
    ),
    (
        (1, 0),
        18,
        "Mentored three new engineers to their first on-call rotation and rewrote the runbooks they learn from.",
        "Mentored three engineers into on-call.",
    ),
    (
        (1, 0),
        24,
        "Moved infrastructure for **14 services** into Terraform, so that a new environment takes an afternoon instead of two weeks.",
        "Moved **14 services** into Terraform.",
    ),
    (
        (1, 1),
        2,
        "Built the billing service in **Go** that invoices **40,000 businesses** a month, matching usage, credits and tax to the cent.",
        "Built **Go** billing that invoices **40,000 businesses** a month.",
    ),
    (
        (1, 1),
        5,
        "Shipped signed webhooks with retries and a delivery log, used by **1,200 integrations**.",
        "Shipped signed webhooks used by **1,200 integrations**.",
    ),
    (
        (1, 1),
        8,
        "Reduced the nightly reporting job from **5 hours to 22 minutes** by partitioning tables and reading changes instead of snapshots.",
        "Cut nightly reporting from **5 hours to 22 minutes**.",
    ),
    (
        (1, 1),
        11,
        "Designed the public REST API and its TypeScript client, with versioning that has not broken a caller since launch.",
        "Designed the public REST API and its TypeScript client.",
    ),
    (
        (1, 1),
        16,
        "Introduced contract tests between services, which ended a class of release-day rollbacks.",
        "Introduced contract tests between services.",
    ),
    (
        (1, 1),
        22,
        "Lowered the monthly cloud bill by **31%** by right-sizing databases and expiring logs nobody read.",
        "Lowered the cloud bill by **31%**.",
    ),
    (
        (1, 2),
        10,
        "Wrote a Python service that flags unusual traffic for analysts, replacing a weekly manual review.",
        "Automated a weekly traffic review in Python.",
    ),
    (
        (1, 2),
        23,
        "Added end-to-end tests to the dashboard, raising coverage of its main paths from none to **80%**.",
        "Covered **80%** of the dashboard's main paths with tests.",
    ),
    (
        (2, 0),
        4,
        "Built an offline-first notes app in **Rust** and Tauri that syncs peer to peer and merges edits with hybrid logical clocks.",
        "Built an offline-first **Rust** app with peer-to-peer sync.",
    ),
    (
        (2, 0),
        12,
        "Kept the download under **8 MB** and cold start under **300 ms** on a five-year-old phone.",
        "Kept the app under **8 MB** and **300 ms** to start.",
    ),
    (
        (2, 0),
        19,
        "Encrypted every link between devices with TLS 1.3 and keys exchanged once at pairing.",
        "Encrypted device links with TLS 1.3.",
    ),
    (
        (2, 0),
        26,
        "Published releases for two platforms from one GitHub Actions workflow with signed builds.",
        "Signed releases from one CI workflow.",
    ),
    (
        (2, 1),
        7,
        "Wrote a job queue on **SQLite** in Go with leases, backoff and exactly-once completion, at **4,000 jobs a second**.",
        "Wrote a **SQLite** job queue handling **4,000 jobs a second**.",
    ),
    (
        (2, 1),
        15,
        "Proved the lease rules with property tests that found two races before the first release.",
        "Found two races with property tests.",
    ),
    (
        (2, 1),
        21,
        "Documented it well enough that **300 people** starred it and eleven sent changes.",
        "Grew it to **300 stars** and eleven contributors.",
    ),
    (
        (2, 1),
        28,
        "Added a small web view of queues, retries and failures with no build step.",
        "Added a web view of queues and failures.",
    ),
    (
        (1, 0),
        14,
        "Rebuilt the deploy pipeline with canaries and automatic rollback, taking releases from weekly to **several a day** without adding incidents.",
        "Took releases from weekly to **several a day**.",
    ),
    (
        (1, 1),
        17,
        "Migrated **2 TB** of order history from MySQL to PostgreSQL with dual writes and a checksum job that compared every row before the switch.",
        "Migrated **2 TB** from MySQL to PostgreSQL with no downtime.",
    ),
    (
        (1, 0),
        20,
        "Set up load tests that replay a recorded sales day at **5x** its peak before each holiday season.",
        "Load tested at **5x** peak before each season.",
    ),
    (
        (2, 0),
        25,
        "Added full-text search over ten thousand notes that answers in under **20 ms**, entirely on the device.",
        "Added on-device search answering in under **20 ms**.",
    ),
    (
        (1, 1),
        29,
        "Sat in on support calls and turned the three most common complaints into fixes within a month.",
        "Turned common support complaints into fixes.",
    ),
    (
        (1, 0),
        30,
        "Wrote the incident review template the whole engineering group now uses.",
        "Wrote the group's incident review template.",
    ),
    (
        (1, 2),
        31,
        "Cleaned up a backlog of flaky tests, so that the build could be trusted again.",
        "Removed flaky tests from the build.",
    ),
    (
        (1, 0),
        27,
        "Ran the weekly architecture review and kept its decisions written down where new people find them.",
        "Ran the weekly architecture review.",
    ),
];

fn choices() -> Vec<Choice> {
    CHOICES
        .iter()
        .enumerate()
        .map(|(i, &(place, rank, long, short))| Choice {
            id: format!("c{i}"),
            place,
            wordings: vec![long.into(), short.into()],
            rank,
            pinned: false,
            bullet: true,
        })
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("say which folder to write to")?);
    std::fs::create_dir_all(&out)?;
    let sheet = sheet();
    // As many choices as asked for, repeating the invented ones, to time larger amounts.
    let count: usize = args.next().map_or(Ok(CHOICES.len()), |n| n.parse())?;
    let choices: Vec<Choice> = choices()
        .into_iter()
        .cycle()
        .take(count)
        .enumerate()
        .map(|(i, mut c)| {
            c.id = format!("c{i}");
            c.rank += u32::try_from(i / CHOICES.len()).unwrap_or(0) * 30;
            c
        })
        .collect();

    for (look, name) in [('a', "a-refined"), ('b', "b-ruled"), ('c', "c-sans")] {
        let mut drawings = 0;
        let mut times = Vec::new();
        let mut fitted = None;
        for _ in 0..3 {
            let start = Instant::now();
            let (f, n) = fit_in_look(&sheet, &choices, look).map_err(|e| e.0)?;
            times.push(start.elapsed().as_millis());
            (fitted, drawings) = (Some(f), n);
        }
        let fitted = fitted.ok_or("nothing fitted")?;
        let drawn = &fitted.drawn;
        let pdf = drawn
            .pdf("Sam Carter, resume", "Sam Carter")
            .map_err(|e| e.0)?;
        let svg = drawn.svg();
        println!(
            "{name}: {times:?} ms, {drawings} drawings, {} pages, full {:.3}, {} used ({} short), {} left out, pdf {} KB, svg {} KB",
            drawn.pages(),
            drawn.full(),
            fitted.used.len(),
            fitted.used.iter().filter(|(_, w)| *w > 0).count(),
            fitted.left_out.len(),
            pdf.len() / 1024,
            svg.len() / 1024,
        );
        std::fs::write(out.join(format!("{name}.pdf")), pdf)?;
        std::fs::write(out.join(format!("{name}.svg")), svg)?;
        std::fs::write(out.join(format!("{name}.txt")), drawn.text())?;
    }
    Ok(())
}
