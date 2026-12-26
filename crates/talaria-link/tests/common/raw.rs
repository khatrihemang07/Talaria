//! A client that says whatever a test tells it to, for trying what a real companion never would.

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use serde_json::{Value, json};
use talaria_link::net::identity::{DeviceIdentity, PublicKey};
use talaria_link::net::tls::{Trust, client_config, public_key_of};
use talaria_link::net::{hex, unhex};
use talaria_link::pair::exchange::{Exchange, Side};
use talaria_link::pair::link::PairLink;

pub struct Answer {
    pub status: u16,
    /// The head, in lower case.
    pub head: String,
    pub body: String,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(": "))
    }
}

/// Reads one answer; `None` if the connection ended or went quiet first.
pub fn read_answer(from: &mut impl Read) -> Option<Answer> {
    let mut data = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&data);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let status = head.split(' ').nth(1)?.parse().ok()?;
            let lower = head.to_ascii_lowercase();
            let length: usize = lower
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .and_then(|l| l.trim().parse().ok())
                .unwrap_or(0);
            if body.len() >= length {
                // Cookies are case sensitive, so their line is kept as sent.
                let cookie = head
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("set-cookie: "))
                    .map(|l| format!("\nraw-cookie: {}", &l[12..]))
                    .unwrap_or_default();
                return Some(Answer {
                    status,
                    head: lower + &cookie,
                    body: body.into(),
                });
            }
        }
        match from.read(&mut buffer) {
            Ok(0) | Err(_) => return None,
            Ok(read) => data.extend_from_slice(&buffer[..read]),
        }
    }
}

pub fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> String {
    let mut out = format!("{method} {path} HTTP/1.1\r\n");
    for (name, value) in headers {
        // Writing to a String cannot fail.
        let _ = write!(out, "{name}: {value}\r\n");
    }
    if !body.is_empty() {
        let _ = write!(out, "content-length: {}\r\n", body.len());
    }
    out + "\r\n" + body
}

pub fn tcp(port: u16) -> TcpStream {
    let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    tcp
}

/// A TLS connection to the app port under a key of its own.
pub struct Raw {
    pub tls: StreamOwned<ClientConnection, TcpStream>,
    pub identity: Arc<DeviceIdentity>,
}

impl Raw {
    pub fn connect(port: u16) -> Self {
        Self::with(port, Arc::new(DeviceIdentity::generate().unwrap()))
    }

    pub fn with(port: u16, identity: Arc<DeviceIdentity>) -> Self {
        let trust = Trust::new();
        trust.set_open(true);
        let config = client_config(&identity, &trust).unwrap();
        let name = ServerName::try_from("talaria.local").unwrap();
        let connection = ClientConnection::new(Arc::clone(&config), name).unwrap();
        Self {
            tls: StreamOwned::new(connection, tcp(port)),
            identity,
        }
    }

    pub fn write(&mut self, text: &str) -> bool {
        self.tls.write_all(text.as_bytes()).is_ok() && self.tls.flush().is_ok()
    }

    pub fn ask(&mut self, method: &str, path: &str, body: &str) -> Option<Answer> {
        let headers = [
            ("host", "talaria.local"),
            ("content-type", "application/json"),
        ];
        if !self.write(&request(method, path, &headers, body)) {
            return None;
        }
        read_answer(&mut self.tls)
    }

    /// The Mac's key, once something has been exchanged.
    pub fn engine_key(&self) -> PublicKey {
        public_key_of(&self.tls.conn.peer_certificates().unwrap()[0]).unwrap()
    }
}

/// Pairs a device of the test's own with the code `link` shows, and returns its identity.
pub fn pair(link: &str) -> Arc<DeviceIdentity> {
    let link = PairLink::read(link).unwrap();
    let mut raw = Raw::connect(link.port);
    let exchange = Exchange::start(Side::Companion, &link.secret);
    let start = json!({
        "step": "start", "by": "qr", "sandbox": false, "spake": hex(exchange.message()),
    });
    let reply = raw.ask("POST", "/pair", &start.to_string()).unwrap();
    let reply: Value = serde_json::from_str(&reply.body).unwrap();
    let theirs = unhex(reply["spake"].as_str().unwrap()).unwrap();
    let engine = raw.engine_key();
    let shared = exchange
        .finish(&theirs, &raw.identity.public_key(), &engine)
        .unwrap();
    let finish = json!({
        "step": "finish", "proof": hex(&shared.proof(Side::Companion)), "name": "Test device",
    });
    let done = raw.ask("POST", "/pair", &finish.to_string()).unwrap();
    assert_eq!(done.status, 200, "{}", done.body);
    raw.identity
}
