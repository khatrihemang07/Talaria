//! Invented tools and endpoints for the tests. Nothing here reaches a real service.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use talaria_ai::Runner;
use talaria_core::{AiAnswer, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AppError};

/// A temporary folder holding fake tools, their working folder and the runner's keys.
pub struct Bench {
    dir: tempfile::TempDir,
}

impl Bench {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for name in ["bin", "work", "home"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }
        Self { dir }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    /// Writes an executable script. `$T` in the body is this bench's folder.
    pub fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.path("bin").join(name);
        let text = format!("#!/bin/sh\nT='{}'\n{body}\n", self.dir.path().display());
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// A tool that records how it was called, then prints `stream` and runs `after`.
    pub fn tool(&self, name: &str, stream: &str, after: &str) {
        fs::write(self.path(&format!("{name}.stream")), stream).unwrap();
        self.script(
            name,
            &format!(
                "printf '%s\\n' \"$@\" > \"$T/args\"\n/usr/bin/env > \"$T/env\"\n/bin/pwd > \"$T/pwd\"\n\
                 prev=\nfor a in \"$@\"; do\n\
                 case \"$prev\" in\n\
                 --append-system-prompt-file) /bin/cp \"$a\" \"$T/instructions\"; /bin/ls -l \"$a\" > \"$T/instructions.mode\";;\n\
                 --output-schema) /bin/cp \"$a\" \"$T/schema\";;\n\
                 --settings) /bin/cp \"$a\" \"$T/settings\"; /bin/ls -l \"$a\" > \"$T/settings.mode\";;\n\
                 esac\nprev=\"$a\"\ndone\n\
                 /bin/cat > \"$T/stdin\"\n/bin/cat \"$T/{name}.stream\"\n{after}"
            ),
        );
    }

    pub fn environment(&self) -> Vec<(String, String)> {
        vec![("HOME".into(), self.path("home").display().to_string())]
    }

    pub fn runner(&self) -> Runner {
        Runner::new(self.path("keys"))
            .search_path(vec![self.path("bin"), "/bin".into(), "/usr/bin".into()])
            .home(self.path("home"))
            .environment(self.environment())
            .kill_grace(Duration::from_millis(400))
            .probe_timeout(Duration::from_secs(3))
    }

    pub fn request(&self) -> AiRequest {
        let mut request = AiRequest::new(
            talaria_core::AiAccess::Full,
            "test",
            "Be brief.",
            "What colour is the invented sky?",
        );
        request.folder = Some(self.path("work"));
        request.time_limit = Duration::from_secs(10);
        request
    }

    pub fn ask(&self, tool: AiTool) -> Result<AiAnswer, AppError> {
        self.runner()
            .run("c1", &target(tool), &self.request(), &AiStop::default())
    }
}

pub fn target(tool: AiTool) -> AiTarget {
    AiTarget::Tool {
        tool,
        model: None,
        token_file: None,
    }
}

pub fn endpoint(address: &str) -> AiTarget {
    AiTarget::Endpoint {
        address: address.into(),
        model: "invented-model".into(),
    }
}

/// Stops after `after`, from another thread.
pub fn stop_later(after: Duration) -> AiStop {
    let stop = AiStop::default();
    let other = stop.clone();
    thread::spawn(move || {
        thread::sleep(after);
        other.stop();
    });
    stop
}

/// Waits for something another process does.
pub fn eventually(what: &str, check: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(Instant::now() < end, "never happened: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

pub fn alive(pid: &str) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .output()
        .unwrap()
        .status
        .success()
}

pub fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// What the fake server answers.
#[derive(Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub delay: Duration,
}

impl Reply {
    pub fn ok(body: impl ToString) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: impl ToString) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.to_string(),
            delay: Duration::ZERO,
        }
    }

    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub head: String,
    pub body: String,
}

pub struct Server {
    pub address: String,
    pub seen: Arc<Mutex<Vec<Seen>>>,
    /// Set when a caller hangs up before its answer was sent.
    pub hung_up: Arc<AtomicBool>,
}

impl Server {
    /// Answers each request with the next reply, repeating the last.
    pub fn new(replies: Vec<Reply>) -> Self {
        Self::start(replies, None)
    }

    pub fn tls(replies: Vec<Reply>, config: Arc<rustls::ServerConfig>) -> Self {
        Self::start(replies, Some(config))
    }

    fn start(replies: Vec<Reply>, tls: Option<Arc<rustls::ServerConfig>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let scheme = if tls.is_some() { "https" } else { "http" };
        let address = format!("{scheme}://{}/v1", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let hung_up = Arc::new(AtomicBool::new(false));
        let (log, gone) = (seen.clone(), hung_up.clone());
        thread::spawn(move || {
            for (number, socket) in listener.incoming().flatten().enumerate() {
                let reply = replies[number.min(replies.len() - 1)].clone();
                let (log, gone, tls) = (log.clone(), gone.clone(), tls.clone());
                thread::spawn(move || match tls {
                    None => serve(socket, &reply, &log, &gone),
                    Some(config) => {
                        let connection = rustls::ServerConnection::new(config).unwrap();
                        let stream = rustls::StreamOwned::new(connection, socket);
                        serve_stream(stream, &reply, &log);
                    }
                });
            }
        });
        Self {
            address,
            seen,
            hung_up,
        }
    }

    pub fn requests(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

fn read_request(stream: &mut impl Read) -> Option<Seen> {
    let mut data = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&data).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let head = text[..end].to_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(0);
            if data.len() >= end + 4 + length {
                return Some(Seen {
                    head,
                    body: text[end + 4..].to_owned(),
                });
            }
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => data.extend_from_slice(&chunk[..n]),
        }
    }
}

fn answer(reply: &Reply) -> String {
    let mut text = format!(
        "HTTP/1.1 {} X\r\ncontent-length: {}\r\nconnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    for (name, value) in &reply.headers {
        text = text + name + ": " + value + "\r\n";
    }
    text.push_str("\r\n");
    text.push_str(&reply.body);
    text
}

fn serve(mut socket: TcpStream, reply: &Reply, log: &Mutex<Vec<Seen>>, gone: &AtomicBool) {
    let Some(seen) = read_request(&mut socket) else {
        return;
    };
    log.lock().unwrap().push(seen);
    if !reply.delay.is_zero() {
        socket.set_read_timeout(Some(reply.delay)).unwrap();
        if matches!(socket.read(&mut [0; 1]), Ok(0)) {
            gone.store(true, Ordering::SeqCst);
            return;
        }
    }
    let _ = socket.write_all(answer(reply).as_bytes());
}

fn serve_stream(mut stream: impl Read + Write, reply: &Reply, log: &Mutex<Vec<Seen>>) {
    let Some(seen) = read_request(&mut stream) else {
        return;
    };
    log.lock().unwrap().push(seen);
    thread::sleep(reply.delay);
    let _ = stream.write_all(answer(reply).as_bytes());
    let _ = stream.flush();
}
