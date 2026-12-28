use std::sync::Mutex;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use talaria_core::{
    AppError, Change, Manifest, Module, ModuleContext, Progress, SettingControl, SettingDef, Take,
};

use crate::{World, until, wants};

/// What the asker was last given.
static GOT: Mutex<Vec<(String, Result<Value, String>)>> = Mutex::new(Vec::new());
/// What the asker was told while it waited.
static HEARD: Mutex<Vec<(String, Progress)>> = Mutex::new(Vec::new());

fn heard(key: &str) -> (Vec<String>, Vec<f64>) {
    let (mut steps, mut spent) = (Vec::new(), Vec::new());
    for (_, progress) in HEARD.lock().unwrap().iter().filter(|h| h.0 == key) {
        match progress {
            Progress::Step(step) => steps.push(step.clone()),
            Progress::Spent(usd) => spent.push(*usd),
        }
    }
    (steps, spent)
}

/// A module that asks as Auto Apply does.
#[derive(Default)]
struct Asker(Option<ModuleContext>);

impl Module for Asker {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "apply",
            name: "Auto Apply",
            description: "Asks",
            prerequisites: Vec::new(),
            settings: vec![SettingDef {
                key: "resume".into(),
                label: "Use resumes from Resume".into(),
                help: None,
                group: None,
                control: SettingControl::Toggle { default: true },
            }],
            contract: "0",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &["ask"],
            offers: &[],
            takes: &[Take {
                from: "resume",
                offer: "resume",
                setting: "resume",
            }],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.0 = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn act(&mut self, _: &str, input: Value) -> Result<Change, AppError> {
        let ctx = self.0.as_ref().unwrap();
        let key = input["key"].as_str().unwrap().to_string();
        let told = key.clone();
        ctx.offers().ask_heard(
            "resume",
            "resume",
            input["ask"].clone(),
            Duration::from_secs(30),
            move |progress| HEARD.lock().unwrap().push((told.clone(), progress)),
            move |answer| {
                GOT.lock()
                    .unwrap()
                    .push((key, answer.map_err(|e| e.message)));
            },
        )?;
        Ok(Change {
            message: String::new(),
            undo: None,
            title: String::new(),
            detail: String::new(),
            item: None,
        })
    }
}

fn world() -> World {
    let world = World::with(|| vec![Box::new(Asker::default())]);
    world.call(
        "module_set_enabled",
        json!({"id": "apply", "enabled": true}),
    );
    world
}

fn fill(world: &World) {
    world.connect();
    world.act("about_save", json!({"name": "Sam Carter", "title": "", "place": "", "email": "", "phone": "", "links": []}));
    let job = world.entry("job", "Maplewood", Some("2025-06"));
    world.add(&job, "Import", "Rewrote the invoice import in Go", &["Go"]);
}

fn ask(world: &World, key: &str, job: &str, title: &str, tailor: bool) -> Result<Value, String> {
    let ask = json!({"job": job, "company": "Fieldnote", "title": title, "posting": "A posting.", "tailor": tailor});
    world
        .call_act("apply", "ask", json!({"key": key, "ask": ask}))
        .map_err(|e| e.message)?;
    until(|| {
        GOT.lock()
            .unwrap()
            .iter()
            .find(|g| g.0 == key)
            .map(|g| g.1.clone())
    })
}

#[test]
fn the_offer_says_what_is_missing() {
    let world = world();
    let refused = ask(&world, "missing", "1", "Engineer", true).unwrap_err();
    assert_eq!(refused, "Add your name first.");
    let links = world.call("modules_list", Value::Null)[1]["links"].clone();
    assert_eq!(links[0]["unavailable"], "Add your name first.");
}

