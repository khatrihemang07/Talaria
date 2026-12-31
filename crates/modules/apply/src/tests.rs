//! Auto Apply through the API and the desk, with a browser and AI that do what a test says.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use talaria_core::{AppError, Caller, Device, Engine, ErrorCode, Now, Platform, api};

use crate::messages::{Heard, Intent, Meant};
use crate::reach::{Brief, Claim, Desk, Gate, Halt, Posting, Proposed, Reach, Ruling, Seen};
use crate::types::{ApplyBasis, ApplyMissing, ApplyStop};
use crate::{Apply, Clock, Setup};

mod closed;
mod costs;
mod desk;
mod fixes;
mod heard;
mod listing;
mod live;
mod messages;
mod resumes;

/// Saturday 26 December 2026, 10:20, on a clock without a time zone.
const NOW: i64 = 1_798_280_400;
const WORDS: &str = "Thank you for applying. Your application has been received.";
/// A password and an answer that must never turn up where they should not.
const PASSWORD: &str = "Zebra@secret-77";
const SECRET: &str = "giraffe-9000-answer";

fn local(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400) + 719_468;
    let rest = seconds.rem_euclid(86_400);
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{date:02}T{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

type Attempt = dyn Fn(&Brief, &dyn Desk, &Halt) + Send + Sync;
type Read = dyn Fn(&Brief) -> Posting + Send + Sync;

type Means = dyn Fn(&Heard) -> Result<Meant, AppError> + Send + Sync;
type Explains = dyn Fn(&Heard) -> Result<String, AppError> + Send + Sync;

/// The thread, how many reads of its clock to let by, and what then happens.
type Meanwhile = (std::thread::ThreadId, u32, Box<dyn FnOnce() + Send>);

struct Fake {
    read: Mutex<Arc<Read>>,
    attempt: Mutex<Arc<Attempt>>,
    lacks: Mutex<Vec<ApplyMissing>>,
    closed: Mutex<Vec<String>>,
    told: Mutex<Vec<String>>,
    ran: Mutex<Vec<String>>,
    now: Arc<AtomicI64>,
    /// What the next attempts come back with.
    faults: Mutex<VecDeque<AppError>>,
    /// Resume, as it answers.
    giver: Arc<resumes::Shared>,
    /// Mail, as it answers.
    mailbox: Arc<heard::Shared>,
    /// Run once, the next time this thread reads the clock: something that happens between
    /// two steps of an act.
    meanwhile: Mutex<Option<Meanwhile>>,
    /// The desk of every attempt, so that a test can speak for one that is over.
    desks: Mutex<Vec<Arc<dyn Desk>>>,
    /// What an old job's text is cleaned into, and the texts that were given.
    cleans: Mutex<Option<crate::reading::Reading>>,
    cleaned: Mutex<Vec<String>>,
    /// How long Resume is waited for.
    patience: Mutex<Duration>,
    /// What AI says a message means, whatever it says, and what it answers about a job.
    means: Mutex<Arc<Means>>,
    explains: Mutex<Arc<Explains>>,
    /// Every request made about a message.
    heard: Mutex<Vec<Heard>>,
}

impl Fake {
    fn fault(&self) -> Result<(), AppError> {
        self.faults.lock().unwrap().pop_front().map_or(Ok(()), Err)
    }
}

/// Every page of a job's attempts, oldest first.
fn pages(job: &Value) -> Vec<Value> {
    let attempts = job["attempts"].as_array().unwrap().iter().rev();
    attempts
        .flat_map(|a| a["pages"].as_array().unwrap().clone())
        .collect()
}

/// The latest answer to each question over every page, in the order first given.
fn given_answers(job: &Value, consent: bool) -> Vec<Value> {
    let mut found: Vec<Value> = Vec::new();
    for page in pages(job) {
        for answer in page["answers"].as_array().unwrap() {
            if answer["consent"] != consent {
                continue;
            }
            match found
                .iter_mut()
                .find(|a| a["question"] == answer["question"])
            {
                Some(old) => *old = answer.clone(),
                None => found.push(answer.clone()),
            }
        }
    }
    found
}

fn answers(job: &Value) -> Vec<Value> {
    given_answers(job, false)
}

fn consents(job: &Value) -> Vec<String> {
    let ticked = given_answers(job, true);
    ticked
        .iter()
        .map(|a| a["question"].as_str().unwrap().to_string())
        .collect()
}

/// Everything the job's attempts did, as one text.
fn did(job: &Value) -> String {
    let doing: Vec<Value> = pages(job).iter().map(|p| p["doing"].clone()).collect();
    Value::from(doing).to_string()
}

/// The company and title a link such as `https://jobs.globex.example/roles/backend` names.
fn posting(brief: &Brief) -> Posting {
    let link = &brief.link;
    let company = link.split('.').nth(1).unwrap_or("globex");
    let title = link.rsplit('/').next().unwrap_or("engineer");
    Posting {
        title: title.into(),
        company: company.into(),
        place: "Pune, India".into(),
        description: format!("{company} hires. You need 8 years of experience."),
        describes: true,
        ..Posting::default()
    }
}

impl Reach for Fake {
    fn missing(&self) -> Vec<ApplyMissing> {
        self.lacks.lock().unwrap().clone()
    }

    fn read(&self, brief: &Brief, _: &dyn Desk, _halt: &Halt) -> Result<Posting, AppError> {
        let read = self.read.lock().unwrap().clone();
        Ok(read(brief))
    }

    fn clean(&self, brief: &Brief, _: &Halt) -> Result<Option<Posting>, AppError> {
        let Some(reading) = self.cleans.lock().unwrap().clone() else {
            return Ok(None);
        };
        self.cleaned.lock().unwrap().push(brief.description.clone());
        Ok(Some(Posting {
            reading: Some(reading),
            usd: Some(0.02),
            ..Posting::default()
        }))
    }

    fn attempt(&self, brief: &Brief, desk: Arc<dyn Desk>, halt: &Halt) -> Result<(), AppError> {
        self.ran.lock().unwrap().push(brief.link.clone());
        let attempt = self.attempt.lock().unwrap().clone();
        self.desks.lock().unwrap().push(desk.clone());
        attempt(brief, desk.as_ref(), halt);
        self.fault()
    }

    fn understand(&self, heard: &Heard, _: &Halt) -> Result<Meant, AppError> {
        self.heard.lock().unwrap().push(heard.clone());
        let means = self.means.lock().unwrap().clone();
        means(heard)
    }

    fn explain(&self, heard: &Heard, _: &Halt) -> Result<String, AppError> {
        self.heard.lock().unwrap().push(heard.clone());
        let explains = self.explains.lock().unwrap().clone();
        explains(heard)
    }

    fn show(&self, _space: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn close(&self, space: &str) {
        // Without the letters that are its own.
        let space = space.rsplit_once('-').map_or(space, |(name, _)| name);
        self.closed.lock().unwrap().push(space.into());
    }
}

struct World {
    dir: tempfile::TempDir,
    fake: Arc<Fake>,
    engine: Option<Engine>,
}

fn setup(fake: &Arc<Fake>) -> Setup {
    let tell = fake.clone();
    let patience = *fake.patience.lock().unwrap();
    Setup::given(
        fake.clone(),
        Clock {
            now: {
                let fake = fake.clone();
                Arc::new(move || {
                    let due = fake.meanwhile.lock().unwrap().take_if(|(thread, skip, _)| {
                        let mine = *thread == std::thread::current().id();
                        if mine && *skip > 0 {
                            *skip -= 1;
                            return false;
                        }
                        mine
                    });
                    if let Some((.., happens)) = due {
                        happens();
                    }
                    fake.now.load(Ordering::SeqCst)
                })
            },
            local: Arc::new(local),
        },
        Arc::new(move |_, line| tell.told.lock().unwrap().push(line.into())),
        Arc::new(|path: &Path| {
            let data = fs::read(path).map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&data).into_owned();
            Ok(text.split_once('\n').map_or("", |(_, t)| t).into())
        }),
    )
    .resume_wait(patience)
}

fn open(dir: &Path, fake: &Arc<Fake>) -> Engine {
    let device = Device {
        version: "0".into(),
        sandbox: false,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: std::collections::BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let apply = Apply::new(setup(fake));
    let resume = resumes::Giver(fake.giver.clone());
    let mail = heard::Mailbox(fake.mailbox.clone());
    let modules: Vec<Box<dyn talaria_core::Module>> =
        vec![Box::new(apply), Box::new(resume), Box::new(mail)];
    Engine::new(dir, modules, device).unwrap()
}

/// Looks again until there is something to see.
fn until<T>(look: impl FnMut() -> Option<T>) -> T {
    until_every(Duration::from_millis(5), look)
}

/// The same for what costs much to look at: looking too often would hold up what is waited for.
/// Only a hang reaches the limit.
fn until_every<T>(pause: Duration, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_mins(2);
    loop {
        if let Some(seen) = look() {
            return seen;
        }
        assert!(Instant::now() < end, "nothing happened");
        std::thread::sleep(pause);
    }
}

fn ask(question: &str, value: Option<&str>, basis: ApplyBasis) -> Proposed {
    Proposed {
        question: question.into(),
        options: Vec::new(),
        many: false,
        required: true,
        value: value.map(Into::into),
        basis,
        reason: None,
        consent: false,
    }
}

fn page(desk: &dyn Desk, text: &str) -> u32 {
    desk.seen(Seen {
        address: "https://jobs.globex.example/apply".into(),
        title: "Form".into(),
        text: text.into(),
        picture: vec![1, 2, 3],
        ..Seen::default()
    })
    .unwrap()
}

/// Fills the form with `proposed` and sends it, or stops for what is open.
fn fill(desk: &dyn Desk, proposed: Vec<Proposed>) -> (Vec<String>, Gate) {
    let form = page(desk, "The form");
    let notes = desk.answer(form, proposed).unwrap();
    let gate = desk.click(form, "Submit application", false).unwrap();
    if gate == Gate::Go {
        page(desk, WORDS);
        assert_eq!(
            desk.end(Claim::Applied(WORDS.into())).unwrap(),
            Ruling::Over
        );
    } else {
        let claim = Claim::Stopped(ApplyStop::Questions, String::new());
        desk.end(claim).unwrap();
    }
    (notes, gate)
}

fn name() -> Proposed {
    ask("Full name", Some("Sam Rivers"), ApplyBasis::Stated)
}

impl World {
    /// A module with nothing in it yet.
    fn empty() -> Self {
        let fake = Arc::new(Fake {
            read: Mutex::new(Arc::new(posting)),
            attempt: Mutex::new(Arc::new(|_: &Brief, desk: &dyn Desk, _: &Halt| {
                fill(desk, vec![name()]);
            })),
            lacks: Mutex::default(),
            closed: Mutex::default(),
            told: Mutex::default(),
            ran: Mutex::default(),
            now: Arc::new(AtomicI64::new(NOW)),
            faults: Mutex::default(),
            giver: Arc::default(),
            mailbox: Arc::default(),
            meanwhile: Mutex::default(),
            desks: Mutex::default(),
            cleans: Mutex::default(),
            cleaned: Mutex::default(),
            patience: Mutex::new(Duration::from_mins(10)),
            means: Mutex::new(Arc::new(|heard: &Heard| {
                Ok(Meant {
                    intent: Intent::GoOn,
                    quote: heard.message.clone(),
                    reply: String::new(),
                })
            })),
            explains: Mutex::new(Arc::new(|_: &Heard| Ok("It is so.".into()))),
            heard: Mutex::default(),
        });
        let dir = tempfile::tempdir().unwrap();
        let engine = open(dir.path(), &fake);
        let params = json!({"id": "apply", "enabled": true});
        api::dispatch(
            &engine,
            &Caller::here(&engine),
            "module_set_enabled",
            params,
        )
        .unwrap();
        Self {
            dir,
            fake,
            engine: Some(engine),
        }
    }

    /// With a profile and a resume, paused so that a test can set the scene.
    fn ready() -> Self {
        let world = Self::empty();
        world.act("pause", Value::Null);
        for (name, value) in [
            ("Full name", "Sam Rivers"),
            ("Notice period", "30 days"),
            (
                "Experience",
                "1.5 years, full-time work only. Whole numbers only: 1",
            ),
        ] {
            world.fact(name, value);
        }
        let pdf = STANDARD.encode("%PDF-1.4\nSam built services in Go at Acme.");
        world.act(
            "resume_add",
            json!({"name": "Backend", "about": "backend", "data": pdf}),
        );
        world
    }

    fn attempt(&self, attempt: impl Fn(&Brief, &dyn Desk, &Halt) + Send + Sync + 'static) {
        *self.fake.attempt.lock().unwrap() = Arc::new(attempt);
    }

    fn engine(&self) -> &Engine {
        self.engine.as_ref().unwrap()
    }

    /// Quits or crashes, and starts again on the same data.
    fn restart(&mut self) {
        self.engine = None;
        self.engine = Some(open(self.dir.path(), &self.fake));
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        api::dispatch(self.engine(), &Caller::here(self.engine()), method, params)
    }

    fn try_act(&self, name: &str, input: Value) -> Result<Value, AppError> {
        let params = json!({"module": "apply", "name": name, "input": input});
        self.call("module_act", params)
    }

    fn act(&self, name: &str, input: Value) -> Value {
        self.try_act(name, input).unwrap()
    }

    fn query(&self, name: &str, input: Value) -> Value {
        let params = json!({"module": "apply", "name": name, "input": input});
        self.call("module_query", params).unwrap()
    }

    fn fact(&self, name: &str, value: &str) -> Value {
        let input =
            json!({"id": null, "name": name, "value": value, "group": "g", "company": null});
        self.act("fact_save", input)
    }

    /// Adds a job and returns its id.
    fn add(&self, company: &str, title: &str) -> String {
        let link = format!("https://jobs.{company}.example/roles/{title}");
        let outcome = self.act(
            "add",
            json!({"links": link, "review": false, "tailor": false, "resume": null, "start": true}),
        );
        assert!(outcome["message"].as_str().unwrap().starts_with("Added"));
        let rows = self.query("list", Value::Null)["rows"].clone();
        rows.as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["id"].as_str())
            .max_by_key(|id| id[1..].parse::<u32>().unwrap())
            .unwrap()
            .into()
    }

    fn run(&self) {
        self.act("resume", Value::Null);
    }

    fn job(&self, id: &str) -> Value {
        self.query("job", json!({"id": id}))
    }

    /// Waits for a job to leave the queue, and gives it.
    fn over(&self, id: &str) -> Value {
        until(|| {
            let job = self.job(id);
            let state = job["row"]["state"].as_str().unwrap();
            (state == "applied" || state == "stopped").then_some(job)
        })
    }

    fn stop_of(&self, id: &str) -> String {
        let job = self.over(id);
        job["row"]["stop"].as_str().unwrap_or("applied").into()
    }

    fn questions(&self) -> Vec<Value> {
        self.query("questions", Value::Null)["questions"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn answer(&self, question: &Value, value: &str) {
        let given = json!({"id": question["id"], "value": value, "scope": question["scope"]});
        self.act("answer", json!({"answers": [given]}));
    }
}

#[test]
fn a_job_is_applied_to_and_said_so() {
    let world = World::ready();
    let id = world.add("globex", "backend");
    world.run();
    let job = world.over(&id);
    assert_eq!(job["row"]["state"], "applied");
    assert_eq!(job["confirmation"], WORDS);
    assert_eq!(pages(&job).len(), 2);
    assert_eq!(job["resume"], "Backend");
    let picture = world.query("picture", json!({"id": id, "page": 1, "after": false}));
    assert_eq!(picture["data"], STANDARD.encode([1, 2, 3]));
    let home = world.call("home", Value::Null).unwrap();
    assert_eq!(home["figures"][0]["figure"]["value"], "1");
    until(|| {
        let home = world.call("home", Value::Null).unwrap();
        (home["activity"][0]["title"] == "Applied").then_some(())
    });
}

#[test]
fn nothing_is_sent_with_an_open_question_and_never_twice() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let gates = seen.clone();
    world.attempt(move |brief, desk, _| {
        let form = page(desk, "The form");
        let mut proposed = vec![name()];
        if brief.link.contains("open") {
            proposed.push(ask("Favourite colour", None, ApplyBasis::Default));
        }
        desk.answer(form, proposed).unwrap();
        let mut gates = gates.lock().unwrap();
        gates.push(desk.click(form, "Next", false).unwrap());
        gates.push(desk.click(form, "Submit", false).unwrap());
        gates.push(desk.click(form, "Send application", false).unwrap());
    });
    let open = world.add("globex", "open");
    let twice = world.add("initech", "twice");
    world.run();
    assert_eq!(world.stop_of(&open), "questions");
    // A session that ends after a last click without a word is unclear.
    assert_eq!(world.stop_of(&twice), "unclear");
    let gates = seen.lock().unwrap();
    assert!(gates[..3].iter().all(|g| matches!(g, Gate::Refused(_))));
    assert_eq!(gates[3], Gate::Go);
    assert_eq!(gates[4], Gate::Go);
    assert!(matches!(gates[5], Gate::Refused(_)));
}

#[test]
fn apply_is_a_last_click_once_the_page_has_answers_and_an_empty_form_is_never_sent() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let gates = seen.clone();
    world.attempt(move |_, desk, _| {
        let posting = page(desk, "The posting");
        let mut gates = gates.lock().unwrap();
        gates.push(desk.click(posting, "Apply", false).unwrap());
        gates.push(desk.click(posting, "Submit application", false).unwrap());
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        gates.push(desk.click(form, "Apply now", false).unwrap());
        gates.push(desk.click(form, "Apply now", false).unwrap());
    });
    let id = world.add("globex", "backend");
    world.run();
    world.over(&id);
    let gates = seen.lock().unwrap();
    assert_eq!(gates[0], Gate::Go);
    assert!(matches!(gates[1], Gate::Refused(_)));
    assert_eq!(gates[2], Gate::Go);
    assert!(matches!(gates[3], Gate::Refused(_)));
}

#[test]
fn a_click_the_page_shows_sent_nothing_can_be_made_again_and_no_other() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let gates = seen.clone();
    world.attempt(move |_, desk, _| {
        let mut gates = gates.lock().unwrap();
        gates.push(desk.not_sent("Phone is required").unwrap());
        let form = page(desk, "The form. Phone is required for all");
        desk.answer(form, vec![name()]).unwrap();
        gates.push(desk.click(form, "Submit", true).unwrap());
        // Said of the page before the click, then words that are not there.
        gates.push(desk.not_sent("Phone is required").unwrap());
        page(desk, "Fix this: Phone is required");
        gates.push(desk.not_sent("Address is required").unwrap());
        gates.push(desk.not_sent("Phone is required").unwrap());
        gates.push(desk.click(form, "Submit", true).unwrap());
        // A page that confirms is never taken back.
        page(desk, &format!("Phone is required. {WORDS}"));
        gates.push(desk.not_sent("Phone is required").unwrap());
        gates.push(desk.click(form, "Submit", true).unwrap());
        assert_eq!(
            desk.end(Claim::Applied(WORDS.into())).unwrap(),
            Ruling::Over
        );
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    let went: Vec<bool> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|g| *g == Gate::Go)
        .collect();
    assert_eq!(went, [false, true, false, false, true, true, false, false]);
}

#[test]
fn a_form_filled_again_keeps_what_its_answers_rest_on_and_says_which_resume_went() {
    let world = World::ready();
    world.attempt(|brief, desk, _| {
        let form = page(desk, "The form");
        let source = Proposed {
            question: "How did you hear about us?".into(),
            value: Some("Job board".into()),
            basis: ApplyBasis::Default,
            reason: Some(
                if brief.approved {
                    "Given before"
                } else {
                    "The link is from one"
                }
                .into(),
            ),
            ..name()
        };
        desk.answer(form, vec![name(), source]).unwrap();
        if brief.approved {
            assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
            page(desk, WORDS);
            desk.end(Claim::Applied(WORDS.into())).unwrap();
        } else {
            desk.end(Claim::Stopped(ApplyStop::Review, "Ready".into()))
                .unwrap();
        }
    });
    let added = json!({"links": "https://jobs.globex.example/roles/backend", "review": true, "tailor": false, "resume": null, "start": true});
    world.act("add", added);
    let id = world.query("list", json!({}))["rows"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    world.run();
    assert_eq!(world.stop_of(&id), "review");
    world.act("send", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
    let job = world.job(&id);
    let answers = answers(&job);
    let source = answers
        .iter()
        .find(|a| a["question"] == "How did you hear about us?")
        .unwrap();
    assert_eq!(source["reason"], "The link is from one");
    assert!(job["resume"].is_string());
}

#[test]
fn a_captcha_counts_only_once_a_picture_was_looked_at() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let claim = || Claim::Stopped(ApplyStop::Captcha, "Pick the buses".into());
        assert!(matches!(desk.end(claim()).unwrap(), Ruling::NotYet(_)));
        desk.looked();
        assert_eq!(desk.end(claim()).unwrap(), Ruling::Over);
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.stop_of(&id), "captcha");
}

#[test]
fn a_question_about_pay_in_other_words_is_answered_when_the_profile_says_it() {
    let world = World::ready();
    world.fact("Current pay", "INR 1,600,000 a year, all fixed");
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let ask = |question: &str, value: &str, basis| Proposed {
            question: question.into(),
            value: Some(value.into()),
            basis,
            required: true,
            ..name()
        };
        let stated = ApplyBasis::Stated;
        let fine = [
            ask("What is your last drawn gross salary?", "1600000", stated),
            ask(
                "Present monthly salary in USD",
                "1590",
                ApplyBasis::WorkedOut,
            ),
        ];
        assert!(desk.answer(form, fine.into()).unwrap().is_empty());
        let not = [
            ask("What salary did you draw in 2024?", "900000", stated),
            ask("Salary you would accept abroad", "50", ApplyBasis::Default),
            ask("Passport number", "K1234567", stated),
        ];
        assert_eq!(desk.answer(form, not.into()).unwrap().len(), 3);
        let claim = Claim::Stopped(ApplyStop::Questions, "Pay".into());
        assert_eq!(desk.end(claim).unwrap(), Ruling::Over);
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
}

/// A session that stays until it is told to go on.
fn holding(world: &World, click: bool) -> Arc<AtomicBool> {
    let there = Arc::new(AtomicBool::new(false));
    let reached = there.clone();
    let stay = Arc::new(AtomicBool::new(true));
    world.attempt(move |_, desk, halt| {
        // Only the first session stays, however soon the next begins.
        if !stay.swap(false, Ordering::SeqCst) {
            fill(desk, vec![name()]);
            return;
        }
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        if click {
            assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        }
        reached.store(true, Ordering::SeqCst);
        while !halt.halted() {
            std::thread::sleep(Duration::from_millis(2));
        }
        // What comes after the crash is not written.
        assert!(desk.end(Claim::Applied(WORDS.into())).is_err());
    });
    there
}

#[test]
fn a_crash_before_the_last_click_runs_the_job_again() {
    let mut world = World::ready();
    let there = holding(&world, false);
    let id = world.add("globex", "backend");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    world.restart();
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(world.fake.ran.lock().unwrap().len(), 2);
}

#[test]
fn a_crash_after_the_last_click_is_unclear_and_never_sent_again() {
    let mut world = World::ready();
    let there = holding(&world, true);
    let id = world.add("globex", "backend");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    world.restart();
    assert_eq!(world.stop_of(&id), "unclear");
    assert_eq!(world.fake.ran.lock().unwrap().len(), 1);
}

#[test]
fn a_stopped_job_holds_up_nothing_and_one_answer_frees_all_that_wait_for_it() {
    let world = World::ready();
    world.attempt(|brief, desk, _| {
        let mut proposed = vec![name()];
        let question = if brief.link.contains("two") {
            "Are you willing to relocate?"
        } else {
            "Willing to relocate?"
        };
        if !brief.link.contains("plain") {
            let known = brief.answered.iter().find(|(q, _)| q == question);
            let value = known.map(|(_, a)| a.as_str());
            proposed.push(ask(question, value, ApplyBasis::You));
        }
        fill(desk, proposed);
    });
    let one = world.add("globex", "one");
    let two = world.add("initech", "two");
    let plain = world.add("umbra", "plain");
    world.run();
    assert_eq!(world.stop_of(&plain), "applied");
    assert_eq!(world.stop_of(&one), "questions");
    let questions = world.questions();
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0]["jobs"].as_array().unwrap().len(), 2);
    assert_eq!(questions[0]["scope"], "profile");
    let home = world.call("home", Value::Null).unwrap();
    assert_eq!(home["waiting"][0]["title"], "Answer 1 question");
    world.act("pause", Value::Null);
    let later = world.add("hooli", "plain");
    world.answer(&questions[0], "Yes");
    assert_eq!(world.questions().len(), 0);
    world.run();
    world.over(&later);
    assert_eq!(world.stop_of(&one), "applied");
    assert_eq!(world.stop_of(&two), "applied");
    // The same places in the queue as before.
    let ran = world.fake.ran.lock().unwrap();
    let after: Vec<_> = ran[3..]
        .iter()
        .map(|l| l.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(after, ["one", "two", "plain"]);
}

