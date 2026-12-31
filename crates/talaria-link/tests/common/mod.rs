//! A Mac with a made-up module, a phone, and what stands between them.
// Test helpers may stop the test on the spot, and not every test file uses all of them.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

pub mod proxy;
pub mod raw;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talaria_core::{
    AppError, Caller, Change, Device, Engine, Manifest, Module, ModuleContext, Now, Platform,
};
use talaria_link::{
    Addresses, Companion, Link, LinkConfig, Pace, Tailscale, TailscaleError, Vault, WebFile,
    WebFiles,
};
use tempfile::TempDir;

/// Long enough that only a real hang reaches it.
const PATIENCE: Duration = Duration::from_secs(10);

/// Every wait shortened.
pub fn pace() -> Pace {
    let ms = Duration::from_millis;
    Pace {
        code_life: ms(60_000),
        request: ms(1500),
        heartbeat: ms(50),
        silence: ms(500),
        connect: ms(1000),
        answer: ms(3000),
        retry_for: ms(4000),
        retry_gap: ms(30),
        backoff: vec![ms(50), ms(100)],
        backoff_steady: ms(200),
        unread: ms(5000),
        told_grace: ms(300),
        idle: ms(5000),
        last_seen_every: ms(0),
        command: ms(1000),
    }
}

/// What the module has been asked to do.
#[derive(Default)]
pub struct Book {
    pub notes: Mutex<Vec<String>>,
    pub added: AtomicUsize,
    /// While set, `add_slowly` waits for it.
    pub gate: Mutex<Option<Receiver<()>>>,
    /// Told when `add_slowly` has started.
    pub entered: Mutex<Option<Sender<()>>>,
    /// The size of what `big` answers.
    pub big: AtomicUsize,
}

impl Book {
    /// Makes the next `add_slowly` wait; returns "it has started" and "let it go".
    pub fn hold(&self) -> (Receiver<()>, Sender<()>) {
        let (entered, started) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        *self.entered.lock().unwrap() = Some(entered);
        *self.gate.lock().unwrap() = Some(gate);
        (started, release)
    }
}

struct Notes {
    book: Arc<Book>,
    contract: &'static str,
}

impl Module for Notes {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "notes",
            name: "Notes",
            description: "Invented notes",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: self.contract,
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[],
        }
    }

    fn start(&mut self, _: ModuleContext) -> Result<(), AppError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        match name {
            "list" => Ok(json!(*self.book.notes.lock().unwrap())),
            "one" => Ok(json!({ "id": input["id"] })),
            "big" => Ok(json!("x".repeat(self.book.big.load(Ordering::SeqCst)))),
            _ => Err(AppError::not_found("There is no such thing.")),
        }
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        if name == "add_slowly" {
            if let Some(entered) = self.book.entered.lock().unwrap().take() {
                let _ = entered.send(());
            }
            let gate = self.book.gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.recv_timeout(PATIENCE);
            }
        }
        let text = input["text"]
            .as_str()
            .ok_or_else(|| AppError::validation("A note needs some text."))?;
        self.book.notes.lock().unwrap().push(text.into());
        self.book.added.fetch_add(1, Ordering::SeqCst);
        Ok(Change {
            message: "Note added.".into(),
            title: "Note added".into(),
            detail: "Notes".into(),
            item: None,
            undo: None,
        })
    }
}

