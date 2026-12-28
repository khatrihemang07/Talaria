//! Reaching the engine: every address at once, the first that completes TLS with the key wins.
//! Connections are HTTP/1.1, kept briefly for the next call.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::client::conn::http1::{self, SendRequest};
use hyper::header;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use tokio_rustls::TlsConnector;

use crate::net::address::Address;
use crate::net::identity::PublicKey;
use crate::net::tls::{SERVER_NAME, public_key_of};
use crate::net::wire::{CONTRACT_HEADER, MOST_OUT, STATE_HEADER};

/// An open connection to the engine.
pub(crate) struct Conn {
    sender: SendRequest<Full<Bytes>>,
}

/// Why a request got no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failed {
    /// It never left this device.
    NotSent,
    /// It may have arrived, and its answer is gone with the connection.
    Lost,
    /// It may have arrived; the answer was given up on, and may only be slow.
    Slow,
}

/// A whole answer.
pub(crate) struct Answer {
    pub status: StatusCode,
    /// The contract it was made under, where the engine says.
    pub contract: String,
    /// What the engine held, where it says.
    pub state: Option<String>,
    pub body: Bytes,
}

/// What the answer's head says the engine held.
pub(crate) fn state_of(response: &Response<Incoming>) -> Option<String> {
    let state = response.headers().get(STATE_HEADER)?;
    state.to_str().ok().map(str::to_owned)
}

/// Where to try: each entry with its own port or the engine's, and the usual port too, in case
/// the engine has its own back.
pub(crate) fn candidates(entries: &[String], port: u16, usual: u16) -> Vec<(Address, u16)> {
    let mut out: Vec<(Address, u16)> = Vec::new();
    for address in entries.iter().filter_map(|e| Address::parse(e).ok()) {
        for port in [address.port().unwrap_or(port), usual] {
            if !out.iter().any(|(a, p)| *a == address && *p == port) {
                out.push((address.clone(), port));
            }
        }
    }
    out
}

async fn secured(at: SocketAddr, config: Arc<ClientConfig>) -> Option<(Conn, PublicKey)> {
    let tcp = TcpStream::connect(at).await.ok()?;
    let name = ServerName::try_from(SERVER_NAME).ok()?;
    let tls = TlsConnector::from(config).connect(name, tcp).await.ok()?;
    let key = public_key_of(tls.get_ref().1.peer_certificates()?.first()?)?;
    let (sender, connection) = http1::handshake(TokioIo::new(tls)).await.ok()?;
    // Ends when the sender is dropped or the engine closes.
    tokio::spawn(connection);
    Some((Conn { sender }, key))
}

/// The first of `candidates` that answers with a key `config` accepts, and that key.
pub(crate) async fn dial(
    candidates: Vec<(Address, u16)>,
    config: &Arc<ClientConfig>,
    within: Duration,
) -> Option<(Conn, PublicKey)> {
    let mut all = JoinSet::new();
    for (address, port) in candidates {
        let config = config.clone();
        all.spawn(async move {
            let attempt = async {
                let mut each = JoinSet::new();
                for at in address.resolve(port, within).await.ok()? {
                    each.spawn(secured(at, config.clone()));
                }
                first(each).await
            };
            tokio::time::timeout(within, attempt).await.ok().flatten()
        });
    }
    first(all).await
}

/// The first task that found something; dropping the set stops the rest.
async fn first<T: 'static>(mut tasks: JoinSet<Option<T>>) -> Option<T> {
    while let Some(done) = tasks.join_next().await {
        if let Ok(Some(found)) = done {
            return Some(found);
        }
    }
    None
}

impl Conn {
    pub(crate) fn is_open(&self) -> bool {
        !self.sender.is_closed()
    }

    /// Sends one request and returns once the head of the answer is here.
    pub(crate) async fn open(
        &mut self,
        method: Method,
        path: &str,
        body: Bytes,
    ) -> Result<Response<Incoming>, Failed> {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, SERVER_NAME)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Full::new(body))
            .map_err(|_| Failed::NotSent)?;
        self.sender.ready().await.map_err(|_| Failed::NotSent)?;
        self.sender
            .try_send_request(request)
            .await
            .map_err(|mut e| {
                if e.take_message().is_some() {
                    Failed::NotSent
                } else {
                    Failed::Lost
                }
            })
    }

    /// Sends one request and reads the whole answer.
    pub(crate) async fn send(
        &mut self,
        method: Method,
        path: &str,
        body: Bytes,
    ) -> Result<Answer, Failed> {
        let response = self.open(method, path, body).await?;
        let status = response.status();
        let contract = response.headers().get(CONTRACT_HEADER);
        let contract = contract.and_then(|c| c.to_str().ok()).map(str::to_owned);
        let state = state_of(&response);
        let body = Limited::new(response.into_body(), MOST_OUT).collect().await;
        Ok(Answer {
            status,
            contract: contract.unwrap_or_default(),
            state,
            body: body.map_err(|_| Failed::Lost)?.to_bytes(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_address_is_tried_on_its_port_and_the_usual_one() {
        let entries = ["192.168.1.20".to_owned(), "mac.local:5000".to_owned()];
        let got: Vec<(String, u16)> = candidates(&entries, 6000, 47411)
            .into_iter()
            .map(|(a, p)| (a.normalized(), p))
            .collect();
        let want = [
            ("192.168.1.20".to_owned(), 6000),
            ("192.168.1.20".to_owned(), 47411),
            ("mac.local:5000".to_owned(), 5000),
            ("mac.local:5000".to_owned(), 47411),
        ];
        assert_eq!(got, want);
    }
}
