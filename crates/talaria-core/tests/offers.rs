//! A module offers and another asks, brokered by the engine, with two made-up modules.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talaria_core::{
    AppError, Caller, Change, Device, Engine, ErrorCode, Manifest, Module, ModuleContext, Now,
    OfferWork, Offered, Platform, Progress, SettingControl, SettingDef, Take, Tell, Touched, api,
};

/// What the giver does when asked.
#[derive(Clone, Copy, Default, PartialEq)]
enum How {
    #[default]
    Gives,
    /// Takes longer than anyone waits.
    Slow,
    /// Panics while the engine holds its lock.
    PanicsAtOnce,
    /// Panics in the work done after.
    PanicsLater,
    /// Has something else to say.
    Refuses,
}

#[derive(Default)]
struct Shared {
    how: Mutex<How>,
    delivered: AtomicUsize,
    /// Why it would have nothing to give.
    unready: Mutex<Option<&'static str>>,
    /// The giver's way to say that something came.
    giving: Mutex<Option<ModuleContext>>,
    /// What the taker was told, as `from offer`.
    told: Mutex<Vec<String>>,
    /// Held by a test to keep the taker busy with what it is told.
    gate: Mutex<()>,
    /// Held by a test to keep the giver starting.
    starting: Mutex<()>,
}

struct Giver(Arc<Shared>);

struct Taker(Arc<Mutex<Option<ModuleContext>>>, Arc<Shared>);

fn manifest(id: &'static str, name: &'static str) -> Manifest {
    Manifest {
        id,
        name,
        description: "A module for tests",
        prerequisites: Vec::new(),
        settings: Vec::new(),
        contract: "",
        undo_survives_restart: false,
        ai_purposes: Vec::new(),
        quiet_acts: &[],
        offers: &[],
        takes: &[],
    }
}

