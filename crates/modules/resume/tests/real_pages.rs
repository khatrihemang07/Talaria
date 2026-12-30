//! Real pages, written by the installed `claude`: the only way to judge the writing. It costs
//! money, so it is ignored. Every line of what it writes is to be read.
//!
//! `TALARIA_PAGES=<folder> ./scripts/with-env.sh cargo test -p talaria-resume --test real_pages
//! -- --ignored --nocapture`
//!
//! The PDFs, their text and what each cost go into the folder. By itself it uses an invented
//! person and invented postings. `TALARIA_PAGES_WORK=<folder>` takes the work from a copy of a
//! `resume.db` there, and `TALARIA_PAGES_FOR=<folder>` the postings from its `.txt` files.
//! `TALARIA_PAGES_MODEL` names the model, and `TALARIA_PAGES_TOKEN` the file of another account's
//! token.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
// One long run, told from start to end.
#![allow(clippy::too_many_lines)]

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_ai::Runner;
use talaria_core::{Caller, Device, Engine, Now, Platform, api};
use talaria_resume::{Clock, Resume, Setup};

/// 26 December 2026.
const NOW: i64 = 1_798_280_400;

const WORK: &str = "I am a data analyst at Thistle Foods in Leeds since March 2025. Every Monday \
two people copied sales from 14 shop spreadsheets into one file by hand, which took a day. I wrote \
a Python and SQL pipeline with dbt and Airflow that does it by 7 in the morning, and it has not \
missed a Monday since June. I also built the Power BI dashboard the 9 area managers open every \
day to see waste per shop. Before that nobody saw waste until month end. I made a demand forecast \
for fresh bread with Prophet, comparing it with last week's sales as the baseline: the error went \
from 31% to 19% over 14 shops, and the bakery orders by it now. I ran the A/B test of evening \
discounts in 6 shops, which showed that they raised sales but lost money, so they stopped it. \
I showed the results to the directors.
From June 2023 to February 2025 I was a junior analyst at Quill Insurance, where I cleaned claims \
data in SQL and found 1,200 duplicate claims.
My own project Tidewatch, from 2024, predicts river levels from public gauges with scikit-learn \
and runs on a small FastAPI service in Docker. 40 people in my town get its alerts by mail. My \
project Shelfie, 2025, reads book spines from a photo with a CNN in PyTorch, 91% right on 600 \
photos I labelled myself.
I have a BSc in Statistics from Ravensmoor University, 2023. I know Excel, Git, R a little.";

const POSTINGS: [(&str, &str); 3] = [
    (
        "data-engineer",
        "Brackenridge Energy is hiring a Data Engineer in Manchester. We bring meter readings from \
         200,000 homes into one warehouse and too many of our loads still break at night. You will \
         build and own pipelines in Python and SQL, orchestrated with Airflow and modelled with dbt \
         on Snowflake, watch them, and fix the cause when one fails. You will agree data contracts \
         with other teams. You need two years with SQL and Python, experience running pipelines \
         in production, and care for data quality and tests. Kafka is nice to have.",
    ),
    (
        "ml-engineer",
        "Osier Health is a small company making software that reads hospital letters. As a Machine \
         Learning Engineer you will train and evaluate models in PyTorch, serve them to the product, \
         and watch how they do with real letters. We want someone who labels data when it is needed, \
         measures against an honest baseline, and ships. You need Python, PyTorch or TensorFlow, \
         Docker, and an eye for evaluation. Experience with NLP or document extraction is a plus.",
    ),
    (
        "product-analyst",
        "Marlow and Finch, an online shop for garden tools, needs a Product Analyst. You will design \
         A/B tests with product managers, tell them plainly what worked, build dashboards that \
         people open, and find why customers leave their basket. We use SQL, Looker and Python. \
         You must explain numbers to people who do not like numbers. Experience in retail helps.",
    ),
];

fn folder(name: &str) -> Option<PathBuf> {
    env::var_os(name).map(PathBuf::from)
}

fn engine(data: &std::path::Path) -> Engine {
    let device = Device {
        version: "0".into(),
        sandbox: false,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let clock = Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(|_| "2026-12-26T10:20".into()),
    };
    let home = data.join("home");
    let resume = Resume::new(Setup::real(clock, Arc::new(|_| Err("none".into()))).home(home));
    let runner = Arc::new(Runner::new(data.join("keys")));
    Engine::with_ai(data, vec![Box::new(resume)], device, runner).unwrap()
}