#[test]
fn answers_are_given_listed_with_a_reason_or_asked_as_the_table_says() {
    let world = World::ready();
    world.fact("Expected pay", "12 LPA");
    world.fact("Work authorisation", "Authorised to work in India");
    let notes = Arc::new(Mutex::new(Vec::new()));
    let kept = notes.clone();
    world.attempt(move |_, desk, _| {
        let form = page(desk, "The form");
        let mut consent = ask(
            "I accept the privacy policy",
            Some("Yes"),
            ApplyBasis::Default,
        );
        consent.consent = true;
        let mut marketing = ask("Send me offers", Some("Yes"), ApplyBasis::Default);
        marketing.consent = true;
        marketing.required = false;
        let mut optional = ask("Do you have a disability?", Some("No"), ApplyBasis::Default);
        optional.required = false;
        let proposed = vec![
            name(),
            ask("Years of experience", Some("1"), ApplyBasis::Stated),
            ask("Favourite language", Some("Go"), ApplyBasis::Supported),
            ask(
                "How did you hear of us?",
                Some("Website"),
                ApplyBasis::Default,
            ),
            ask(
                "What are your salary expectations?",
                Some("12"),
                ApplyBasis::Stated,
            ),
            ask(
                "Will you require visa sponsorship?",
                Some("No"),
                ApplyBasis::WorkedOut,
            ),
            ask("Current CTC", Some("9 LPA"), ApplyBasis::Supported),
            ask("PAN number", Some("ABCDE1234F"), ApplyBasis::Default),
            optional,
            consent,
            marketing,
        ];
        kept.lock()
            .unwrap()
            .extend(desk.answer(form, proposed).unwrap());
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = world.add("globex", "backend");
    world.run();
    let job = world.over(&id);
    let given = answers(&job);
    let basis: Vec<_> = given
        .iter()
        .map(|a| {
            (
                a["question"].as_str().unwrap(),
                a["basis"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        basis,
        [
            ("Full name", "stated"),
            ("Years of experience", "stated"),
            ("Favourite language", "supported"),
            ("How did you hear of us?", "default"),
            ("What are your salary expectations?", "stated"),
            ("Will you require visa sponsorship?", "worked_out"),
        ]
    );
    assert_eq!(answers(&job)[0]["reason"], Value::Null);
    assert!(answers(&job)[2]["reason"].is_string());
    assert_eq!(consents(&job), ["I accept the privacy policy"]);
    let open: Vec<_> = job["open"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(open, ["Current CTC", "PAN number"]);
    let notes = notes.lock().unwrap().join(" ");
    assert!(
        notes.contains("disability") && notes.contains("unticked"),
        "{notes}"
    );
    let gaps = world.query("profile", Value::Null)["gaps"].clone();
    assert_eq!(gaps, json!(["Current CTC", "PAN number"]));
}

#[test]
fn a_long_answer_claims_only_what_the_profile_resume_and_posting_hold() {
    let world = World::ready();
    let notes = Arc::new(Mutex::new(Vec::new()));
    let kept = notes.clone();
    world.attempt(move |_, desk, _| {
        let form = page(desk, "The form");
        let good = "I built services in Go at Acme and I would like to do the same for your \
                    team, because the work you describe is close to what I enjoy doing every day.";
        let bad = "At Initrode Technologies I cut latency by 70% and I would like to do the same \
                   for your team, because the work you describe is close to what I enjoy.";
        for text in [bad, good] {
            let answer = ask("Why us?", Some(text), ApplyBasis::Supported);
            let said = desk.answer(form, vec![answer]).unwrap();
            kept.lock().unwrap().push(said.join(" "));
        }
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
    });
    let id = world.add("globex", "backend");
    world.run();
    world.over(&id);
    let notes = notes.lock().unwrap();
    assert!(
        notes[0].contains("70%") && notes[0].contains("Initrode"),
        "{}",
        notes[0]
    );
    assert_eq!(notes[1], "");
}

#[test]
fn the_scope_is_suggested_and_saving_replaces_what_was_there() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let mut notice = ask("Notice period", Some("2 weeks"), ApplyBasis::Stated);
        notice.options = vec!["Immediate".into(), "2 weeks".into()];
        notice.value = None;
        let proposed = vec![
            notice.clone(),
            ask(
                "Have you worked at Globex before?",
                None,
                ApplyBasis::Default,
            ),
            ask(
                "Why are you a fit for this role?",
                None,
                ApplyBasis::Default,
            ),
        ];
        // Told once what the profile says; asked when that does not do.
        desk.answer(form, proposed).unwrap();
        desk.answer(form, vec![notice]).unwrap();
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
    });
    let id = world.add("globex", "backend");
    world.run();
    world.over(&id);
    let questions = world.questions();
    let of = |scope: &str| {
        questions
            .iter()
            .find(|q| q["scope"] == scope)
            .unwrap()
            .clone()
    };
    assert_eq!(of("profile")["now"], "30 days");
    assert_eq!(
        of("company")["question"],
        "Have you worked at Globex before?"
    );
    assert_eq!(of("job")["question"], "Why are you a fit for this role?");
    world.act("pause", Value::Null);
    for (scope, value) in [("profile", "2 weeks"), ("company", "No"), ("job", "I am.")] {
        world.answer(&of(scope), value);
    }
    let facts = world.query("profile", Value::Null)["facts"].clone();
    let facts = facts.as_array().unwrap();
    let notice: Vec<_> = facts
        .iter()
        .filter(|f| f["name"] == "Notice period")
        .collect();
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["value"], "2 weeks");
    let company = facts.iter().find(|f| f["value"] == "No").unwrap();
    assert_eq!(company["company"], "globex");
    assert!(!facts.iter().any(|f| f["value"] == "I am."));
}

#[test]
fn stuck_is_believed_only_after_a_real_try_and_gets_one_fresh_attempt() {
    let world = World::ready();
    let told = Arc::new(Mutex::new(Vec::new()));
    let before = told.clone();
    world.attempt(move |brief, desk, _| {
        before.lock().unwrap().push(brief.before.len());
        let stuck = || Claim::Stopped(ApplyStop::Stuck, "the button does nothing".into());
        page(desk, "The form");
        assert!(matches!(desk.end(stuck()).unwrap(), Ruling::NotYet(_)));
        assert!(matches!(desk.end(stuck()).unwrap(), Ruling::NotYet(_)));
        let form = page(desk, "The form");
        desk.looked();
        assert!(matches!(desk.end(stuck()).unwrap(), Ruling::NotYet(_)));
        desk.click(form, "Next", false).unwrap();
        assert_eq!(desk.end(stuck()).unwrap(), Ruling::Over);
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.stop_of(&id), "stuck");
    assert_eq!(*told.lock().unwrap(), [0, 1]);
}

#[test]
fn applied_needs_the_words_on_the_last_page() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        assert_eq!(desk.click(form, "Submit", true).unwrap(), Gate::Go);
        page(desk, "Please wait");
        for words in [WORDS, "Please wait", ""] {
            let ruling = desk.end(Claim::Applied(words.into())).unwrap();
            assert!(matches!(ruling, Ruling::NotYet(_)), "{words}");
        }
        page(desk, WORDS);
        // The page says so, so "unclear" is not what is kept.
        let ruling = desk.end(Claim::Unclear("no idea".into())).unwrap();
        assert_eq!(ruling, Ruling::Over);
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
}

#[test]
fn a_limit_rules_a_job_out_with_the_sentence_until_told_anyway() {
    let world = World::ready();
    world.act(
        "limits_save",
        json!({"maxYears": 3, "places": [], "remote": true, "graduationYear": null}),
    );
    *world.fake.read.lock().unwrap() = Arc::new(|brief| {
        let sentence = "You need 8 years of experience.";
        let quote = if brief.link.contains("misquoted") {
            "Ten years at least."
        } else {
            sentence
        };
        Posting {
            years: Some((8, quote.into())),
            ..posting(brief)
        }
    });
    let id = world.add("globex", "senior");
    let misquoted = world.add("initech", "misquoted");
    world.run();
    assert_eq!(world.stop_of(&misquoted), "applied");
    assert_eq!(world.stop_of(&id), "not_eligible");
    assert_eq!(world.job(&id)["rule"], "You need 8 years of experience.");
    world.act("apply_anyway", json!({"id": id}));
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
}

#[test]
fn more_than_three_jobs_at_one_company_wait_for_a_pick() {
    let world = World::ready();
    let ids: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.add("globex", t))
        .collect();
    for id in &ids {
        assert_eq!(world.job(id)["row"]["stop"], "pick");
    }
    assert_eq!(world.job(&ids[0])["rivals"].as_array().unwrap().len(), 3);
    world.act(
        "pick",
        json!({"company": "globex", "keep": [ids[1], ids[3]]}),
    );
    world.run();
    assert_eq!(world.stop_of(&ids[1]), "applied");
    assert_eq!(world.stop_of(&ids[3]), "applied");
    assert_eq!(world.stop_of(&ids[0]), "not_applying");
}

#[test]
fn a_company_limit_stops_the_other_queued_jobs_there() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, "We take no more applications from you for now.");
        desk.end(Claim::Stopped(ApplyStop::CompanyLimit, String::new()))
            .unwrap();
    });
    let first = world.add("globex", "a");
    let second = world.add("globex", "b");
    let other = world.add("initech", "c");
    world.run();
    assert_eq!(world.stop_of(&other), "company_limit");
    assert_eq!(world.stop_of(&first), "company_limit");
    assert_eq!(world.stop_of(&second), "company_limit");
    assert_eq!(world.fake.ran.lock().unwrap().len(), 2);
}