impl Module for Giver {
    fn manifest(&self) -> Manifest {
        Manifest {
            offers: &["things"],
            ..manifest("giver", "Giver")
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        drop(self.0.starting.lock().unwrap());
        *self.0.giving.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn offer_ready(&self, _offer: &str) -> Result<(), AppError> {
        match *self.0.unready.lock().unwrap() {
            Some(why) => Err(AppError::new(ErrorCode::Prerequisite, why)),
            None => Ok(()),
        }
    }

    fn offer(&self, offer: &str, to: &str, input: Value) -> Result<OfferWork, AppError> {
        let how = *self.0.how.lock().unwrap();
        assert!(how != How::PanicsAtOnce, "boom at once");
        if how == How::Refuses {
            return Err(AppError::new(ErrorCode::Prerequisite, "Nothing is there."));
        }
        let value = json!({"offer": offer, "to": to, "input": input});
        let shared = self.0.clone();
        Ok(Box::new(move || {
            assert!(how != How::PanicsLater, "boom later");
            let tell = Tell::here();
            tell.say(Progress::Step("Looking".into()));
            tell.say(Progress::Spent(0.25));
            if how == How::Slow {
                thread::sleep(Duration::from_millis(600));
            }
            Ok(Offered::new(value, move || {
                shared.delivered.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }))
        }))
    }
}

impl Module for Taker {
    fn manifest(&self) -> Manifest {
        Manifest {
            settings: vec![SettingDef {
                key: "get_things".into(),
                label: "Get things from Giver".into(),
                help: None,
                group: None,
                control: SettingControl::Toggle { default: false },
            }],
            takes: &[Take {
                from: "giver",
                offer: "things",
                setting: "get_things",
            }],
            ..manifest("taker", "Taker")
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn act(&mut self, _name: &str, _input: Value) -> Result<Change, AppError> {
        Err(AppError::not_found("Nothing."))
    }

    fn news(&mut self, from: &str, offer: &str) {
        self.1.told.lock().unwrap().push(format!("{from} {offer}"));
        drop(self.1.gate.lock().unwrap());
    }
}

struct World {
    _dir: tempfile::TempDir,
    engine: Engine,
    giver: Arc<Shared>,
    ctx: Arc<Mutex<Option<ModuleContext>>>,
}

fn open(dir: &Path, giver: &Arc<Shared>, ctx: &Arc<Mutex<Option<ModuleContext>>>) -> Engine {
    let engine = unstarted(dir, giver, ctx);
    engine.start_modules();
    engine
}

fn unstarted(dir: &Path, giver: &Arc<Shared>, ctx: &Arc<Mutex<Option<ModuleContext>>>) -> Engine {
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
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Giver(giver.clone())),
        Box::new(Taker(ctx.clone(), giver.clone())),
    ];
    Engine::open(dir, modules, device).unwrap()
}

impl World {
    /// Both modules on, nothing allowed.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let giver = Arc::new(Shared::default());
        let ctx = Arc::default();
        let engine = open(dir.path(), &giver, &ctx);
        let world = Self {
            _dir: dir,
            engine,
            giver,
            ctx,
        };
        world.enable("giver", true);
        world.enable("taker", true);
        world
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        api::dispatch(&self.engine, &Caller::here(&self.engine), method, params)
    }

    fn enable(&self, id: &str, enabled: bool) {
        self.call("module_set_enabled", json!({"id": id, "enabled": enabled}))
            .unwrap();
    }

    fn allow(&self, allowed: bool) {
        self.call(
            "module_setting_set",
            json!({"id": "taker", "key": "get_things", "value": allowed}),
        )
        .unwrap();
    }

    /// Asks and waits for the one answer.
    fn ask(&self, limit: Duration) -> Result<Value, AppError> {
        let ctx = self.ctx.lock().unwrap().clone().unwrap();
        let (done, answered) = mpsc::channel();
        ctx.offers()
            .ask("giver", "things", json!({"n": 1}), limit, move |result| {
                done.send(result).unwrap();
            })?;
        let result = answered.recv_timeout(Duration::from_secs(10)).unwrap();
        // Told once only.
        assert!(answered.recv_timeout(Duration::from_millis(50)).is_err());
        result
    }

    fn link(&self) -> Value {
        let modules = self.call("modules_list", Value::Null).unwrap();
        modules[1]["links"][0].clone()
    }

    fn delivered(&self) -> usize {
        self.giver.delivered.load(Ordering::SeqCst)
    }
}

const SOON: Duration = Duration::from_secs(5);

#[test]
fn nothing_is_given_until_the_user_allows_it() {
    let world = World::new();
    let ctx = world.ctx.lock().unwrap().clone().unwrap();
    assert!(!ctx.offers().allowed("giver", "things"));
    let error = world.ask(SOON).unwrap_err();
    assert_eq!(error.code, ErrorCode::Prerequisite);
    assert_eq!(
        error.message,
        "Taker is not allowed to get this from Giver."
    );
    assert_eq!(world.delivered(), 0);

    world.allow(true);
    assert!(ctx.offers().allowed("giver", "things"));
    let given = world.ask(SOON).unwrap();
    assert_eq!(
        given,
        json!({"offer": "things", "to": "Taker", "input": {"n": 1}})
    );
    assert_eq!(world.delivered(), 1);

    world.allow(false);
    assert!(world.ask(SOON).is_err());
    assert_eq!(world.delivered(), 1);
}

#[test]
fn only_a_declared_link_can_be_asked() {
    let world = World::new();
    world.allow(true);
    let ctx = world.ctx.lock().unwrap().clone().unwrap();
    for (from, offer) in [
        ("giver", "secrets"),
        ("other", "things"),
        ("taker", "things"),
    ] {
        let error = ctx
            .offers()
            .ask(from, offer, Value::Null, SOON, |_| {
                unreachable!("never called")
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Prerequisite, "{from} {offer}");
    }
}

#[test]
fn an_asker_may_see_why_the_giver_could_not_give_allowed_or_not() {
    let world = World::new();
    let ctx = world.ctx.lock().unwrap().clone().unwrap();
    let why = |from| ctx.offers().unavailable(from, "things");
    assert_eq!(why("giver"), None);
    *world.giver.unready.lock().unwrap() = Some("Fill it first.");
    assert_eq!(why("giver"), Some("Fill it first.".into()));
    world.enable("giver", false);
    assert_eq!(why("giver"), Some("Giver is turned off.".into()));
    // Nothing declared, nothing to say.
    assert_eq!(why("other"), None);
}

#[test]
fn an_asker_hears_how_the_work_goes_before_its_answer() {
    let world = World::new();
    world.allow(true);
    let ctx = world.ctx.lock().unwrap().clone().unwrap();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (sent, answered) = mpsc::channel();
    let into = heard.clone();
    ctx.offers()
        .ask_heard(
            "giver",
            "things",
            Value::Null,
            SOON,
            move |progress| into.lock().unwrap().push(progress),
            move |result| sent.send(result).unwrap(),
        )
        .unwrap();
    assert!(answered.recv_timeout(SOON).unwrap().is_ok());
    assert_eq!(
        *heard.lock().unwrap(),
        [Progress::Step("Looking".into()), Progress::Spent(0.25)]
    );
}

#[test]
fn a_giver_that_is_off_says_so() {
    let world = World::new();
    world.allow(true);
    world.enable("giver", false);
    let error = world.ask(SOON).unwrap_err();
    assert_eq!(error.message, "Giver is turned off.");
    assert_eq!(world.delivered(), 0);
}

#[test]
fn a_giver_has_its_own_word_for_why_not() {
    let world = World::new();
    world.allow(true);
    *world.giver.how.lock().unwrap() = How::Refuses;
    assert_eq!(world.ask(SOON).unwrap_err().message, "Nothing is there.");
}

#[test]
fn a_slow_giver_is_given_up_on_and_nothing_counts_as_given() {
    let world = World::new();
    world.allow(true);
    *world.giver.how.lock().unwrap() = How::Slow;
    let started = Instant::now();
    let error = world.ask(Duration::from_millis(100)).unwrap_err();
    assert!(started.elapsed() < Duration::from_millis(550));
    assert_eq!(error.code, ErrorCode::Io);
    assert_eq!(error.message, "Giver took too long to answer.");
    thread::sleep(Duration::from_millis(700));
    assert_eq!(world.delivered(), 0);
}

#[test]
fn a_giver_that_panics_is_contained() {
    let world = World::new();
    world.allow(true);
    *world.giver.how.lock().unwrap() = How::PanicsLater;
    let error = world.ask(SOON).unwrap_err();
    assert_eq!(error.code, ErrorCode::ModuleFailed);
    // What it does off its lock does not take the module down.
    *world.giver.how.lock().unwrap() = How::Gives;
    assert!(world.ask(SOON).is_ok());

    *world.giver.how.lock().unwrap() = How::PanicsAtOnce;
    assert_eq!(world.ask(SOON).unwrap_err().code, ErrorCode::ModuleFailed);
    let modules = world.call("modules_list", Value::Null).unwrap();
    assert_eq!(modules[0]["status"]["state"], "failed");
    assert_eq!(modules[1]["status"]["state"], "on");
}

#[test]
fn an_offer_is_no_api_method() {
    let world = World::new();
    world.allow(true);
    for (method, params) in [
        ("module_query", json!({"module": "giver", "name": "things"})),
        ("module_act", json!({"module": "giver", "name": "things"})),
        ("offer", json!({"module": "giver", "name": "things"})),
    ] {
        let error = world.call(method, params).unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound, "{method}");
    }
    assert!(!api::METHODS.iter().any(|m| m.0.contains("offer")));
    assert_eq!(world.delivered(), 0);
}

#[test]
fn the_link_is_listed_with_why_it_could_not_give() {
    let world = World::new();
    assert_eq!(
        world.link(),
        json!({"from": "giver", "setting": "get_things", "unavailable": null})
    );
    *world.giver.unready.lock().unwrap() = Some("Connect an account in Giver.");
    assert_eq!(world.link()["unavailable"], "Connect an account in Giver.");
    world.enable("giver", false);
    assert_eq!(world.link()["unavailable"], "Giver is turned off.");
}

impl World {
    fn says_news(&self, offer: &str) {
        let ctx = self.giver.giving.lock().unwrap().clone().unwrap();
        ctx.offers().news(offer);
    }