#[test]
#[ignore = "asks the real tool"]
fn real_pages_to_read() {
    let out = folder("TALARIA_PAGES").expect("say where the pages go with TALARIA_PAGES");
    fs::create_dir_all(&out).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let work = folder("TALARIA_PAGES_WORK");
    if let Some(work) = &work {
        let to = data.join("modules/resume");
        fs::create_dir_all(&to).unwrap();
        fs::copy(work.join("resume.db"), to.join("resume.db")).unwrap();
    }
    let engine = engine(&data);
    let call = |method: &str, params: Value| {
        api::dispatch(&engine, &Caller::here(&engine), method, params).unwrap()
    };
    let read = |name: &str, input: Value| {
        call(
            "module_query",
            json!({"module": "resume", "name": name, "input": input}),
        )
    };
    let act = |name: &str, input: Value| {
        call(
            "module_act",
            json!({"module": "resume", "name": name, "input": input}),
        )
    };
    call(
        "module_set_enabled",
        json!({"id": "resume", "enabled": true}),
    );
    let model = env::var("TALARIA_PAGES_MODEL").unwrap_or_else(|_| "opus".into());
    call(
        "ai_connection_save",
        json!({"draft": {"id": null, "name": "Claude", "key": null,
            "target": {"kind": "tool", "tool": "claude", "model": model,
                "token_file": env::var("TALARIA_PAGES_TOKEN").ok()}}}),
    );
    if work.is_none() {
        act(
            "about_save",
            json!({"name": "Ines Marsh", "title": "Data Analyst", "place": "Leeds, UK",
                "email": "ines@example.com", "phone": "+44 20 7946 0000",
                "links": ["github.com/ines-example"]}),
        );
        act(
            "tell",
            json!({"text": WORK, "entry": null, "highlight": null, "gap": null, "repo": null,
                "file": null}),
        );
        let end = Instant::now() + Duration::from_mins(4);
        loop {
            let told =
                read("tellings", json!({"entry": null, "before": null}))["tellings"][0].clone();
            if told["state"] != "working" {
                assert_eq!(told["state"], "done", "{told:#}");
                break;
            }
            assert!(Instant::now() < end, "it never came back");
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    let mut postings: BTreeMap<String, String> = BTreeMap::new();
    if let Some(from) = folder("TALARIA_PAGES_FOR") {
        for file in fs::read_dir(from).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "txt") {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                postings.insert(name, fs::read_to_string(path).unwrap());
            }
        }
    } else {
        postings.extend(POSTINGS.map(|(name, text)| (name.into(), text.into())));
    }

    // All at once: they wait on the service, not on this computer.
    let known: BTreeSet<String> = pages(&read("overview", Value::Null));
    let began = Instant::now();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for (name, posting) in &postings {
        act(
            "tailor",
            json!({"company": "", "title": "", "posting": posting}),
        );
        let now = pages(&read("overview", Value::Null));
        let new = now
            .iter()
            .find(|id| !known.contains(*id) && !names.contains_key(*id));
        names.insert(new.expect("a page was begun").clone(), name.clone());
    }
    let mut left = names.clone();
    while !left.is_empty() {
        assert!(
            began.elapsed() < Duration::from_mins(12),
            "still being made: {left:?}"
        );
        std::thread::sleep(Duration::from_millis(500));
        left.retain(|id, name| {
            let page = read("page", json!({"id": id}));
            if page["state"] == "making" {
                return true;
            }
            println!("{name}: {} after {:?}", page["state"], began.elapsed());
            fs::write(out.join(format!("{name}.json")), format!("{page:#}")).unwrap();
            assert_eq!(page["state"], "ready", "{page:#}");
            let file = read("file", json!({"id": id}));
            let pdf = STANDARD.decode(file["data"].as_str().unwrap()).unwrap();
            fs::write(out.join(format!("{name}.pdf")), pdf).unwrap();
            false
        });
    }
    let spent = call("ai_requests", json!({"before": null}));
    fs::write(out.join("requests.json"), format!("{spent:#}")).unwrap();
}

/// Every tailored page there is, by id.
fn pages(overview: &Value) -> BTreeSet<String> {
    let tailored = overview["tailored"].as_array();
    tailored
        .into_iter()
        .flatten()
        .filter_map(|p| p["id"].as_str().map(Into::into))
        .collect()
}
