//! Pairing from the device's side: reach the engine, then the exchange of `docs/companion-link.md`.

use std::sync::Arc;

use hyper::body::Bytes;
use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode};

use super::conn::{self, Conn};
use crate::Pace;
use crate::net::address::Address;
use crate::net::identity::{DeviceIdentity, PublicKey};
use crate::net::tls::{self, Trust};
use crate::net::wire::{self, Hello};
use crate::net::{hex, unhex};
use crate::pair::code;
use crate::pair::exchange::{Exchange, Side};
use crate::pair::link::PairLink;

/// What a successful pairing gives.
pub(crate) struct Paired {
    pub key: PublicKey,
    /// What the engine calls this device.
    pub id: Option<String>,
    pub name: String,
    pub addresses: Vec<String>,
    pub port: u16,
    pub contract: String,
}

/// What this device offers and how it proves it.
pub(crate) struct Offer<'a> {
    pub identity: &'a DeviceIdentity,
    pub sandbox: bool,
    pub name: String,
    pub pace: &'a Pace,
}

fn silent() -> AppError {
    AppError::new(
        ErrorCode::Unreachable,
        "Your Mac did not answer. Check that Talaria is open on it and still showing the code, \
         and that both are on the same network.",
    )
}

fn gone() -> AppError {
    AppError::validation("That code no longer works. Choose New code on your Mac.")
}

fn other_kind(theirs_sandbox: bool) -> AppError {
    AppError::validation(if theirs_sandbox {
        "That code is from Talaria Sandbox, and this is your real Talaria. They cannot be paired."
    } else {
        "That code is from your real Talaria, and this is the Sandbox. They cannot be paired."
    })
}

impl Offer<'_> {
    pub(crate) async fn link(&self, text: &str) -> Result<Paired, AppError> {
        let link = PairLink::read(text)
            .ok_or_else(|| AppError::validation("That is not a Talaria pairing code."))?;
        if link.sandbox != self.sandbox {
            return Err(other_kind(link.sandbox));
        }
        // Nothing is sent to anyone without this key.
        let trust = Trust::new();
        trust.pin(link.key);
        let candidates = conn::candidates(&link.addresses, link.port, wire::app_port(self.sandbox));
        let (conn, key) = self.reach(candidates, &trust).await?.ok_or_else(silent)?;
        self.exchange(conn, key, link.port, "qr", &link.secret)
            .await
    }

    pub(crate) async fn typed(&self, address: &str, typed: &str) -> Result<Paired, AppError> {
        let digits =
            code::normalise(typed).ok_or_else(|| AppError::validation("The code is 8 digits."))?;
        let address = Address::parse(address).map_err(|e| AppError::validation(format!("{e}.")))?;
        // The key is learned here; the exchange is what proves it.
        let trust = Trust::new();
        trust.set_open(true);
        // With no port typed, the other kind's port is looked at only to say why.
        for sandbox in [self.sandbox, !self.sandbox] {
            let port = address.port().unwrap_or_else(|| wire::app_port(sandbox));
            let to = vec![(address.clone(), port)];
            if let Some((conn, key)) = self.reach(to, &trust).await? {
                return self.exchange(conn, key, port, "code", &digits).await;
            }
            if address.port().is_some() {
                break;
            }
        }
        Err(silent())
    }

    async fn reach(
        &self,
        candidates: Vec<(Address, u16)>,
        trust: &Trust,
    ) -> Result<Option<(Conn, PublicKey)>, AppError> {
        let config = tls::client_config(self.identity, trust).map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Pairing could not be started.")
        })?;
        Ok(conn::dial(candidates, &Arc::clone(&config), self.pace.connect).await)
    }

    /// One request of the exchange. An answer that is not one means the code is gone: the
    /// engine turns an unknown device away when it shows none.
    async fn ask(
        &self,
        conn: &mut Conn,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, AppError> {
        let body = if method == Method::GET {
            Bytes::new()
        } else {
            Bytes::from(body.to_string())
        };
        let answered = tokio::time::timeout(self.pace.request, conn.send(method, path, body)).await;
        let Ok(Ok((status, body))) = answered else {
            return Err(gone());
        };
        if status == StatusCode::OK {
            serde_json::from_slice(&body).map_err(|_| gone())
        } else {
            Err(serde_json::from_slice::<AppError>(&body).unwrap_or_else(|_| gone()))
        }
    }

    async fn exchange(
        &self,
        mut conn: Conn,
        engine: PublicKey,
        port: u16,
        by: &str,
        password: &str,
    ) -> Result<Paired, AppError> {
        let hello = self
            .ask(&mut conn, Method::GET, "/hello", &Value::Null)
            .await?;
        let hello: Hello = serde_json::from_value(hello).map_err(|_| gone())?;
        if hello.product != "talaria" || hello.protocol != 1 {
            return Err(AppError::validation(
                "Your Mac and this device run versions of Talaria that cannot work together.",
            ));
        }
        if hello.sandbox != self.sandbox {
            return Err(other_kind(hello.sandbox));
        }
        let exchange = Exchange::start(Side::Companion, password);
        let start = json!({
            "step": "start",
            "by": by,
            "sandbox": self.sandbox,
            "spake": hex(exchange.message()),
        });
        let reply = self.ask(&mut conn, Method::POST, "/pair", &start).await?;
        let theirs = reply["spake"].as_str().and_then(unhex).ok_or_else(gone)?;
        let shared = exchange
            .finish(&theirs, &self.identity.public_key(), &engine)
            .ok_or_else(gone)?;
        let finish = json!({
            "step": "finish",
            "proof": hex(&shared.proof(Side::Companion)),
            "name": self.name,
        });
        let reply = self.ask(&mut conn, Method::POST, "/pair", &finish).await?;
        let proof = reply["proof"].as_str().and_then(unhex).unwrap_or_default();
        if !shared.check(Side::Engine, &proof) {
            return Err(AppError::validation(
                "Your Mac could not be verified, so nothing was paired.",
            ));
        }
        let addresses = serde_json::from_value(reply["addresses"].clone()).unwrap_or_default();
        Ok(Paired {
            key: engine,
            id: reply["id"].as_str().map(str::to_owned),
            name: reply["name"].as_str().unwrap_or(&hello.name).to_owned(),
            addresses,
            port,
            contract: hello.contract,
        })
    }
}
