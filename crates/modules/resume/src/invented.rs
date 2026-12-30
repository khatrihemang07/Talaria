//! The Sandbox's invented work: Sam Carter, who is also whose mail the invented mailbox holds.
//! Every name here is made up. Pages are put together by the same code that makes real ones.

use std::fs;
use std::io;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use talaria_core::AppError;

use crate::draft::{self, Draft};
use crate::material::Material;
use crate::model::{About, Delta, Entry, Highlight, Kind, Page, Record, Skill, Telling};
use crate::pitch::Point;
use crate::run::Run;
use crate::sheet;
use crate::store::Db;
use crate::types::{ResumePageState, ResumeTellingState};
use crate::wants::Want;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// The text of an invented PDF: what follows the header line.
pub(crate) fn read_pdf(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|_| "That PDF could not be read.".to_string())?;
    let text = String::from_utf8_lossy(&data);
    Ok(text.split_once('\n').map_or("", |(_, rest)| rest).into())
}

/// Starts the invented data over.
pub(crate) fn erase(dir: &Path) -> Result<(), AppError> {
    let failed = |e| AppError::io("The invented work could not be cleared.", e);
    for name in ["resume.db", "resume.db-wal", "resume.db-shm"] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
    }
    for folder in ["pages", "given", "repo"] {
        match fs::remove_dir_all(dir.join(folder)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
    }
    Ok(())
}

fn made<T: DeserializeOwned>(value: Value) -> Result<T, AppError> {
    serde_json::from_value(value)
        .map_err(|e| AppError::io("The invented work could not be set up.", e))
}

#[allow(clippy::too_many_arguments)]
fn entry(
    db: &Db,
    kind: &str,
    name: &str,
    role: &str,
    place: &str,
    dates: (&str, Option<&str>),
    link: &str,
    repo: Option<&str>,
) -> Result<String, AppError> {
    let id = db.new_id('e')?;
    let entry: Entry = made(json!({
        "id": id, "kind": kind, "name": name, "role": role, "place": place, "start": dates.0,
        "end": dates.1, "current": dates.1.is_none(), "link": link, "repo": repo,
        "repo_read": null,
    }))?;
    db.put(&entry)?;
    Ok(id)
}

/// A highlight from its story, with whatever else `more` sets.
fn highlight(
    db: &Db,
    entry: &str,
    title: &str,
    story: [&str; 3],
    with: &[&str],
    more: Value,
) -> Result<String, AppError> {
    let id = db.new_id('h')?;
    let mut value = json!({
        "id": id, "entry": entry, "title": title, "before": story[0], "did": story[1],
        "with": with, "result": story[2], "details": [], "reads_as": "", "question": null,
        "estimate": null, "mark": "none", "suggestion": null, "asked": false,
    });
    if let (Some(value), Some(more)) = (value.as_object_mut(), more.as_object()) {
        value.extend(more.clone());
    }
    db.put::<Highlight>(&made(value)?)?;
    Ok(id)
}