/// An engine with the Notes module turned on.
pub fn engine(dir: &Path, sandbox: bool, book: &Arc<Book>, contract: &'static str) -> Arc<Engine> {
    let device = Device {
        version: "0.0.1".into(),
        sandbox,
        device_name: "Sam's Mac".into(),
        capabilities: BTreeSet::new(),
        platform: Platform::Macos,
        can_be_engine: true,
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let module = Notes {
        book: book.clone(),
        contract,
    };
    let engine = Arc::new(Engine::new(dir, vec![Box::new(module)], device).unwrap());
    let here = Caller::here(&engine);
    engine.set_enabled(&here, "notes", true).unwrap();
    engine
}

/// The addresses the Mac gives out, which a test may change.
pub struct Given(pub Mutex<Vec<String>>);

impl Addresses for Given {
    fn current(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

struct Pages;

impl WebFiles for Pages {
    fn get(&self, path: &str) -> Option<WebFile> {
        let (content_type, body) = match path {
            "/index.html" => ("text/html", "<!doctype html><title>Talaria</title>"),
            "/app.js" => ("text/javascript", "export {};"),
            _ => return None,
        };
        Some(WebFile {
            content_type: content_type.into(),
            body: body.into(),
        })
    }
}

/// A Tailscale that says what a test tells it to, and remembers what was asked.
pub struct FakeTailscale {
    pub status: Mutex<Result<String, TailscaleError>>,
    pub serve: Mutex<String>,
    pub asked: Mutex<Vec<String>>,
}

pub const RUNNING: &str = r#"{"BackendState":"Running","CertDomains":["sams-mac.example.ts.net"],
    "Self":{"DNSName":"sams-mac.example.ts.net."}}"#;

impl Default for FakeTailscale {
    fn default() -> Self {
        Self {
            status: Mutex::new(Ok(RUNNING.into())),
            serve: Mutex::new("{}".into()),
            asked: Mutex::default(),
        }
    }
}

impl FakeTailscale {
    /// The commands that changed something.
    pub fn changes(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        let changing = asked.iter().filter(|a| !a.contains("status"));
        changing.cloned().collect()
    }
}

impl Tailscale for FakeTailscale {
    fn run(&self, args: &[&str]) -> Result<String, TailscaleError> {
        self.asked.lock().unwrap().push(args.join(" "));
        match args {
            ["status", "--json"] => self.status.lock().unwrap().clone(),
            ["serve", "status", "--json"] => Ok(self.serve.lock().unwrap().clone()),
            ["serve", "--bg", https, target] => {
                let port = https.trim_start_matches("--https=");
                *self.serve.lock().unwrap() = json!({
                    "TCP": { port: { "HTTPS": true } },
                    "Web": { format!("sams-mac.example.ts.net:{port}"):
                        { "Handlers": { "/": { "Proxy": target } } } },
                })
                .to_string();
                Ok(String::new())
            }
            ["serve", _, "off"] => {
                *self.serve.lock().unwrap() = "{}".into();
                Ok(String::new())
            }
            _ => Err(TailscaleError::Failed),
        }
    }
}

/// The Mac.
pub struct Mac {
    pub dir: TempDir,
    pub book: Arc<Book>,
    pub engine: Arc<Engine>,
    pub link: Arc<Link>,
    pub given: Arc<Given>,
    pub tailscale: Arc<FakeTailscale>,
    pub sandbox: bool,
    pub pace: Pace,
    pub app_port: u16,
    pub contract: &'static str,
    changed: Receiver<()>,
}

/// How a Mac is set up.
pub struct MacSetup {
    pub sandbox: bool,
    pub app_port: u16,
    pub browser_port: u16,
    /// What Tailscale is already serving.
    pub serving: String,
    pub pace: Pace,
}

impl Default for MacSetup {
    fn default() -> Self {
        Self {
            sandbox: false,
            app_port: 0,
            browser_port: 0,
            serving: "{}".into(),
            pace: pace(),
        }
    }
}

fn start_link(
    engine: &Arc<Engine>,
    dir: &Path,
    setup: &MacSetup,
    given: &Arc<Given>,
    tailscale: &Arc<FakeTailscale>,
) -> (Arc<Link>, Receiver<()>) {
    let config = LinkConfig {
        data_dir: dir.join("link"),
        sandbox: setup.sandbox,
        app_port: setup.app_port,
        browser_port: setup.browser_port,
        https_port: 47413,
        web: Arc::new(Pages),
        tailscale: tailscale.clone(),
        addresses: given.clone(),
        pace: setup.pace.clone(),
    };
    let link = Link::start(engine.clone(), config).unwrap();
    let (tell, changed) = mpsc::channel();
    link.on_change(move || {
        let _ = tell.send(());
    });
    let weak = Arc::downgrade(&link);
    engine.on_change(move |touched| {
        if let Some(link) = weak.upgrade() {
            link.changed(touched);
        }
    });
    (link, changed)
}

impl Mac {
    pub fn new() -> Self {
        Self::with(MacSetup::default())
    }

    pub fn with(setup: MacSetup) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let book = Arc::new(Book::default());
        let engine = engine(dir.path(), setup.sandbox, &book, "v1");
        let given = Arc::new(Given(Mutex::new(vec!["127.0.0.1".into()])));
        let tailscale = Arc::new(FakeTailscale::default());
        tailscale.serve.lock().unwrap().clone_from(&setup.serving);
        let (link, changed) = start_link(&engine, dir.path(), &setup, &given, &tailscale);
        Self {
            dir,
            book,
            engine,
            link,
            given,
            tailscale,
            sandbox: setup.sandbox,
            pace: setup.pace,
            app_port: setup.app_port,
            contract: "v1",
            changed,
        }
    }

    /// Quits Talaria and opens it again on the same data.
    pub fn restart(&mut self) {
        self.link.stop();
        self.engine.shutdown();
        // The old engine must let go of its database before the new one opens it.
        let empty = tempfile::tempdir().unwrap();
        let spare = engine(empty.path(), self.sandbox, &self.book, "v1");
        let setup = MacSetup {
            sandbox: self.sandbox,
            app_port: self.app_port,
            pace: self.pace.clone(),
            ..MacSetup::default()
        };
        let (placeholder, _) =
            start_link(&spare, empty.path(), &setup, &self.given, &self.tailscale);
        self.link = placeholder;
        self.engine = spare;
        let engine = engine(self.dir.path(), self.sandbox, &self.book, self.contract);
        let (link, changed) = start_link(
            &engine,
            self.dir.path(),
            &setup,
            &self.given,
            &self.tailscale,
        );
        self.engine = engine;
        self.link = link;
        self.changed = changed;
    }

    /// A call from the Mac's own window.
    pub fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        self.link
            .dispatch(&Caller::here(&self.engine), method, params)
    }

    pub fn devices(&self) -> Value {
        self.call("devices_list", Value::Null).unwrap()
    }

    /// Waits until the devices look as `wanted`.
    pub fn wait(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + PATIENCE;
        loop {
            let view = self.devices();
            if wanted(&view) {
                return view;
            }
            assert!(Instant::now() < end, "the Mac never got there: {view}");
            let _ = self.changed.recv_timeout(Duration::from_millis(200));
        }
    }

    /// Waits until nothing listens on `port`.
    pub fn wait_closed(&self, port: u16) {
        let end = Instant::now() + PATIENCE;
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            assert!(Instant::now() < end, "the Mac never stopped listening");
            let _ = self.changed.recv_timeout(Duration::from_millis(50));
        }
    }

    /// Shows a code for Android and returns the QR's text and the digits.
    pub fn show_code(&self) -> (String, String) {
        let view = self
            .call("device_pair_start", json!({ "kind": "android" }))
            .unwrap();
        let digits = view["pairing"]["code"].as_str().unwrap().to_owned();
        (self.link.pairing_link().unwrap(), digits)
    }

    /// The port companions reach, from the QR's text.
    pub fn port(link: &str) -> u16 {
        let port = link.split("&p=").nth(1).unwrap();
        port.split('&').next().unwrap().parse().unwrap()
    }

    pub fn device_id(&self, name: &str) -> String {
        let view = self.devices();
        let all = view["devices"].as_array().unwrap();
        let found = all.iter().find(|d| d["name"] == name).unwrap();
        found["id"].as_str().unwrap().into()
    }
}