#[test]
fn only_the_latest_five_stopped_pages_stay_open_and_one_notification_comes() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, "Prove you are a person");
        desk.looked();
        desk.end(Claim::Stopped(ApplyStop::Captcha, String::new()))
            .unwrap();
    });
    let ids: Vec<_> = ["a", "b", "c", "d", "e", "f", "g"]
        .iter()
        .map(|c| world.add(c, "role"))
        .collect();
    world.run();
    world.over(&ids[6]);
    until(|| (!world.fake.told.lock().unwrap().is_empty()).then_some(()));
    assert_eq!(*world.fake.told.lock().unwrap(), ["7 jobs wait for you."]);
    let open: Vec<_> = ids
        .iter()
        .map(|id| world.job(id)["pageOpen"].as_bool().unwrap())
        .collect();
    assert_eq!(open, [false, false, true, true, true, true, true]);
    assert_eq!(*world.fake.closed.lock().unwrap(), ["apply-j1", "apply-j2"]);
}

#[test]
fn a_posting_already_here_is_refused_by_name() {
    let world = World::ready();
    let id = world.add("globex", "backend");
    world.run();
    world.over(&id);
    let again = json!({"links": "see https://jobs.globex.example/roles/backend/apply?utm_source=x",
        "review": false, "tailor": false, "resume": null, "start": true});
    let error = world.try_act("add", again.clone()).unwrap_err();
    assert_eq!(
        error.message,
        "That posting is already here: backend at globex."
    );
    // Removing it does not let it be sent a second time.
    world.act("remove", json!({"id": id}));
    assert!(world.try_act("add", again).is_err());
}

