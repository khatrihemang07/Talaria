use std::sync::Mutex;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use talaria_core::{
    AppError, Change, Manifest, Module, ModuleContext, Progress, SettingControl, SettingDef, Take,
};

use crate::{World, cold, is_cold, truth, until, wants};

/// What a posting asks: enough to tailor to.
fn enough() -> Value {
    wants(&[("Go", true), ("Reliability", false), ("Ownership", false)])
}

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
    world.ai.answer("wants", enough());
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
    // Both readings were done.
    assert_eq!(world.ai.requests("judge").len(), 2);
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
    world.ai.answer("wants", enough());
    *world.ai.usd.lock().unwrap() = Some(0.25);
    // A reading that cannot be read was paid for all the same.
    let tries = std::sync::atomic::AtomicU32::new(0);
    world.ai.on("judge", move |request| {
        if tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            return Ok(json!("no"));
        }
        Ok(if is_cold(request) {
            cold(&[])
        } else {
            truth(&[])
        })
    });
    let got = ask(&world, "told", "61", "Backend Engineer", true).unwrap();
    assert!(got["drawing"].as_str().unwrap().starts_with("<svg"));
    let (steps, spent) = heard("told");
    for step in [
        "Reading what the job wants",
        "Read what the job wants: 3 things",
        "Deciding what to argue",
        "Writing",
        "1 line written",
        "Someone new to it is reading it",
        "Rewriting it",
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
fn a_posting_that_says_too_little_gets_the_general_one_and_costs_no_pitch() {
    let world = world();
    fill(&world);
    let (_, general) = world.general();
    assert_eq!(general["state"], "ready");
    let pitched = world.ai.requests("pitch").len();
    // A degree, years and a place say nothing to tailor to.
    let asked = |text: &str| json!({"text": text, "must": true, "word": text, "named": false});
    let mut thin = wants(&[("Go", true), ("Ownership", false)]);
    let others = thin["wants"].as_array_mut().unwrap();
    others.push(asked("3 years of experience"));
    others.push(asked("Bachelor's degree in Computer Science"));
    others.push(asked("Based in Pune"));
    others.push(asked("Remote"));
    world.ai.answer("wants", thin);
    let got = ask(&world, "thin", "63", "Backend Engineer", true).unwrap();
    assert_eq!(got["general"], true);
    assert_eq!(got["why"], "The posting says too little to tailor to.");
    assert_eq!(world.ai.requests("pitch").len(), pitched);
    assert_eq!(world.ai.requests("write").len(), pitched);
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

#[test]
fn artificial_intelligence_and_ai_are_the_same_words_in_a_title() {
    let world = world();
    fill(&world);
    let got = ask(
        &world,
        "spelled out",
        "71",
        "Artificial Intelligence Engineer",
        false,
    )
    .unwrap();
    assert_eq!(got["name"], "AI/ML Engineer");
}
