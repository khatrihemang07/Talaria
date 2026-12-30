//! Resumes from Resume, with a module that answers as Resume does.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::{
    AppError, ErrorCode, Manifest, Module, ModuleContext, OfferWork, Offered, Progress, Tell,
};

use super::{World, answers, ask, did, fill, name, page, until};
use crate::reach::{Brief, Claim, Desk, Halt};
use crate::types::{ApplyBasis, ApplyStop};

const PDF: &[u8] = b"%PDF-1.4\nA page made for the job.";
const TEXT: &str = "Sam Rivers. Built services in Go. Skills: C++, Go, Java.";

/// What the fake Resume says and hears.
#[derive(Default)]
pub(super) struct Shared {
    /// What it was asked, in order.
    asked: Mutex<Vec<Value>>,
    /// Why it cannot answer.
    fails: Mutex<Option<String>>,
    /// Why it has nothing to give at all.
    unready: Mutex<Option<String>>,
    /// The page it hands over is the general one, for this reason.
    general: Mutex<Option<String>>,
    stretched: Mutex<Vec<String>>,
    /// While set, the work does not end.
    holds: AtomicBool,
    /// What the work tells before it is held, and after.
    says: Mutex<Vec<Progress>>,
    says_after: Mutex<Vec<Progress>>,
    /// The drawing of the page it hands over.
    drawing: Mutex<Option<String>>,
}

fn say(tell: &Tell, said: &Mutex<Vec<Progress>>) {
    for progress in said.lock().unwrap().clone() {
        tell.say(progress);
    }
}

pub(super) struct Giver(pub Arc<Shared>);

impl Module for Giver {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "resume",
            name: "Resume",
            description: "A Resume for tests",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: "",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &["resume"],
            takes: &[],
        }
    }

    fn start(&mut self, _ctx: ModuleContext) -> Result<(), AppError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn offer_ready(&self, _offer: &str) -> Result<(), AppError> {
        match self.0.unready.lock().unwrap().clone() {
            Some(why) => Err(AppError::new(ErrorCode::Prerequisite, why)),
            None => Ok(()),
        }
    }

    fn offer(&self, _offer: &str, _to: &str, input: Value) -> Result<OfferWork, AppError> {
        self.offer_ready("resume")?;
        let shared = self.0.clone();
        shared.asked.lock().unwrap().push(input.clone());
        Ok(Box::new(move || {
            let tell = Tell::here();
            say(&tell, &shared.says);
            let until = Instant::now() + Duration::from_secs(15);
            while shared.holds.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            say(&tell, &shared.says_after);
            if let Some(why) = shared.fails.lock().unwrap().clone() {
                return Err(AppError::new(ErrorCode::Ai, why));
            }
            let why = shared.general.lock().unwrap().clone();
            let title = input["title"].as_str().unwrap_or_default();
            let company = input["company"].as_str().unwrap_or_default();
            let answer = json!({
                "name": if why.is_some() { "Backend Engineer".into() } else { format!("{title} at {company}") },
                "file": STANDARD.encode(PDF),
                "text": TEXT,
                "stretched": shared.stretched.lock().unwrap().clone(),
                "general": why.is_some(),
                "why": why,
                "drawing": shared.drawing.lock().unwrap().clone(),
            });
            Ok(Offered::new(answer, || Ok(())))
        }))
    }
}

/// What a session was given.
#[derive(Debug, Clone)]
struct Given {
    file: Option<PathBuf>,
    bytes: Vec<u8>,
    text: String,
}

type Sessions = Arc<Mutex<Vec<Given>>>;

fn given(brief: &Brief) -> Given {
    Given {
        file: brief.resume.clone(),
        bytes: brief
            .resume
            .as_ref()
            .and_then(|f| std::fs::read(f).ok())
            .unwrap_or_default(),
        text: brief.resume_text.clone(),
    }
}

/// Sessions that send, noting what they were given.
fn watching(world: &World) -> Sessions {
    let sessions = Sessions::default();
    let seen = sessions.clone();
    world.attempt(move |brief, desk, _| {
        seen.lock().unwrap().push(given(brief));
        if brief.review && !brief.approved {
            let form = page(desk, "The form");
            desk.answer(form, vec![name()]).unwrap();
            desk.end(Claim::Stopped(ApplyStop::Review, "Ready".into()))
                .unwrap();
        } else {
            fill(desk, vec![name()]);
        }
    });
    sessions
}