/// The highlights, in the order of [`lines`].
#[allow(clippy::too_many_lines)] // Invented data.
fn work(db: &Db) -> Result<Vec<String>, AppError> {
    db.put(&About {
        id: "about".into(),
        name: "Sam Carter".into(),
        title: "Software Engineer".into(),
        place: "Pune, India".into(),
        email: "sam@example.com".into(),
        phone: "+91 90000 00000".into(),
        links: vec!["github.com/sam-example".into(), "sam.example.com".into()],
    })?;
    let lantern = entry(
        db,
        "job",
        "Lanternfish",
        "Software Engineer",
        "Pune",
        ("2025-07", None),
        "",
        None,
    )?;
    let field = entry(
        db,
        "job",
        "Fieldnote",
        "Software Engineering Intern",
        "Remote",
        ("2024-05", Some("2024-07")),
        "",
        None,
    )?;
    let orchard = entry(
        db,
        "project",
        "Orchard",
        "Recipe server",
        "",
        ("2024-09", Some("2025-03")),
        "github.com/sam-example/orchard",
        Some("~/Code/orchard"),
    )?;
    let tide = entry(
        db,
        "project",
        "Tidepool",
        "Study assistant over course notes",
        "",
        ("2025-01", Some("2025-05")),
        "",
        None,
    )?;
    let school = entry(
        db,
        "education",
        "Riverbend Institute",
        "B.Tech, Computer Science",
        "",
        ("2021-08", Some("2025-05")),
        "",
        None,
    )?;
    let club = entry(
        db,
        "position",
        "Coding Club",
        "Lead",
        "Riverbend Institute",
        ("2023-06", Some("2024-05")),
        "",
        None,
    )?;
    Ok(vec![
        highlight(
            db,
            &lantern,
            "Invoice import",
            [
                "A nightly script imported invoices and often died half way",
                "Rewrote the invoice import as a service that picks up where it stopped",
                "The run fell from 40 minutes to 6",
            ],
            &["Go", "PostgreSQL"],
            json!({"details": ["Handles about 12,000 invoices a night"],
            "reads_as": "Cut the nightly invoice import from **40 minutes to 6**"}),
        )?,
        highlight(
            db,
            &lantern,
            "Ticket search",
            [
                "Support staff scrolled through lists to find a ticket",
                "Built search with filters for the support team",
                "",
            ],
            &["TypeScript", "React"],
            json!({
            "question": "How much faster do they find a ticket now?",
            "reads_as": "Built ticket search with filters for the support team"}),
        )?,
        highlight(
            db,
            &lantern,
            "Deploy checks",
            [
                "Releases were checked by hand",
                "Added checks that stop a release when tests or migrations fail",
                "No broken release since",
            ],
            &["GitHub Actions", "Docker"],
            json!({"mark": "new",
            "reads_as": "Added release checks that stop a bad deploy before it ships"}),
        )?,
        highlight(
            db,
            &field,
            "Note entry",
            [
                "Field notes were typed in by hand",
                "Wrote a tool that reads scanned notes into the database",
                "",
            ],
            &["Python"],
            json!({"estimate": {"text": "about 10 hours of typing saved a day",
            "working": "200 notes a day, 3 minutes each", "accepted": false},
            "reads_as": "Automated the typing of scanned field notes"}),
        )?,
        highlight(
            db,
            &orchard,
            "Recipe API",
            [
                "",
                "Built an HTTP API that serves and searches recipes",
                "Answers searches over 2,000 recipes in under 50 ms",
            ],
            &["Go", "SQL"],
            json!({"reads_as": "Built a recipe API that searches **2,000** recipes"}),
        )?,
        highlight(
            db,
            &orchard,
            "Rate limits",
            [
                "",
                "Limits how often each caller may ask, with a token bucket",
                "",
            ],
            &["Go"],
            json!({"mark": "suggested",
            "reads_as": "Added per-caller rate limits with a token bucket"}),
        )?,
        highlight(
            db,
            &tide,
            "Answers from notes",
            [
                "Students searched through folders of notes",
                "Built an assistant that answers questions from course notes and cites the page",
                "Right page cited for 43 of 50 test questions",
            ],
            &["Python", "FastAPI"],
            json!({"details": ["Measured on 50 questions written by classmates"],
            "reads_as": "Built a study assistant that cites the right page for **43 of 50** questions"}),
        )?,
        highlight(
            db,
            &school,
            "Degree",
            [
                "",
                "Graduated with a CGPA of 8.4, with courses in distributed systems and machine learning",
                "",
            ],
            &[],
            json!({}),
        )?,
        highlight(
            db,
            &club,
            "Weekly practice",
            [
                "",
                "Ran weekly problem-solving sessions",
                "Attendance grew from 6 to 16",
            ],
            &["C++"],
            json!({}),
        )?,
    ])
}

/// What an invented page argues: each line, and the highlights it rests on by their places in
/// [`work`].
fn outline(
    db: &Db,
    ids: &[String],
    lines: &[(&[usize], &str)],
) -> Result<(Vec<Point>, Vec<Value>), AppError> {
    let mut outline = Vec::new();
    let mut said = Vec::new();
    for (places, text) in lines {
        let highlights: Vec<String> = places
            .iter()
            .filter_map(|&at| ids.get(at).cloned())
            .collect();
        let Some(first) = highlights.first() else {
            continue;
        };
        said.push(
            json!({"id": draft::line_id(outline.len()), "text": text, "short": text,
            "names": []}),
        );
        outline.push(Point {
            entry: db.get::<Highlight>(first)?.entry,
            what: (*text).into(),
            highlights,
            want: None,
            own: None,
            spare: false,
        });
    }
    Ok((outline, said))
}

const BACKEND: [(&[usize], &str); 7] = [
    (
        &[0],
        "Cut the nightly invoice import from **40 minutes to 6** by rewriting it in Go",
    ),
    (
        &[4],
        "Built a Go API that searches **2,000** recipes in under 50 ms",
    ),
    (
        &[2, 1],
        "Added release checks that stop a bad deploy, and ticket search with filters for support",
    ),
    (
        &[3],
        "Wrote a Python tool that reads scanned field notes into the database",
    ),
    (
        &[6],
        "Built a study assistant that cites the right page for 43 of 50 test questions",
    ),
    (
        &[7],
        "CGPA 8.4; courses in distributed systems and machine learning",
    ),
    (
        &[8],
        "Grew weekly problem-solving sessions from 6 to 16 students",
    ),
];