#[test]
fn a_job_to_review_waits_and_is_sent_when_told() {
    let world = World::ready();
    world.attempt(|brief, desk, _| {
        let form = page(desk, "The form");
        desk.answer(form, vec![name()]).unwrap();
        if desk.click(form, "Submit", true).unwrap() == Gate::Go {
            assert!(brief.approved);
            page(desk, WORDS);
            desk.end(Claim::Applied(WORDS.into())).unwrap();
        } else {
            desk.end(Claim::Stopped(ApplyStop::Review, String::new()))
                .unwrap();
        }
    });
    let link = "https://jobs.globex.example/roles/a";
    world.act(
        "add",
        json!({"links": link, "review": true, "tailor": false, "resume": null, "start": true}),
    );
    world.run();
    assert_eq!(world.stop_of("j1"), "review");
    world.act("send", json!({"id": "j1"}));
    until(|| (world.job("j1")["row"]["state"] == "applied").then_some(()));
}

#[test]
fn what_the_user_ends_can_be_taken_back_after_a_restart() {
    let mut world = World::ready();
    let id = world.add("globex", "a");
    for name in ["mark_applied", "not_applying", "remove"] {
        let before = world.query("list", Value::Null);
        let outcome = world.act(name, json!({"id": id}));
        assert_ne!(world.query("list", Value::Null), before, "{name}");
        world.restart();
        world
            .call("undo", json!({"undo": outcome["undo"]}))
            .unwrap();
        assert_eq!(world.query("list", Value::Null), before, "{name}");
    }
    let facts = world.query("profile", Value::Null)["facts"].clone();
    let outcome = world.fact("Notice period", "90 days");
    world.restart();
    world
        .call("undo", json!({"undo": outcome["undo"]}))
        .unwrap();
    assert_eq!(world.query("profile", Value::Null)["facts"], facts);
}