impl World {
    /// Resume is on and Auto Apply may use it.
    fn linked(self) -> Self {
        let on = json!({"id": "resume", "enabled": true});
        self.call("module_set_enabled", on).unwrap();
        self.allow(true);
        self
    }

    fn allow(&self, allowed: bool) {
        let setting = json!({"id": "apply", "key": "resumes", "value": allowed});
        self.call("module_setting_set", setting).unwrap();
    }

    /// Ready, without an uploaded resume.
    fn without_upload() -> Self {
        let world = Self::empty();
        world.act("pause", Value::Null);
        world.fact("Full name", "Sam Rivers");
        world
    }

    fn add_with(&self, link: &str, review: bool, tailor: bool, resume: Option<&str>) -> String {
        let input = json!({"links": link, "review": review, "tailor": tailor, "resume": resume, "start": true});
        self.act("add", input);
        self.query("list", json!({}))["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["id"].as_str())
            .max_by_key(|id| id[1..].parse::<u32>().unwrap())
            .unwrap()
            .into()
    }

    fn tailor(&self) -> String {
        let link = "https://jobs.globex.example/roles/backend";
        self.add_with(link, false, true, None)
    }

    fn giver(&self) -> &Shared {
        &self.fake.giver
    }

    fn asked(&self) -> Vec<Value> {
        self.giver().asked.lock().unwrap().clone()
    }

    fn missing(&self) -> Value {
        self.query("list", json!({}))["missing"].clone()
    }
}

#[test]
fn the_link_is_off_at_first_and_nothing_is_asked() {
    let world = World::ready();
    let on = json!({"id": "resume", "enabled": true});
    world.call("module_set_enabled", on).unwrap();
    let settings = world
        .call("module_settings_get", json!({"id": "apply"}))
        .unwrap();
    assert_eq!(settings["resumes"], false);
    let sessions = watching(&world);
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert!(world.asked().is_empty());
    assert!(sessions.lock().unwrap()[0].text.contains("Acme"));
    assert_eq!(world.job(&id)["resume"], "Backend");
    assert_eq!(world.job(&id)["resumeWhy"], Value::Null);
    assert_eq!(world.query("list", json!({}))["tailoring"], false);
}

#[test]
fn a_resume_is_made_for_the_job_kept_and_sent() {
    let world = World::ready().linked();
    let sessions = watching(&world);
    let id = world.tailor();
    until(|| {
        world.query("list", json!({}))["tailoring"]
            .as_bool()?
            .then_some(())
    });
    world.run();
    assert_eq!(world.stop_of(&id), "applied");

    let asked = world.asked();
    assert_eq!(asked.len(), 1);
    let key = asked[0]["job"].as_str().unwrap().to_string();
    assert!(key.starts_with(&id) && key.len() > id.len(), "{key}");
    assert_eq!(asked[0]["company"], "globex");
    assert_eq!(asked[0]["title"], "backend");
    assert_eq!(asked[0]["tailor"], true);
    assert_eq!(
        asked[0]["posting"],
        "globex hires. You need 8 years of experience."
    );
    assert_eq!(asked[0].as_object().unwrap().len(), 5);

    let session = sessions.lock().unwrap()[0].clone();
    assert_eq!(session.bytes, PDF);
    assert_eq!(session.text, TEXT);
    let file = session.file.unwrap();
    assert!(file.starts_with(world.dir.path()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let job = world.job(&id);
    assert_eq!(job["resume"], "Tailored for this job");
    assert_eq!(job["resumeWhy"], Value::Null);
    assert_eq!(job["resumeFile"], true);
    assert!(did(&job).contains("Making the resume"));
}

#[test]
fn a_general_one_is_named_and_says_why_only_when_tailoring_was_wanted() {
    let world = World::ready().linked();
    *world.giver().general.lock().unwrap() = Some("The page could not be written.".into());
    let wanted = world.tailor();
    let link = "https://jobs.initech.example/roles/backend";
    let unwanted = world.add_with(link, false, false, None);
    world.run();
    world.over(&unwanted);
    let job = world.over(&wanted);
    assert_eq!(job["resume"], "Backend Engineer");
    assert_eq!(
        job["resumeWhy"],
        "Not tailored. The page could not be written."
    );
    let job = world.job(&unwanted);
    assert_eq!(job["resume"], "Backend Engineer");
    assert_eq!(job["resumeWhy"], Value::Null);
    assert_eq!(world.asked()[1]["tailor"], false);
}

/// Resume could only give the general one, and the job was tried with it. Gives the job.
fn sent_general(world: &World) -> String {
    *world.giver().general.lock().unwrap() = Some("Claude took too long.".into());
    let link = "https://jobs.globex.example/roles/backend";
    let id = world.add_with(link, true, true, None);
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    assert_eq!(world.job(&id)["resume"], "Backend Engineer");
    *world.giver().general.lock().unwrap() = None;
    id
}

#[test]
fn trying_again_tailors_where_tailoring_failed() {
    let world = World::ready().linked();
    let _sessions = watching(&world);
    let id = sent_general(&world);
    world.act("try_again", json!({"id": id}));
    until(|| (world.asked().len() == 2).then_some(()));
    until(|| (world.job(&id)["resume"] == "Tailored for this job").then_some(()));
}

#[test]
fn a_form_that_was_approved_goes_with_the_general_one_it_was_seen_with() {
    let world = World::ready().linked();
    let _sessions = watching(&world);
    let id = sent_general(&world);
    world.act("send", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
    assert_eq!(world.asked().len(), 1);
    assert_eq!(world.job(&id)["resume"], "Backend Engineer");
}

/// The job's own page is a form: it says nothing of the job. Resume hands over the general one
/// when it is not asked to tailor.
fn without_description(world: &World) {
    *world.fake.read.lock().unwrap() = Arc::new(|brief| crate::reach::Posting {
        describes: false,
        ..super::posting(brief)
    });
    *world.giver().general.lock().unwrap() = Some("A tailored resume was not asked for.".into());
}

const NO_DESCRIPTION: &str = "Not tailored. The page has no job description.";

#[test]
fn a_job_with_no_description_is_tailored_to_nothing_and_says_so() {
    let world = World::ready().linked();
    let _sessions = watching(&world);
    without_description(&world);
    let link = "https://jobs.globex.example/roles/backend";
    let wanted = world.add_with(link, true, true, None);
    let unwanted = world.add_with(
        "https://jobs.initech.example/roles/backend",
        true,
        false,
        None,
    );
    world.run();
    assert_eq!(world.stop_of(&unwanted), "review");
    assert_eq!(world.stop_of(&wanted), "review");
    assert_eq!(world.asked()[0]["tailor"], false);
    assert_eq!(world.job(&wanted)["resumeWhy"], NO_DESCRIPTION);
    assert_eq!(world.job(&unwanted)["resumeWhy"], Value::Null);

    // The posting is not read again, and it is still known to say nothing.
    world.act("try_again", json!({"id": wanted}));
    until(|| (world.asked().len() == 3).then_some(()));
    assert_eq!(world.asked()[2]["tailor"], false);
    until(|| (world.job(&wanted)["resumeWhy"] == NO_DESCRIPTION).then_some(()));
}

#[test]
fn a_company_page_that_describes_the_job_turns_tailoring_on_again() {
    let world = World::ready().linked();
    without_description(&world);
    world.attempt(|_, desk, _| {
        let own = "https://careers.umbra.example/roles/backend";
        if desk.wants_version(own) {
            desk.version(crate::reach::Posting {
                description: "Umbra needs services kept running.".into(),
                reading: Some(crate::reading::Reading::default()),
                same_job: true,
                describes: true,
                ..Default::default()
            });
        }
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Review, "Ready".into()))
            .unwrap();
    });
    // The first version must be a reading for the company's to lead it.
    let read = world.fake.read.lock().unwrap().clone();
    *world.fake.read.lock().unwrap() = Arc::new(move |brief| crate::reach::Posting {
        reading: Some(crate::reading::Reading {
            site: "linkedin.example".into(),
            ..Default::default()
        }),
        ..read(brief)
    });
    let link = "https://www.linkedin.example/jobs/view/1";
    let id = world.add_with(link, true, true, None);
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    assert_eq!(world.asked()[0]["tailor"], false);
    *world.giver().general.lock().unwrap() = None;
    world.act("try_again", json!({"id": id}));
    until(|| (world.asked().len() == 2).then_some(()));
    assert_eq!(world.asked()[1]["tailor"], true);
    assert_eq!(
        world.asked()[1]["posting"],
        "Umbra needs services kept running."
    );
    until(|| (world.job(&id)["resume"] == "Tailored for this job").then_some(()));
}

#[test]
fn a_resume_the_user_chose_is_used_and_resume_is_not_asked() {
    let world = World::ready().linked();
    let sessions = watching(&world);
    let chosen = world.query("profile", Value::Null)["resumes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let link = "https://jobs.globex.example/roles/backend";
    let id = world.add_with(link, false, true, Some(&chosen));
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert!(world.asked().is_empty());
    assert!(sessions.lock().unwrap()[0].text.contains("Acme"));
}

#[test]
fn an_uploaded_resume_is_not_demanded_while_resume_can_give_one() {
    let world = World::without_upload();
    assert_eq!(world.missing(), json!(["resume"]));
    let world = world.linked();
    until(|| (world.missing() == json!([])).then_some(()));
    *world.giver().unready.lock().unwrap() = Some("Add your name first.".into());
    // Looked at again when the queue wakes.
    world.act("resume", Value::Null);
    until(|| (world.missing() == json!(["resume"])).then_some(()));
    *world.giver().unready.lock().unwrap() = None;
    let id = world.tailor();
    assert_eq!(world.stop_of(&id), "applied");
}

#[test]
fn when_resume_cannot_answer_an_uploaded_one_goes_and_the_job_says_why() {
    let world = World::ready().linked();
    *world.giver().fails.lock().unwrap() = Some("Claude is over its limit.".into());
    let sessions = watching(&world);
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert!(sessions.lock().unwrap()[0].text.contains("Acme"));
    let job = world.job(&id);
    assert_eq!(job["resume"], "Backend");
    assert_eq!(
        job["resumeWhy"],
        "Resume could not give one. Claude is over its limit."
    );
}

#[test]
fn a_resume_that_is_off_or_too_slow_is_done_without() {
    let world = World::ready().linked();
    world
        .call(
            "module_set_enabled",
            json!({"id": "resume", "enabled": false}),
        )
        .unwrap();
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(
        world.job(&id)["resumeWhy"],
        "Resume could not give one. Resume is turned off."
    );

    let mut world = World::ready().linked();
    *world.fake.patience.lock().unwrap() = Duration::from_millis(100);
    world.giver().holds.store(true, Ordering::SeqCst);
    world.restart();
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    world.giver().holds.store(false, Ordering::SeqCst);
    assert_eq!(
        world.job(&id)["resumeWhy"],
        "Resume could not give one. Resume took too long to answer."
    );
}

#[test]
fn with_no_resume_at_all_the_job_stops_and_says_what_to_do() {
    let world = World::without_upload().linked();
    *world.giver().fails.lock().unwrap() = Some("Claude is over its limit.".into());
    let sessions = watching(&world);
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "trouble");
    assert_eq!(
        world.job(&id)["row"]["line"],
        "Claude is over its limit. Add a resume in Auto Apply, or try again."
    );
    assert!(sessions.lock().unwrap().is_empty());
    *world.giver().fails.lock().unwrap() = None;
    world.act("try_again", json!({"id": id}));
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(world.job(&id)["resumeWhy"], Value::Null);
}

#[test]
fn a_posting_outside_the_limits_asks_for_nothing() {
    let world = World::ready().linked();
    let limits =
        json!({"maxYears": null, "places": ["France"], "remote": true, "graduationYear": null});
    world.act("limits_save", limits);
    *world.fake.read.lock().unwrap() = Arc::new(|brief| crate::reach::Posting {
        country: "India".into(),
        ..super::posting(brief)
    });
    let id = world.tailor();
    world.run();
    assert_eq!(world.stop_of(&id), "not_eligible");
    assert!(world.asked().is_empty());
}

#[test]
fn a_later_attempt_and_an_approval_send_the_same_file() {
    let world = World::ready().linked();
    let sessions = watching(&world);
    let link = "https://jobs.globex.example/roles/backend";
    let id = world.add_with(link, true, true, None);
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    assert_eq!(world.job(&id)["resume"], "Tailored for this job");
    world.act("send", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
    assert_eq!(world.asked().len(), 1);
    let sessions = sessions.lock().unwrap();
    assert_eq!(sessions[0].file, sessions[1].file);
    assert_eq!(sessions[1].bytes, PDF);
}

#[test]
fn what_was_approved_with_an_uploaded_one_is_sent_with_it() {
    let world = World::ready().linked();
    *world.giver().fails.lock().unwrap() = Some("Not now.".into());
    let sessions = watching(&world);
    let link = "https://jobs.globex.example/roles/backend";
    let id = world.add_with(link, true, true, None);
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    *world.giver().fails.lock().unwrap() = None;
    world.act("send", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
    assert_eq!(world.asked().len(), 1);
    let sessions = sessions.lock().unwrap();
    assert_eq!(sessions[0].file, sessions[1].file);
}

/// A job whose resume is being made and stays so.
fn making(world: &World) -> String {
    world.giver().holds.store(true, Ordering::SeqCst);
    let id = world.tailor();
    world.run();
    until(|| (world.job(&id)["row"]["line"] == "Making the resume").then_some(()));
    until(|| (!world.asked().is_empty()).then_some(()));
    id
}

#[test]
fn live_says_resume_is_writing_while_it_does() {
    let world = World::ready().linked();
    let id = making(&world);
    assert_eq!(world.query("live", Value::Null)["busy"]["what"], "resume");
    world.giver().holds.store(false, Ordering::SeqCst);
    assert_eq!(world.stop_of(&id), "applied");
}

fn step(text: &str) -> Progress {
    Progress::Step(text.into())
}

fn about(usd: &Value, expected: f64) {
    let usd = usd.as_f64().expect("a figure");
    assert!((usd - expected).abs() < 1e-9, "{usd} is not {expected}");
}

/// The words of what the live view says was done.
fn told(world: &World) -> Vec<String> {
    world.query("live", Value::Null)["doing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["text"].as_str().unwrap().to_string())
        .collect()
}

/// A held job whose resume has told two steps and spent twice.
fn writing(world: &World) -> String {
    *world.giver().says.lock().unwrap() = vec![
        step("Writing the resume"),
        Progress::Spent(0.25),
        step("21 lines written"),
        Progress::Spent(0.5),
    ];
    world.giver().holds.store(true, Ordering::SeqCst);
    let id = world.tailor();
    world.run();
    until(|| {
        let told = told(world);
        told.contains(&"21 lines written".to_string()).then_some(())
    });
    until(|| (world.query("live", Value::Null)["usd"] == 0.75).then_some(()));
    id
}

#[test]
fn what_resume_does_and_spends_shows_as_it_happens_and_stays_on_the_job() {
    let world = World::ready().linked();
    let id = writing(&world);
    let steps = told(&world);
    assert_eq!(
        steps,
        [
            "Making the resume",
            "Writing the resume",
            "21 lines written"
        ]
    );
    about(&world.job(&id)["row"]["usd"], 0.75);
    assert_eq!(world.query("live", Value::Null)["busy"]["what"], "resume");

    world.giver().holds.store(false, Ordering::SeqCst);
    let job = world.over(&id);
    about(&job["row"]["usd"], 0.75);
    about(&job["attempts"][0]["usd"], 0.75);
    assert_eq!(
        job["costs"],
        json!([{"on": "resume", "usd": 0.75, "again": 0.0}])
    );
    assert!(did(&job).contains("21 lines written"), "{}", did(&job));
}

#[test]
fn what_resume_spends_after_the_job_was_stopped_is_still_paid_for_on_it() {
    let world = World::ready().linked();
    let id = writing(&world);
    *world.giver().says_after.lock().unwrap() = vec![step("2 lines fixed"), Progress::Spent(0.1)];
    world.act("stop", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "ready").then_some(()));
    world.giver().holds.store(false, Ordering::SeqCst);
    until(|| {
        let usd = world.job(&id)["row"]["usd"].as_f64()?;
        (usd > 0.8).then_some(())
    });
    let job = world.job(&id);
    about(&job["row"]["usd"], 0.85);
    about(&job["attempts"][0]["usd"], 0.85);
    assert!(!did(&job).contains("2 lines fixed"), "{}", did(&job));
}

#[test]
fn what_resume_spends_counts_when_the_queue_is_paused_and_when_it_fails() {
    let world = World::ready().linked();
    let id = writing(&world);
    world.act("pause", Value::Null);
    until(|| (world.job(&id)["row"]["state"] == "queued").then_some(()));
    about(&world.job(&id)["row"]["usd"], 0.75);

    let world = World::ready().linked();
    *world.giver().says.lock().unwrap() = vec![Progress::Spent(0.25)];
    *world.giver().fails.lock().unwrap() = Some("Claude is over its limit.".into());
    let id = world.tailor();
    world.run();
    about(&world.over(&id)["row"]["usd"], 0.25);
}

const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#;

#[test]
fn the_drawing_of_the_page_is_kept_with_the_job_and_shown() {
    let world = World::ready().linked();
    *world.giver().drawing.lock().unwrap() = Some(DRAWING.into());
    let door = Arc::new(AtomicBool::new(false));
    let open = door.clone();
    world.attempt(move |_, desk, halt| {
        while !open.load(Ordering::SeqCst) && !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
        fill(desk, vec![name()]);
    });
    let id = world.tailor();
    world.run();
    until(|| {
        let live = world.query("live", Value::Null);
        (live["resumeDrawing"] == true).then_some(())
    });
    door.store(true, Ordering::SeqCst);
    let job = world.over(&id);
    assert_eq!(job["resumeDrawing"], true);
    let drawing = world.query("resume_drawing", json!({"id": id}));
    assert_eq!(drawing["svg"], DRAWING);
}

#[test]
fn a_drawing_that_is_none_or_no_picture_is_not_kept() {
    for drawing in [None, Some("<html><script>1</script></html>".to_string())] {
        let world = World::ready().linked();
        *world.giver().drawing.lock().unwrap() = drawing;
        let id = world.tailor();
        world.run();
        let job = world.over(&id);
        assert_eq!(job["resume"], "Tailored for this job");
        assert_eq!(job["resumeDrawing"], false);
        let params = json!({"module": "apply", "name": "resume_drawing", "input": {"id": id}});
        assert!(world.call("module_query", params).is_err());
    }
}

#[test]
fn after_a_crash_it_is_asked_again_for_the_same_job() {
    let mut world = World::ready().linked();
    let id = making(&world);
    world.restart();
    until(|| (world.asked().len() == 2).then_some(()));
    world.giver().holds.store(false, Ordering::SeqCst);
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(world.asked()[0], world.asked()[1]);
}

#[test]
fn pausing_stops_the_wait_and_the_job_goes_back_in_the_queue() {
    let world = World::ready().linked();
    let id = making(&world);
    world.act("pause", Value::Null);
    until(|| (world.job(&id)["row"]["state"] == "queued").then_some(()));
    assert!(world.fake.ran.lock().unwrap().is_empty());
    world.giver().holds.store(false, Ordering::SeqCst);
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
}

#[test]
fn turning_the_link_off_stops_the_wait_and_the_uploaded_one_goes() {
    let world = World::ready().linked();
    let id = making(&world);
    world.allow(false);
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(world.job(&id)["resume"], "Backend");
    world.giver().holds.store(false, Ordering::SeqCst);
}

#[test]
fn a_job_given_up_on_stops_waiting_at_once() {
    let world = World::ready().linked();
    let id = making(&world);
    world.act("not_applying", json!({"id": id}));
    // The next job gets its turn although Resume still has not answered the first.
    let chosen = world.query("profile", Value::Null)["resumes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let link = "https://jobs.initech.example/roles/backend";
    let next = world.add_with(link, false, false, Some(&chosen));
    assert_eq!(world.stop_of(&next), "applied");
    assert_eq!(world.fake.ran.lock().unwrap().len(), 1);
    world.giver().holds.store(false, Ordering::SeqCst);
}

#[test]
fn the_resume_that_goes_can_be_opened_without_being_recorded() {
    let world = World::ready().linked();
    let id = world.tailor();
    world.run();
    world.over(&id);
    let outcome = world.act("resume_open", json!({"id": id}));
    assert_eq!(outcome["message"], "Opening the resume.");
    let home = world.call("home", Value::Null).unwrap();
    assert!(!home["activity"].to_string().contains("Opened"));
}

#[test]
fn a_stretched_skill_is_never_claimed_without_the_profile() {
    let world = World::ready().linked();
    world.fact("Java coursework", "One course, no work experience");
    world.fact("C++ experience", "2 years");
    *world.giver().stretched.lock().unwrap() = vec!["Rust".into(), "Kotlin".into(), "Scala".into()];
    let notes = Arc::new(Mutex::new(Vec::new()));
    let kept = notes.clone();
    world.fact("Kotlin experience", "0 years");
    world.attempt(move |brief: &Brief, desk: &dyn Desk, _: &Halt| {
        assert_eq!(brief.stretched, ["Rust", "Kotlin", "Scala"]);
        let told = crate::session::prompt(brief, None);
        assert!(told.contains("Stretched skills: Rust, Kotlin, Scala."));
        let form = page(desk, "The form");
        let skill = |question: &str, value: &str, basis| ask(question, Some(value), basis);
        let supported = ApplyBasis::Supported;
        let default = ApplyBasis::Default;
        let proposed = vec![
            name(),
            // Kept.
            skill("Are you willing to work with Scala?", "Yes", default),
            skill("Skills", "C++, Go, Rust", supported),
            skill("Years of experience with Rustic tooling", "1", supported),
            skill("Years of Kotlin experience", "0", ApplyBasis::Stated),
            // Asked.
            skill("How many years of Rust do you have?", "2", supported),
            skill("Have you used Rust?", "Yes", default),
            skill("Rate your Rust", "Advanced", supported),
            skill(
                "Which languages have you worked with?",
                "C++\nRust",
                supported,
            ),
            skill("Your Rust level", "Intermediate", ApplyBasis::Stated),
        ];
        kept.lock()
            .unwrap()
            .extend(desk.answer(form, proposed).unwrap());
        let essay = "I have spent a long while on services and I have used Rust in production \
                     for payment systems, which is why the work your team does appeals to me so \
                     much and why I want it.";
        let long = ask("Tell us about yourself", Some(essay), supported);
        kept.lock()
            .unwrap()
            .extend(desk.answer(form, vec![long]).unwrap());
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = world.tailor();
    world.run();
    let job = world.over(&id);
    let given = answers(&job);
    let kept: Vec<&str> = given
        .iter()
        .map(|a| a["question"].as_str().unwrap())
        .collect();
    assert_eq!(
        kept,
        [
            "Full name",
            "Are you willing to work with Scala?",
            "Skills",
            "Years of experience with Rustic tooling",
            "Years of Kotlin experience",
        ]
    );
    let open: Vec<&str> = job["open"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(
        open,
        [
            "How many years of Rust do you have?",
            "Have you used Rust?",
            "Rate your Rust",
            "Which languages have you worked with?",
            "Your Rust level",
            "Tell us about yourself",
        ]
    );
    let notes = notes.lock().unwrap().join(" ");
    assert!(notes.contains("Rust"), "{notes}");

    // Asked once, and remembered for the next job.
    world.act("pause", Value::Null);
    let question = world
        .questions()
        .into_iter()
        .find(|q| q["question"] == "Have you used Rust?")
        .unwrap();
    world.answer(&question, "No");
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let used = ask("Have you used Rust?", Some("No"), ApplyBasis::Stated);
        assert!(desk.answer(form, vec![name(), used]).unwrap().is_empty());
        fill(desk, vec![name()]);
    });
    let link = "https://jobs.initech.example/roles/backend";
    let next = world.add_with(link, false, true, None);
    world.run();
    assert_eq!(world.stop_of(&next), "applied");
}

#[test]
fn every_stretched_skill_an_answer_names_needs_the_profile() {
    let world = World::ready().linked();
    world.fact("Rust experience", "2 years");
    *world.giver().stretched.lock().unwrap() = vec!["Rust".into(), "Scala".into()];
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let proposed = vec![
            name(),
            // Stated for both it names, or only Rust.
            ask("Years of Rust?", Some("2"), ApplyBasis::Stated),
            ask("Years of Rust and Scala?", Some("2"), ApplyBasis::Stated),
        ];
        desk.answer(form, proposed).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = world.tailor();
    world.run();
    let job = world.over(&id);
    let open: Vec<&str> = job["open"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(open, ["Years of Rust and Scala?"]);
}

#[test]
fn knowing_a_stretched_skill_is_claiming_it() {
    let world = World::ready().linked();
    *world.giver().stretched.lock().unwrap() = vec!["Rust".into()];
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let mut proposed = vec![name()];
        for (n, said) in [
            "I know Rust",
            "Rust is well known to me",
            "my knowledge of Rust is deep",
            "I write with fluency in Rust",
            "my expertise is Rust",
        ]
        .iter()
        .enumerate()
        {
            let essay = format!(
                "I have spent a long while on services of many kinds and {said}, which is why the \
                 work your team does appeals to me so much and why I want to join it."
            );
            let question = format!("Tell us about yourself {n}");
            proposed.push(ask(&question, Some(&essay), ApplyBasis::Supported));
        }
        desk.answer(form, proposed).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = world.tailor();
    world.run();
    let job = world.over(&id);
    assert_eq!(job["open"].as_array().unwrap().len(), 5, "{}", job["open"]);
}