    fn told(&self) -> usize {
        self.giver.told.lock().unwrap().len()
    }

    /// Waits until the taker was told `n` times, and a little more for one too many.
    fn hears(&self, n: usize) {
        let end = Instant::now() + SOON;
        while self.told() < n && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(100));
        assert_eq!(self.told(), n);
    }
}

#[test]
fn news_goes_only_along_a_link_the_user_allowed() {
    let world = World::new();
    world.says_news("things");
    world.hears(0);
    // Turning the link on is news in itself.
    world.allow(true);
    world.hears(1);
    assert_eq!(world.giver.told.lock().unwrap()[0], "giver things");
    world.says_news("things");
    world.hears(2);
    // Not of anything the giver does not offer.
    world.says_news("secrets");
    world.hears(2);
    world.allow(false);
    world.says_news("things");
    world.hears(2);
}

#[test]
fn a_taker_hears_once_when_it_starts() {
    let world = World::new();
    world.allow(true);
    world.hears(1);
    world.enable("taker", false);
    world.says_news("things");
    world.hears(1);
    world.enable("taker", true);
    world.hears(2);
}

#[test]
fn several_in_a_row_are_one_and_the_giver_waits_for_nobody() {
    let world = World::new();
    world.allow(true);
    world.hears(1);
    let gate = world.giver.gate.lock().unwrap();
    world.says_news("things");
    // The taker is in the middle of it.
    let end = Instant::now() + SOON;
    while world.told() < 2 && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(world.told(), 2);
    for _ in 0..5 {
        world.says_news("things");
    }
    drop(gate);
    world.hears(3);
}