const MODELS: [(&[usize], &str); 7] = [
    (
        &[6],
        "Built a FastAPI assistant that cites the right page for **43 of 50** test questions",
    ),
    (
        &[3],
        "Turned scanned field notes into database rows with a Python tool",
    ),
    (
        &[0],
        "Cut the nightly invoice import from **40 minutes to 6**",
    ),
    (&[4], "Built an HTTP API that searches 2,000 recipes"),
    (
        &[2, 1],
        "Added release checks that stop a bad deploy, and ticket search for the support team",
    ),
    (
        &[7],
        "CGPA 8.4; courses in machine learning and distributed systems",
    ),
    (
        &[8],
        "Ran weekly problem-solving sessions, from 6 to 16 students",
    ),
];

struct Sample {
    /// The place of its kind of role, for a general one.
    role: Option<usize>,
    name: &'static str,
    company: &'static str,
    posting: Option<&'static str>,
    headline: &'static str,
    summary: &'static str,
    lines: &'static [(&'static [usize], &'static str)],
    wants: &'static [(&'static str, bool, bool, &'static str)],
    gaps: &'static [(&'static str, &'static str)],
    ago: i64,
}

const SAMPLES: [Sample; 4] = [
    Sample {
        role: Some(0),
        name: "Software Engineer",
        company: "",
        posting: None,
        headline: "Software Engineer: backend services in Go and PostgreSQL",
        summary: "Builds services that keep running. Cut a nightly import from 40 minutes to 6.",
        lines: &BACKEND,
        wants: &[("Go", true, true, "shown"), ("SQL", true, true, "shown")],
        gaps: &[],
        ago: 5 * DAY,
    },
    Sample {
        role: Some(1),
        name: "AI/ML Engineer",
        company: "",
        posting: None,
        headline: "AI/ML Engineer: assistants that show their sources, served in Python",
        summary: "Builds AI features and measures them. Ships them behind FastAPI.",
        lines: &MODELS,
        wants: &[
            ("Python", true, true, "shown"),
            ("Evaluation", true, false, "shown"),
        ],
        gaps: &[],
        ago: 4 * DAY,
    },
    Sample {
        role: None,
        name: "Backend Engineer",
        company: "Maplewood",
        posting: Some(
            "Maplewood is looking for a Backend Engineer. You will build services in Go with \
             PostgreSQL, write automated tests and run them on Kubernetes.",
        ),
        headline: "Backend Engineer: Go services, PostgreSQL and safe releases",
        summary: "Builds Go services on PostgreSQL and keeps releases safe.",
        lines: &BACKEND,
        wants: &[
            ("Go", true, true, "shown"),
            ("PostgreSQL", true, true, "shown"),
            ("Automated tests", true, false, "gap"),
            ("Kubernetes", false, true, "gap"),
        ],
        gaps: &[
            (
                "Automated tests",
                "Have you written tests that run by themselves? What did they cover?",
            ),
            (
                "Kubernetes",
                "Have you run anything on Kubernetes or another cluster?",
            ),
        ],
        ago: DAY,
    },
    Sample {
        role: None,
        name: "Software Engineer, Platform",
        company: "Pinecrest",
        posting: Some(
            "Pinecrest hires a Software Engineer for its platform team: Go or Java, message \
             queues, automated tests.",
        ),
        headline: "Software Engineer: services, release checks and fast imports",
        summary: "Builds Go services and the checks that let them ship safely.",
        lines: &BACKEND,
        wants: &[
            ("Go", true, true, "shown"),
            ("Java", false, true, "stretched"),
            ("Message queues", true, false, "gap"),
        ],
        gaps: &[
            (
                "Automated tests",
                "Have you written tests that run by themselves? What did they cover?",
            ),
            (
                "Message queues",
                "Have you sent work through a queue? What for?",
            ),
            (
                "Kubernetes",
                "Have you run anything on Kubernetes or another cluster?",
            ),
        ],
        ago: 2 * HOUR,
    },
];

