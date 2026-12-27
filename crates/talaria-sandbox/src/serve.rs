//! A small HTTP server for trying the interface in a browser. It listens on this Mac only, and
//! refuses requests that name another host or come from another site.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{AppError, Caller, Engine, ErrorCode};
use talaria_link::Link;

mod devices;

/// The port the interface's dev server runs on.
const UI_PORT: u16 = 47831;
const HEAD_LIMIT: u64 = 16 * 1024;
/// As much as the companion link takes, so that a part of a file fits.
const BODY_LIMIT: usize = talaria_link::net::wire::MOST_IN;
const DRAIN_LIMIT: u64 = 256 * 1024;
const CONNECTIONS: usize = 32;
const PATIENCE: Duration = Duration::from_secs(5);

/// A bound server, not yet answering.
pub struct Server {
    listener: TcpListener,
    site: Arc<Site>,
}

struct Site {
    engine: Arc<Engine>,
    link: Arc<Link>,
    dist: PathBuf,
    port: u16,
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Server {
    /// Listens on 127.0.0.1; port 0 picks a free one.
    pub fn bind(port: u16, engine: Engine, dist: impl Into<PathBuf>) -> io::Result<Self> {
        let own_port = port == 0;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let engine = Arc::new(engine);
        let link = devices::link(&engine, own_port)?;
        Ok(Self {
            listener,
            site: Arc::new(Site {
                engine,
                link,
                dist: dist.into(),
                port,
            }),
        })
    }

    /// The port in use.
    pub fn port(&self) -> u16 {
        self.site.port
    }

    /// Answers requests until the process ends.
    pub fn run(&self) {
        let open = Arc::new(AtomicUsize::new(0));
        for stream in self.listener.incoming().flatten() {
            if open.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
                open.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (site, open) = (self.site.clone(), open.clone());
            std::thread::spawn(move || {
                // A connection that breaks is the browser's business.
                let _ = site.serve(stream);
                open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }
}

fn refuse(status: u16, message: &str) -> Reply {
    let code = match status {
        404 => ErrorCode::NotFound,
        _ => ErrorCode::Validation,
    };
    Reply::json(status, &json!(AppError::new(code, message)))
}

impl Reply {
    fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            kind: "application/json",
            body: value.to_string().into_bytes(),
        }
    }

    fn write(&self, mut stream: impl Write, head_only: bool) -> io::Result<()> {
        let reason = if self.status == 200 { "OK" } else { "Error" };
        write!(
            stream,
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            self.status,
            self.kind,
            self.body.len()
        )?;
        if !head_only {
            stream.write_all(&self.body)?;
        }
        stream.flush()
    }
}

impl Request {
    /// The one value of a header; repeats are refused when reading.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Reads one request, or says what to answer instead.
fn read(stream: &TcpStream) -> io::Result<Result<Request, Reply>> {
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(HEAD_LIMIT);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        head.read_line(&mut line)?;
        if !line.ends_with('\n') {
            return Ok(Err(if head.limit() == 0 {
                refuse(431, "The request headers are too large.")
            } else {
                refuse(400, "The request was cut short.")
            }));
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        lines.push(line.to_string());
    }
    let bad = || refuse(400, "The request was not understood.");
    let mut start = lines.first().map(|l| l.split(' ')).into_iter().flatten();
    let (Some(method), Some(path)) = (start.next(), start.next()) else {
        return Ok(Err(bad()));
    };
    let mut request = Request {
        method: method.into(),
        path: path.into(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    for line in &lines[1..] {
        let Some((name, value)) = line.split_once(':') else {
            return Ok(Err(bad()));
        };
        let name = name.to_ascii_lowercase();
        let single = ["host", "origin", "content-length", "content-type"].contains(&name.as_str());
        if single && request.header(&name).is_some() {
            return Ok(Err(bad()));
        }
        request.headers.push((name, value.trim().into()));
    }
    if request.header("transfer-encoding").is_some() {
        return Ok(Err(bad()));
    }
    let length = match request.header("content-length").map(str::parse::<usize>) {
        None => 0,
        Some(Ok(n)) if n <= BODY_LIMIT => n,
        Some(Ok(_)) => return Ok(Err(refuse(413, "The request is too large."))),
        Some(Err(_)) => return Ok(Err(bad())),
    };
    request.body = vec![0; length];
    reader.read_exact(&mut request.body)?;
    Ok(Ok(request))
}

fn is_local_host(host: &str) -> bool {
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    (name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1")
        && port.is_none_or(|p| p.parse::<u16>().is_ok())
}

impl Site {
    fn serve(&self, stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        match read(&stream)? {
            Ok(request) => self
                .answer(&request)
                .write(&stream, request.method == "HEAD"),
            Err(reply) => {
                reply.write(&stream, false)?;
                // Closing with input unread resets the connection and loses the reply.
                stream.shutdown(Shutdown::Write)?;
                io::copy(&mut (&stream).take(DRAIN_LIMIT), &mut io::sink()).map(drop)
            }
        }
    }

    fn allows_origin(&self, origin: &str) -> bool {
        [UI_PORT, self.port].iter().any(|port| {
            origin == format!("http://localhost:{port}")
                || origin == format!("http://127.0.0.1:{port}")
        })
    }

    fn answer(&self, request: &Request) -> Reply {
        if !request.header("host").is_some_and(is_local_host) {
            return refuse(403, "Only this computer may use the dev server.");
        }
        if request
            .header("origin")
            .is_some_and(|o| !self.allows_origin(o))
        {
            return refuse(403, "Other sites may not use the dev server.");
        }
        let path = request.path.split(['?', '#']).next().unwrap_or_default();
        match (request.method.as_str(), path) {
            ("POST", "/call") => self.call(request),
            (_, "/call") => refuse(405, "Use POST."),
            ("GET" | "HEAD", _) => self.file(path),
            _ => refuse(405, "That method is not supported."),
        }
    }

    fn call(&self, request: &Request) -> Reply {
        let kind = request.header("content-type").unwrap_or_default();
        let kind = kind.split(';').next().unwrap_or_default().trim();
        if !kind.eq_ignore_ascii_case("application/json") {
            return refuse(415, "Send application/json.");
        }
        let Ok(Value::Object(mut call)) = serde_json::from_slice(&request.body) else {
            return refuse(400, "The request was not understood.");
        };
        let Some(Value::String(method)) = call.remove("method") else {
            return refuse(400, "The request names no method.");
        };
        let params = call.remove("params").unwrap_or(Value::Null);
        let caller = Caller::here(&self.engine);
        match self.link.dispatch(&caller, &method, params) {
            Ok(result) => Reply::json(200, &result),
            Err(error) => {
                let status = match error.code {
                    ErrorCode::Validation => 400,
                    ErrorCode::NotFound => 404,
                    ErrorCode::NotPaired => 401,
                    ErrorCode::Prerequisite | ErrorCode::ModuleFailed | ErrorCode::Unconfirmed => {
                        409
                    }
                    ErrorCode::Unreachable => 503,
                    ErrorCode::Io | ErrorCode::Internal | ErrorCode::Ai => 500,
                };
                Reply::json(status, &json!(error))
            }
        }
    }

    /// A built file; other addresses without an extension get the page itself.
    fn file(&self, path: &str) -> Reply {
        let missing = || refuse(404, "Not found. Has the interface been built?");
        let Some(parts) = safe_parts(path) else {
            return missing();
        };
        let mut file: PathBuf = self.dist.clone();
        file.extend(&parts);
        if !file.is_file() {
            if parts.last().is_some_and(|p| p.contains('.')) {
                return missing();
            }
            file = self.dist.join("index.html");
        }
        // Symlinks must not lead out of the folder either.
        let inside = match (file.canonicalize(), self.dist.canonicalize()) {
            (Ok(file), Ok(dist)) => file.starts_with(dist),
            _ => false,
        };
        match std::fs::read(&file) {
            Ok(body) if inside => Reply {
                status: 200,
                kind: content_type(&file),
                body,
            },
            _ => missing(),
        }
    }
}

/// The path's segments, or `None` if any could leave the folder. Percent signs are refused
/// outright: built files have plain names.
fn safe_parts(path: &str) -> Option<Vec<&str>> {
    let rest = path.strip_prefix('/')?;
    if rest.is_empty() {
        return Some(Vec::new());
    }
    rest.split('/')
        .map(|p| {
            let unsafe_part =
                p.is_empty() || p.starts_with('.') || p.contains(['\\', '%', ':', '\0']);
            (!unsafe_part).then_some(p)
        })
        .collect()
}

fn content_type(file: &Path) -> &'static str {
    match file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}