#[test]
fn taking_an_import_back_keeps_the_account_made_since() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    let outcome = world.act("import_accept", Value::Null);
    world.attempt(|_, desk, _| {
        desk.new_login("https://careers.initech.example/join", 8, false)
            .unwrap();
        fill(desk, vec![name()]);
    });
    let id = world.add("initech", "a");
    world.run();
    world.over(&id);
    world
        .call("undo", json!({"undo": outcome["undo"]}))
        .unwrap();
    let logins = world.query("profile", Value::Null)["logins"].clone();
    assert_eq!(logins.as_array().unwrap().len(), 1);
    assert_eq!(logins[0]["site"], "careers.initech.example");
}

const IMPORT: &str = r#"{"facts": [{"name": "Full name", "value": "Sam Rivers", "group": "g",
    "company": null, "wordings": ["Your name"]},
    {"name": "Experience", "value": "1.5 years. Whole numbers only: 1", "group": "Work"}],
    "gaps": ["Marital status"], "conflicts": [{"name": "Experience", "values": ["1", "1.5"]}],
    "limits": {"maxYears": 3, "places": ["India"], "remote": true, "graduationYear": 2025},
    "signUp": {"email": "sam@example.com", "password": "Zebra@secret-77"},
    "logins": [{"site": "jobs.globex.example", "company": null, "username": "sam@example.com",
        "password": "Zebra@secret-77", "google": false}]}"#;