#[test]
fn a_tailored_resume_is_handed_over_once_made_and_again_for_the_same_job() {
    let world = world();
    fill(&world);
    world.ai.answer("wants", wants(&[("Go", true)]));
    let got = ask(&world, "first", "14", "Backend Engineer", true).unwrap();
    assert_eq!(got["name"], "Backend Engineer at Fieldnote");
    assert_eq!(
        (&got["general"], &got["why"]),
        (&json!(false), &Value::Null)
    );
    assert!(
        got["text"]
            .as_str()
            .unwrap()
            .contains("Rewrote the invoice import")
    );
    let file = base64::engine::general_purpose::STANDARD
        .decode(got["file"].as_str().unwrap())
        .unwrap();
    assert!(file.starts_with(b"%PDF"));
    let written = world.ai.requests("write").len();
    let again = ask(&world, "again", "14", "Backend Engineer", true).unwrap();
    assert_eq!(again["name"], got["name"]);
    assert_eq!(world.ai.requests("write").len(), written);
    assert_eq!(world.overview()["tailored"][0]["taken"], true);
    let handed = world.recorded("Resume handed to Auto Apply");
    assert_eq!(handed["detail"], "Backend Engineer at Fieldnote");
}

#[test]
fn the_general_one_that_fits_is_handed_over_when_it_cannot_be_tailored() {
    let world = world();
    fill(&world);
    let got = ask(
        &world,
        "plain",
        "15",
        "Machine Learning Engineer (AI)",
        false,
    )
    .unwrap();
    assert_eq!(
        (&got["general"], &got["name"]),
        (&json!(true), &json!("AI/ML Engineer"))
    );
    assert!(got["why"].as_str().unwrap().contains("not asked"));
    // With AI off the general one there is still goes, and a kind with none says why.
    world.call(
        "ai_module_set",
        json!({"module": "resume", "choice": {"use": "off"}}),
    );
    let got = ask(&world, "off", "16", "AI Engineer", true).unwrap();
    assert_eq!(got["name"], "AI/ML Engineer");
    assert!(got["why"].as_str().unwrap().contains("off"), "{got}");
    assert!(ask(&world, "none", "17", "Software Engineer", true).is_err());
}

#[test]
fn a_struck_skill_does_not_go_out_on_a_held_page() {
    let world = world();
    fill(&world);
    let entry = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    world.add(&entry, "Search", "Built search in C++", &["C++"]);
    world.ai.on("write", |request| {
        let mut value = crate::draft(request);
        value["stretched"] = json!([{"name": "Java", "from": "C++", "why": "Close"}]);
        value["skills"] = json!([
            crate::row("Languages", &["C++", "Java"]),
            crate::row("Also", &["Java"])
        ]);
        value["summary"] =
            crate::said("Builds services that hold up. Can take up Java.", &["Java"]);
        value["headline"] = crate::said("Engineer in Go and Java", &["Go", "Java"]);
        Ok(value)
    });
    let got = ask(&world, "held", "31", "Backend Engineer", true).unwrap();
    assert!(got["text"].as_str().unwrap().contains("Java"), "{got}");
    world.act("skill_strike", json!({"name": "Java", "struck": true}));
    let again = ask(&world, "cleaned", "31", "Backend Engineer", true).unwrap();
    let text = again["text"].as_str().unwrap();
    assert!(!text.contains("Java"), "{text}");
    assert!(
        text.contains("Builds services that hold up.") && text.contains("C++"),
        "{text}"
    );
    assert_eq!(again["stretched"], json!([]));
}