#[test]
fn an_ask_says_that_both_modules_may_have_changed() {
    let world = World::new();
    world.allow(true);
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    world
        .engine
        .on_change(move |touched| kept.lock().unwrap().push(touched));
    world.ask(SOON).unwrap();
    // The asker's is said after its `done`, on that thread.
    let end = Instant::now() + SOON;
    for module in ["giver", "taker"] {
        while !told.lock().unwrap().contains(&Touched::Module(module)) {
            assert!(Instant::now() < end, "{:?}", told.lock().unwrap());
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The taker asks, or looks, as soon as it starts: the giver has started by then.
#[test]
fn a_giver_has_started_before_whoever_takes_from_it() {
    let dir = tempfile::tempdir().unwrap();
    let giver = Arc::new(Shared::default());
    let ctx: Arc<Mutex<Option<ModuleContext>>> = Arc::default();
    fs::write(
        dir.path().join("settings.toml"),
        "version = 1\n[giver]\nenabled = true\n[taker]\nenabled = true\n",
    )
    .unwrap();
    // Held by the giver's start: a taker that did not wait would get there first.
    let slow = giver.starting.lock().unwrap();
    let engine = Arc::new(unstarted(dir.path(), &giver, &ctx));
    let starting = {
        let engine = engine.clone();
        thread::spawn(move || engine.start_modules())
    };
    thread::sleep(Duration::from_millis(100));
    assert!(ctx.lock().unwrap().is_none(), "the taker did not wait");
    drop(slow);
    starting.join().unwrap();
    assert!(ctx.lock().unwrap().is_some());
}