fn page(run: &Run, db: &Db, ids: &[String], sample: &Sample) -> Result<(), AppError> {
    let material = Material::read(db)?;
    let wants: Vec<Want> = sample
        .wants
        .iter()
        .map(|(text, must, named, _)| Want {
            text: (*text).into(),
            must: *must,
            word: (*text).into(),
            named: *named,
            terms: Vec::new(),
        })
        .collect();
    let claims: Vec<Value> = sample
        .wants
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let by = (w.3 != "gap").then_some("l1");
            json!({"want": i, "met": w.3, "by": by})
        })
        .collect();
    let gaps: Vec<Value> = sample
        .gaps
        .iter()
        .map(|(name, question)| json!({"name": name, "question": question}))
        .collect();
    let stretched = if sample.wants.iter().any(|w| w.3 == "stretched") {
        json!([{"name": "Java", "from": "C++", "why": "Both are typed, object-oriented languages"}])
    } else {
        json!([])
    };
    let mut rows = vec![
        json!({"label": "Languages", "label_names": [], "names": ["Go", "Python", "TypeScript", "C++", "SQL"]}),
        json!({"label": "Tools", "label_names": [], "names": ["PostgreSQL", "Docker", "Linux", "React", "FastAPI"]}),
    ];
    if stretched != json!([]) {
        rows.push(json!({"label": "Also", "label_names": [], "names": ["Java"]}));
    }
    let (outline, said) = outline(db, ids, sample.lines)?;
    let draft: Draft = made(json!({
        "headline": {"text": sample.headline, "names": []},
        "summary": {"text": sample.summary, "names": []}, "skills": rows, "tech": [],
        "lines": said, "stretched": stretched, "wants": claims, "gaps": gaps,
    }))?;
    // Jan to Dec 2026 and the internship: under two years.
    let mut content = draft::assemble(&material, &wants, &outline, draft, 21)?;
    sheet::one_page(&mut content)?;
    draft::match_page(&mut content, &wants);
    if sample.posting.is_some() {
        content.remarks = vec!["No testing is shown, which this posting asks for.".into()];
    }
    let kind = sample
        .role
        .and_then(|at| db.all::<Kind>().ok()?.into_iter().nth(at))
        .map(|r| r.id);
    let page = Page {
        kind,
        company: sample.company.into(),
        posting: sample.posting.map(Into::into),
        state: ResumePageState::Ready,
        made: run.now() - sample.ago,
        taken: sample.company == "Maplewood",
        attempt: 1,
        content: Some(content),
        ..Page::new(db.new_id('p')?, sample.name.into(), run.now())
    };
    sheet::write(run, &page.id, &sheet::pdf(&page)?)?;
    db.put(&page)
}

fn telling(
    run: &Run,
    db: &Db,
    text: &str,
    answer: &str,
    ago: i64,
    entry: &str,
    added: Option<&str>,
) -> Result<(), AppError> {
    let changes = match added {
        Some(id) => vec![Delta {
            kind: Highlight::KIND.into(),
            id: id.into(),
            before: None,
            after: db.raw(Highlight::KIND, id)?,
        }],
        None => Vec::new(),
    };
    db.put(&Telling {
        id: db.new_id('t')?,
        at: run.now() - ago,
        text: text.into(),
        entry: None,
        highlight: None,
        gap: None,
        repo: None,
        file: None,
        state: ResumeTellingState::Done,
        answer: answer.into(),
        entries: vec![entry.into()],
        attempt: 1,
        changes,
    })
}

/// Fills an empty database.
pub(crate) fn fill(run: &Run) -> Result<(), AppError> {
    run.db(|db| {
        if db.meta("filled")?.is_some() {
            return Ok(());
        }
        let ids = work(db)?;
        for name in ["SQL", "Linux", "Docker", "C++"] {
            db.put(&Skill {
                id: crate::check::norm(name),
                name: name.into(),
            })?;
        }
        for sample in &SAMPLES {
            page(run, db, &ids, sample)?;
        }
        let entry_of = |id: &str| db.get::<Highlight>(id).map(|h| h.entry);
        let told = [
            (
                "At Lanternfish I rewrote the invoice import. The nightly run went from 40 \
                 minutes to 6, about 12,000 invoices.",
                "Added 1 highlight to Lanternfish.",
                20 * DAY,
                0,
                None,
            ),
            (
                "In college I built a study assistant over our course notes. It cited the right \
                 page for 43 of 50 questions my classmates wrote.",
                "Added 1 highlight to Tidepool.",
                9 * DAY,
                6,
                None,
            ),
            (
                "I added checks to our releases that stop a deploy when tests or migrations \
                 fail. Nothing broken has shipped since.",
                "Added 1 highlight to Lanternfish.",
                3 * HOUR,
                2,
                Some(2),
            ),
        ];
        for (text, answer, ago, at, added) in told {
            if let Some(id) = ids.get(at) {
                let added = added.and_then(|a: usize| ids.get(a)).map(String::as_str);
                telling(run, db, text, answer, ago, &entry_of(id)?, added)?;
            }
        }
        db.set_meta("filled", "1")
    })
}