#[test]
fn fixes_that_run_out_of_time_leave_the_reviewed_page_to_go() {
    let world = World::hurried(
        || vec![Box::new(Asker::default())],
        Duration::from_secs(8),
        Duration::from_secs(40),
    );
    world.call(
        "module_set_enabled",
        json!({"id": "apply", "enabled": true}),
    );
    fill(&world);
    let held = world.ai.hold("fill");
    let got = ask(&world, "kept", "51", "Backend Engineer", true).unwrap();
    assert_eq!(
        (&got["general"], &got["why"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(world.ai.requests("judge").len(), 1);
    let page = world.overview()["tailored"][0].clone();
    assert_eq!(page["state"], "ready", "{page}");
    assert_eq!(
        world.recorded("Resume made")["detail"],
        "Backend Engineer at Fieldnote"
    );
    held.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn the_asker_hears_each_step_and_cost_and_is_given_the_drawing() {
    let world = world();
    fill(&world);
    world.ai.answer("wants", wants(&[("Go", true)]));
    *world.ai.usd.lock().unwrap() = Some(0.25);
    // A reading that cannot be read was paid for all the same.
    let tries = std::sync::atomic::AtomicU32::new(0);
    world.ai.on("judge", move |_| {
        if tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            return Ok(json!("no"));
        }
        Ok(json!({"remarks": [], "flags": [], "unsupported": []}))
    });
    let got = ask(&world, "told", "61", "Backend Engineer", true).unwrap();
    assert!(got["drawing"].as_str().unwrap().starts_with("<svg"));
    let (steps, spent) = heard("told");
    for step in [
        "Reading what the job wants",
        "Read what the job wants: 1 thing",
        "Writing",
        "1 line written",
        "The reviewer is reading it",
        "Fixing 1 line",
    ] {
        assert!(steps.iter().any(|s| s == step), "{step} not in {steps:?}");
    }
    assert_eq!(
        spent.len(),
        world.ai.asked.lock().unwrap().len(),
        "{spent:?}"
    );
    assert!(spent.iter().all(|&usd| (usd - 0.25).abs() < f64::EPSILON));
    // A page made before cost nothing this time.
    ask(&world, "held again", "61", "Backend Engineer", true).unwrap();
    assert_eq!(heard("held again"), (Vec::new(), Vec::new()));
}

#[test]
fn the_counts_of_fixes_are_of_lines_on_the_page() {
    let world = world();
    fill(&world);
    let job = world.overview()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Far more work than a page takes.
    for n in 1..=40 {
        let did = format!(
            "Ran task {n} for the invoice team, keeping what it had done, saying what went wrong \
             and why, and letting any one day be run again by hand without doing anything over"
        );
        world.add(&job, &format!("Task {n}"), &did, &[]);
    }
    world.ai.on("judge", |request| {
        if crate::marked(request, "changed").is_some() {
            return Ok(json!({"unsupported": []}));
        }
        let flags: Vec<Value> = crate::read(request, "lines")
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["highlight"].is_string())
            .map(|l| json!({"id": l["id"], "why": "Says little"}))
            .collect();
        Ok(json!({"remarks": [], "flags": flags, "unsupported": []}))
    });
    world.ai.on("fill", |request| {
        let lines: Vec<Value> = crate::read(request, "lines")
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                let text = format!("Again, {}", l["text"].as_str().unwrap());
                json!({"id": l["id"], "text": text, "names": []})
            })
            .collect();
        Ok(json!({ "lines": lines }))
    });
    ask(&world, "counted", "63", "Backend Engineer", true).unwrap();

    let review = crate::read(&world.ai.requests("judge")[0], "lines");
    let work = |on_page: bool| {
        review
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["highlight"].is_string() && l["on_page"] == on_page)
            .count()
    };
    assert!(work(false) > 0, "no spare line to leave out of the count");
    let id = world.overview()["tailored"][0]["id"].clone();
    let page = world.page(id.as_str().unwrap());
    let fixed = crate::lines(&page)
        .iter()
        .filter(|l| l.starts_with("Again, "))
        .count();
    let (steps, _) = heard("counted");
    for step in [
        format!("Fixing {} lines", work(true)),
        format!("{fixed} lines fixed"),
    ] {
        assert!(steps.contains(&step), "{step} not in {steps:?}");
    }
}

#[test]
fn the_asker_hears_why_the_general_one_is_made() {
    let world = world();
    fill(&world);
    ask(&world, "fell back", "62", "AI Engineer", false).unwrap();
    let (steps, _) = heard("fell back");
    assert!(
        steps[0].starts_with("Not tailored: A tailored resume was not asked for."),
        "{steps:?}"
    );
    assert!(steps.iter().any(|s| s == "Writing"), "{steps:?}");
}

#[test]
fn when_tailoring_takes_too_long_the_general_one_goes() {
    let world = World::hurried(
        || vec![Box::new(Asker::default())],
        Duration::from_millis(400),
        Duration::from_secs(20),
    );
    world.call(
        "module_set_enabled",
        json!({"id": "apply", "enabled": true}),
    );
    fill(&world);
    let (general, _) = world.general();
    let held = world.ai.hold("wants");
    let got = ask(&world, "slow", "41", "Software Engineer", true).unwrap();
    assert_eq!(got["general"], true);
    assert!(got["why"].as_str().unwrap().contains("too long"), "{got}");
    let page = world.overview()["tailored"][0].clone();
    assert_eq!(page["state"], "failed", "{page} {general}");
    held.store(true, std::sync::atomic::Ordering::SeqCst);
}