#[test]
fn an_import_waits_until_accepted_and_no_password_leaves() {
    let world = World::empty();
    world.act("import", json!({"text": IMPORT}));
    let profile = world.query("profile", Value::Null);
    let waiting = &profile["waiting"];
    assert_eq!(
        waiting["facts"][1]["value"],
        "1.5 years. Whole numbers only: 1"
    );
    assert_eq!(waiting["gaps"], json!(["Marital status"]));
    assert_eq!(waiting["conflicts"][0]["values"], json!(["1", "1.5"]));
    assert_eq!(waiting["limits"]["maxYears"], 3);
    assert_eq!(waiting["logins"], 1);
    assert_eq!(waiting["signUp"], true);
    assert!(!profile.to_string().contains(PASSWORD));
    assert_eq!(profile["facts"], json!([]));
    let list = world.query("list", Value::Null);
    assert_eq!(list["missing"], json!(["profile", "resume", "import"]));
    let outcome = world.act("import_accept", Value::Null);
    let profile = world.query("profile", Value::Null);
    assert_eq!(profile["waiting"], Value::Null);
    assert!(world.try_act("import_drop", Value::Null).is_err());
    assert_eq!(
        profile["facts"][1]["value"],
        "1.5 years. Whole numbers only: 1"
    );
    assert_eq!(profile["signUp"], true);
    assert_eq!(profile["logins"][0]["site"], "jobs.globex.example");
    assert!(!profile.to_string().contains(PASSWORD));
    world
        .call("undo", json!({"undo": outcome["undo"]}))
        .unwrap();
    let profile = world.query("profile", Value::Null);
    assert_eq!(profile["facts"], json!([]));
    assert_eq!(profile["logins"], json!([]));
    let bad = world.try_act("import", json!({"text": format!("[\"{PASSWORD}\"]")}));
    assert!(!format!("{bad:?}").contains(PASSWORD));
}