/// A phone's keystore.
pub struct Keystore(pub [u8; 32], pub &'static str);

impl Vault for Keystore {
    fn key(&self) -> Result<[u8; 32], AppError> {
        Ok(self.0)
    }

    fn device_name(&self) -> String {
        self.1.into()
    }
}

/// The phone.
pub struct Phone {
    pub dir: TempDir,
    pub companion: Arc<Companion>,
    changed: Receiver<()>,
}

fn open(dir: &Path, sandbox: bool, key: u8, pace: Pace) -> (Arc<Companion>, Receiver<()>) {
    let vault = Arc::new(Keystore([key; 32], "Sam's phone"));
    let companion = Arc::new(Companion::open(dir.into(), sandbox, vault, pace));
    let (tell, changed) = mpsc::channel();
    companion.on_change(move |_| {
        let _ = tell.send(());
    });
    (companion, changed)
}

impl Phone {
    pub fn new() -> Self {
        Self::with(false, pace())
    }

    pub fn with(sandbox: bool, pace: Pace) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (companion, changed) = open(dir.path(), sandbox, 7, pace);
        Self {
            dir,
            companion,
            changed,
        }
    }

    /// Closes the app, keeping what it stored.
    pub fn close(self) -> TempDir {
        let companion = Arc::into_inner(self.companion).expect("nothing else holds the app");
        drop(companion);
        self.dir
    }

    /// Opens a closed app again.
    pub fn opened(dir: TempDir) -> Self {
        let (companion, changed) = open(dir.path(), false, 7, pace());
        Self {
            dir,
            companion,
            changed,
        }
    }

    /// Closes the app and opens it again, with a keystore holding `key`.
    pub fn reopen(&mut self, key: u8) {
        let (companion, changed) = open(self.dir.path(), false, key, pace());
        self.companion = companion;
        self.changed = changed;
    }

    /// A phone already paired with `mac`, its change stream open.
    pub fn paired(mac: &Mac) -> Self {
        Self::paired_at(mac, pace())
    }

    pub fn paired_at(mac: &Mac, pace: Pace) -> Self {
        let phone = Self::with(false, pace);
        let (link, _) = mac.show_code();
        phone.companion.pair_link(&link).unwrap();
        mac.wait(|v| {
            let all = v["devices"].as_array().unwrap();
            all.iter().all(|d| d["connected"] == true)
        });
        phone
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        self.companion.call(method, params)
    }

    pub fn add(&self, text: &str) -> Result<Value, AppError> {
        self.call("module_act", act("add", text))
    }

    pub fn list(&self) -> Result<Value, AppError> {
        self.call("module_query", list())
    }

    /// Waits until `wanted` holds, woken by the companion's changes.
    pub fn wait(&self, what: &str, wanted: impl Fn(&Companion) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !wanted(&self.companion) {
            assert!(Instant::now() < end, "the phone never saw: {what}");
            let _ = self.changed.recv_timeout(Duration::from_millis(100));
        }
    }

    pub fn wait_reachable(&self) {
        self.wait("the Mac", |c| c.status().reachable);
    }

    /// Forgets the changes heard so far.
    pub fn drain(&self) {
        while self.changed.try_recv().is_ok() {}
    }

    pub fn heard(&self) -> bool {
        self.changed.recv_timeout(PATIENCE).is_ok()
    }
}

pub fn act(name: &str, text: &str) -> Value {
    json!({ "module": "notes", "name": name, "input": { "text": text } })
}

pub fn list() -> Value {
    json!({ "module": "notes", "name": "list", "input": null })
}