#[test]
fn undo_is_offered_for_the_latest_profile_change_only_and_names_what_changed() {
    let world = World::ready();
    world.act(
        "limits_save",
        json!({"maxYears": 3, "places": [], "remote": true, "graduationYear": 2025}),
    );
    world.fact("Notice period", "30 days");
    let entries = world.call("activity_page", Value::Null).unwrap()["entries"].clone();
    let changed: Vec<(bool, String)> = entries
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["title"] == "Profile changed")
        .map(|e| {
            (
                !e["undo"].is_null(),
                e["detail"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(changed[0], (true, "Notice period".into()));
    assert_eq!(changed[1], (false, "Limits".into()));
    assert!(changed[1..].iter().all(|(offered, _)| !offered));
}

#[test]
fn activity_steps_and_errors_hold_no_answer_password_or_page_text() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    world.attempt(|_, desk, _| {
        let login = desk.login("https://jobs.globex.example/signin").unwrap();
        let new = desk
            .new_login("https://careers.globex.example/join", 16, false)
            .unwrap();
        assert_eq!(new.password.as_deref(), Some("ZebraZeb@secret-77"));
        let form = page(desk, "page-text-marker");
        desk.answer(
            form,
            vec![ask("Nickname", Some(SECRET), ApplyBasis::Default)],
        )
        .unwrap();
        desk.step(
            &format!("Typed {SECRET} and {}", login.password.unwrap()),
            false,
        );
        desk.end(Claim::Stopped(ApplyStop::Trouble, format!("saw {SECRET}")))
            .unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    let job = world.over(&id);
    let steps = did(&job);
    assert!(
        !steps.contains(SECRET) && !steps.contains(PASSWORD),
        "{steps}"
    );
    let list = world.query("list", Value::Null).to_string();
    assert!(!list.contains(SECRET) && !list.contains("page-text-marker"));
    assert!(!list.contains("8 years of experience"));
    let activity = world
        .call("activity_page", Value::Null)
        .unwrap()
        .to_string();
    for secret in [SECRET, PASSWORD, "page-text-marker"] {
        assert!(!activity.contains(secret), "{activity}");
    }
}

#[test]
fn lists_are_paged_and_nothing_runs_until_there_is_what_it_takes() {
    let world = World::empty();
    let links: Vec<_> = (0..60)
        .map(|n| format!("https://jobs.c{n}.example/roles/a"))
        .collect();
    world.act(
        "add",
        json!({"links": links.join("\n"), "review": false, "tailor": false, "resume": null, "start": true}),
    );
    let first = world.query("list", Value::Null);
    assert_eq!(first["rows"].as_array().unwrap().len(), 50);
    assert_eq!(first["stages"]["queued"], 60);
    assert_eq!(first["held"], "Add your profile first.");
    let second = world.query("list", json!({"before": first["next"]}));
    assert_eq!(second["rows"].as_array().unwrap().len(), 10);
    assert_eq!(second["next"], Value::Null);
    assert!(world.fake.ran.lock().unwrap().is_empty());
    let error = world.try_act(
        "add",
        json!({"links": "no", "review": false, "tailor": false, "resume": null, "start": true}),
    );
    assert_eq!(error.unwrap_err().code, ErrorCode::Validation);
    let pdf = json!({"name": "x", "about": "", "data": STANDARD.encode("hello")});
    assert_eq!(
        world.try_act("resume_add", pdf).unwrap_err().message,
        "That file is not a PDF."
    );
    let pdf = json!({"name": "x", "about": "", "data": STANDARD.encode("%PDF-1.4\n")});
    assert_eq!(
        world.try_act("resume_add", pdf).unwrap_err().message,
        "That PDF has no text that can be read."
    );
}

#[test]
fn a_slow_browser_holds_no_lock() {
    let world = World::ready();
    let there = holding(&world, false);
    let id = world.add("globex", "a");
    world.run();
    until(|| there.load(Ordering::SeqCst).then_some(()));
    // Reading and acting go on while a session is under way.
    assert!(!world.query("list", Value::Null)["now"].is_null());
    world.act("remove", json!({"id": id}));
    until(|| {
        world.query("list", Value::Null)["now"]
            .is_null()
            .then_some(())
    });
}

/// The Sandbox's own browser: what an added link leads to is told by the words in it.
#[cfg(feature = "invented")]
#[test]
fn an_added_invented_link_ends_as_its_words_say() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    };
    let device = Device {
        version: "0".into(),
        sandbox: true,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: std::collections::BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let apply = Apply::new(Setup::invented(clock).pace(Duration::ZERO));
    let engine = Engine::new(dir.path(), vec![Box::new(apply)], device).unwrap();
    engine.sample_enable("apply").unwrap();
    let world = World {
        dir,
        fake: World::empty().fake,
        engine: Some(engine),
    };
    let list = world.query("list", Value::Null);
    let stages = list["stages"].as_object().unwrap();
    // Every stage, without the count of those Start all takes.
    let all: u64 = stages
        .iter()
        .filter(|(name, _)| *name != "startable")
        .filter_map(|(_, n)| n.as_u64())
        .sum();
    assert_eq!(stages["startable"], 2);
    assert_eq!(all, 60);
    assert_eq!(stages["ready"], 3);
    let stopped = world.query("list", json!({"search": "kitewell"}))["rows"][0].clone();
    assert_eq!(stopped["again"], true);
    let twice = world.query("list", json!({"search": "bluefern web"}))["rows"][0].clone();
    let twice = world.job(twice["id"].as_str().unwrap());
    assert_eq!(twice["attempts"].as_array().unwrap().len(), 2);
    assert!(list["stages"]["needsYou"].as_u64().unwrap() > 8);
    assert_eq!(list["questions"], 3);
    assert_eq!(list["appliedThisWeek"], 7);
    assert_eq!(list["missing"], json!([]));
    let none = world.query("list", json!({"search": "wexmoor"}))["rows"][0].clone();
    assert_eq!(none["stop"], "no_way", "{none}");
    let links = [
        "backend", "question", "captcha", "closed", "senior", "noway",
    ]
    .map(|w| format!("https://jobs.newco-{w}.example/roles/{w}"));
    world.act(
        "add",
        json!({"links": links.join(" "), "review": false, "tailor": false, "resume": null, "start": true}),
    );
    until(|| (world.query("list", Value::Null)["stages"]["queued"] == 0).then_some(()));
    // The invented postings vary: a company's own version, a bond, a need that is not met, and
    // one that says little.
    let of = |company: &str| {
        let row = world.query("list", json!({"search": company}))["rows"][0].clone();
        world.job(row["id"].as_str().unwrap())
    };
    let own = of("northwind");
    assert!(!own["posting"]["differences"].as_array().unwrap().is_empty());
    assert!(own["posting"]["summary"].as_str().unwrap().len() > 40);
    assert_eq!(of("lumen harbor")["watch"][0]["name"], "bond");
    let fit = of("lumen harbor")["fit"].to_string();
    assert!(fit.contains("missing"), "{fit}");
    assert_eq!(of("sundial")["facts"].as_array().unwrap().len(), 1);
    // The slow one played itself out, a thing at a time.
    let slow = world.query("list", json!({"search": "juniper"}))["rows"][0].clone();
    assert_eq!(slow["state"], "applied", "{slow}");
    let slow = world.job(slow["id"].as_str().unwrap());
    let done = did(&slow);
    for kind in ["words", "read", "clicked", "filled", "uploaded", "sent"] {
        assert!(done.contains(&format!("\"{kind}\"")), "{kind}: {done}");
    }
    let picture = json!({"id": slow["row"]["id"], "page": 2, "after": true});
    let picture = world.query("picture", picture)["data"].clone();
    assert!(picture.as_str().unwrap().starts_with("UklGR"));
    let rows = world.query("list", json!({"search": "newco"}))["rows"].clone();
    let stop = |word: &str| {
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["site"] == format!("jobs.newco-{word}.example"));
        row.map(|r| (r["state"].clone(), r["stop"].clone()))
            .unwrap()
    };
    assert_eq!(stop("backend"), (json!("applied"), Value::Null));
    assert_eq!(stop("question"), (json!("stopped"), json!("questions")));
    assert_eq!(stop("captcha"), (json!("stopped"), json!("captcha")));
    assert_eq!(stop("closed"), (json!("stopped"), json!("closed")));
    assert_eq!(stop("senior"), (json!("stopped"), json!("not_eligible")));
    assert_eq!(stop("noway"), (json!("stopped"), json!("no_way")));
}

/// The Sandbox's slow job says what it costs so far and what is waited for.
#[cfg(feature = "invented")]
#[test]
fn the_invented_run_gives_a_running_cost_and_what_is_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    };
    let device = Device {
        version: "0".into(),
        sandbox: true,
        device_name: "Test Mac".into(),
        platform: Platform::Macos,
        can_be_engine: true,
        capabilities: std::collections::BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let apply = Apply::new(Setup::invented(clock).pace(Duration::from_millis(60)));
    let engine = Engine::new(dir.path(), vec![Box::new(apply)], device).unwrap();
    let params = json!({"id": "apply", "enabled": true});
    api::dispatch(
        &engine,
        &Caller::here(&engine),
        "module_set_enabled",
        params,
    )
    .unwrap();
    let world = World {
        dir,
        fake: World::empty().fake,
        engine: Some(engine),
    };
    world.act("pause", Value::Null);
    world.fact("Full name", "Sam Rivers");
    let pdf = STANDARD.encode("%PDF-1.4\nSam built services in Go at Acme.");
    world.act(
        "resume_add",
        json!({"name": "Backend", "about": "backend", "data": pdf}),
    );
    world.add("juniper", "slow");
    world.run();
    let mut waited = std::collections::BTreeSet::new();
    let mut costs = Vec::new();
    until(|| {
        let live = world.query("live", Value::Null);
        if let Some(what) = live["busy"]["what"].as_str() {
            waited.insert(what.to_string());
        }
        if let Some(usd) = live["usd"].as_f64() {
            costs.push(usd);
        }
        (!live["ended"].is_null()).then_some(())
    });
    assert!(
        waited.contains("page") && waited.contains("thinking"),
        "{waited:?}"
    );
    assert!(costs.first() < costs.last(), "{costs:?}");
}

#[test]
fn a_waiting_import_can_be_turned_away() {
    let world = World::empty();
    let outcome = world.act("import", json!({"text": IMPORT}));
    assert_eq!(outcome["message"], "Read 2 facts. Check them, then accept.");
    world.act("import_drop", Value::Null);
    let profile = world.query("profile", Value::Null);
    assert_eq!(profile["waiting"], Value::Null);
    assert_eq!(profile["facts"], json!([]));
    assert!(world.try_act("import_accept", Value::Null).is_err());
}

#[test]
fn several_choices_are_written_one_per_line() {
    let world = World::ready();
    let given = Arc::new(Mutex::new(Vec::new()));
    let kept = given.clone();
    world.attempt(move |brief, desk, _| {
        let many = |question: &str, value: Option<&str>| Proposed {
            options: vec!["Go".into(), "Rust".into(), "C".into()],
            many: true,
            ..ask(question, value, ApplyBasis::Supported)
        };
        let answered = |question: &str| brief.answered.iter().find(|(q, _)| q == question);
        let known = answered("Which to learn?");
        let visas = answered("Which visas do you hold?").map_or("Go\nC", |(_, a)| a);
        kept.lock().unwrap().extend(known.map(|(_, a)| a.clone()));
        let proposed = vec![
            name(),
            many("Which do you know?", Some("Go, Rust")),
            // Never guessed, so asked with the agent's value as the suggestion.
            many("Which visas do you hold?", Some(visas)),
            many("Which to learn?", known.map(|(_, a)| a.as_str())),
        ];
        fill(desk, proposed);
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    assert_eq!(answers(&world.job(&id))[1]["value"], "Go\nRust");
    let questions = world.questions();
    let of = |text: &str| questions.iter().find(|q| q["question"] == text).unwrap();
    assert_eq!(of("Which visas do you hold?")["suggested"], "Go\nC");
    world.act("pause", Value::Null);
    let wrong = json!({"id": of("Which to learn?")["id"], "value": "Rust\nCobol", "scope": "job"});
    let refused = world.try_act("answer", json!({"answers": [wrong]}));
    assert!(refused.is_err());
    world.answer(of("Which to learn?"), "Rust\nC");
    world.answer(of("Which visas do you hold?"), "C");
    // Nothing is open any more, so it is queued.
    assert_eq!(world.job(&id)["row"]["state"], "queued");
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(*given.lock().unwrap(), ["Rust\nC"]);
}

#[test]
fn a_saved_fact_settles_its_conflict_and_fills_its_gap_and_no_gap_blocks() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    world.fact("Experience", "1.5");
    world.fact("Marital status", "Single");
    let profile = world.query("profile", Value::Null);
    assert_eq!(profile["conflicts"], json!([]));
    assert_eq!(profile["gaps"], json!([]));
}

#[test]
fn what_is_told_queues_the_job_again_and_rivals_leave_out_the_job_itself() {
    let world = World::ready();
    let ids: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.add("globex", t))
        .collect();
    let rivals = world.job(&ids[0])["rivals"].clone();
    let rivals: Vec<_> = rivals
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(rivals, ids[1..]);
    world.say(&ids[0], "Use the backend resume.");
    assert_eq!(world.job(&ids[0])["row"]["state"], "queued");
    let links = "https://jobs.umbra.example/roles/a https://jobs.globex.example/roles/b \
                 https://jobs.globex.example/roles/c";
    let added = world.act(
        "add",
        json!({"links": links, "review": false, "tailor": false, "resume": null, "start": true}),
    );
    assert_eq!(added["message"], "Added 1 job. 2 are already here.");
}

#[test]
fn an_answer_of_the_users_is_not_lost_when_the_agent_offers_another() {
    let world = World::ready();
    world.attempt(|brief, desk, _| {
        let form = page(desk, "The form");
        let value = (!brief.answered.is_empty()).then_some("something else");
        let notes = desk
            .answer(form, vec![ask("Nickname", value, ApplyBasis::Default)])
            .unwrap();
        if !brief.answered.is_empty() {
            assert!(notes[0].contains("Sammy"), "{notes:?}");
        }
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))
            .unwrap();
        desk.looked();
        desk.end(Claim::Stopped(ApplyStop::Captcha, String::new()))
            .unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    world.act("pause", Value::Null);
    world.answer(&world.questions()[0], "Sammy");
    world.run();
    assert_eq!(world.stop_of(&id), "captcha");
    assert_eq!(answers(&world.job(&id))[0]["value"], "Sammy");
    assert_eq!(world.job(&id)["open"], json!([]));
}

#[test]
fn a_job_stopped_for_a_code_says_what_to_do_when_mail_could_not_be_asked() {
    let world = World::ready();
    let line = "Allow Auto Apply to get codes from Mail, or enter it yourself";
    world.attempt(move |brief, desk, _| {
        page(desk, "Enter the code we sent you");
        desk.no_code(brief.link.ends_with("one").then_some(line));
        desk.end(Claim::Stopped(ApplyStop::Code, "a code".into()))
            .unwrap();
    });
    let without = world.add("globex", "one");
    let asked = world.add("initech", "two");
    world.run();
    assert_eq!(world.over(&without)["row"]["line"], line);
    // With nothing to do about Mail, the page's own words.
    assert_eq!(
        world.over(&asked)["row"]["line"],
        "“Enter the code we sent you”"
    );
}

#[test]
fn an_email_typed_to_sign_in_does_not_make_the_next_apply_a_last_click() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let sign_in = desk
            .seen(Seen {
                address: "https://jobs.globex.example/signin".into(),
                title: "Sign in".into(),
                text: "Sign in to go on".into(),
                sign_in: true,
                ..Seen::default()
            })
            .unwrap();
        let email = ask("Email", Some("sam@example.com"), ApplyBasis::Stated);
        desk.answer(sign_in, vec![email]).unwrap();
        // Nothing of an application is answered yet: there is nothing to send, and Apply only
        // opens the form.
        assert!(matches!(
            desk.click(sign_in, "Submit application", false).unwrap(),
            Gate::Refused(_)
        ));
        assert_eq!(desk.click(sign_in, "Apply", false).unwrap(), Gate::Go);
        // Had Apply been a last click, no second one would be allowed here.
        let (_, gate) = fill(desk, vec![name()]);
        assert_eq!(gate, Gate::Go);
    });
    let id = world.add("globex", "backend");
    world.run();
    assert_eq!(world.over(&id)["row"]["state"], "applied");
}

#[test]
fn a_site_signed_in_to_with_google_is_saved_and_offered_again_beside_its_password() {
    let world = World::ready();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    world.attempt(move |_, desk, _| {
        let at = "https://careers.globex.example/signin";
        let password = |url: &str| desk.login(url).map(|l| l.password.is_some());
        let mut kept = kept.lock().unwrap();
        // An account made with a password earlier.
        desk.new_login(at, 8, false).unwrap();
        kept.push(password(at));
        desk.signed_in_google(at).unwrap();
        desk.signed_in_google(at).unwrap();
        kept.push(password(at));
        // Signing up where the Google button is what works makes no second account.
        let again = desk.new_login(at, 8, true).unwrap();
        kept.push(Some(again.password.is_some()));
        // With no such button on the page the account is made, on a subdomain too.
        let made = desk.new_login(at, 8, false).unwrap();
        kept.push(Some(made.password.is_some()));
        let below = "https://eu.careers.globex.example/join";
        kept.push(Some(
            desk.new_login(below, 8, false).unwrap().password.is_some(),
        ));
        // And the password of the very host comes before a Google sign-in of its parent.
        kept.push(password(below));
        assert!(
            desk.signed_in_google("https://accounts.google.com/v3")
                .is_err()
        );
        fill(desk, vec![name()]);
    });
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    let id = world.add("globex", "backend");
    world.run();
    world.over(&id);
    assert_eq!(
        *seen.lock().unwrap(),
        [true, false, false, true, true, true].map(Some)
    );
    let logins = world.query("profile", Value::Null)["logins"].clone();
    let ours: Vec<&Value> = logins
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["site"] == "careers.globex.example")
        .collect();
    assert_eq!(ours.len(), 2, "{logins}");
    assert_eq!(ours.iter().filter(|l| l["google"] == true).count(), 1);
}
mod proof;
mod review;
