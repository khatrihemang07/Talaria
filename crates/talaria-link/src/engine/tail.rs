//! What Tailscale says, and the one thing asked of it: serve our HTTPS port to our local
//! listener. No other entry is ever touched, and never Funnel.

use serde_json::Value;
use talaria_core::BrowserState;

use crate::{Tailscale, TailscaleError};

fn run(tailscale: &dyn Tailscale, args: &[&str]) -> Result<Value, BrowserState> {
    let text = tailscale.run(args).map_err(|e| match e {
        TailscaleError::NotInstalled => BrowserState::NotInstalled,
        TailscaleError::Failed => BrowserState::Failed,
    })?;
    serde_json::from_str(&text).map_err(|_| BrowserState::Failed)
}

/// This computer's name on the tailnet, if Tailscale can serve HTTPS under it.
pub(crate) fn name(tailscale: &dyn Tailscale) -> Result<String, BrowserState> {
    let status = run(tailscale, &["status", "--json"])?;
    if status["BackendState"] != "Running" {
        return Err(BrowserState::SignedOut);
    }
    if status["CertDomains"].as_array().is_none_or(Vec::is_empty) {
        return Err(BrowserState::NoCertificates);
    }
    let name = status["Self"]["DNSName"].as_str().unwrap_or_default();
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if name.is_empty() {
        return Err(BrowserState::Failed);
    }
    Ok(name)
}

#[derive(Debug, PartialEq, Eq)]
enum Port {
    Free,
    Ours,
    Taken,
}

/// Who has `port`, in one serve configuration (the stored one, or one session's).
fn holder(config: &Value, port: u16, target: &str) -> Port {
    let listed = config["TCP"].get(port.to_string()).is_some();
    let suffix = format!(":{port}");
    let empty = serde_json::Map::new();
    let web: Vec<(&String, &Value)> = config["Web"]
        .as_object()
        .unwrap_or(&empty)
        .iter()
        .filter(|(host, _)| host.ends_with(&suffix))
        .collect();
    let funnel = config["AllowFunnel"]
        .as_object()
        .unwrap_or(&empty)
        .iter()
        .any(|(host, on)| host.ends_with(&suffix) && on.as_bool() == Some(true));
    if !listed && web.is_empty() && !funnel {
        return Port::Free;
    }
    let ours = !funnel
        && config["TCP"][port.to_string()]["HTTPS"] == true
        && !web.is_empty()
        && web.iter().all(|(_, site)| {
            site["Handlers"].as_object().is_some_and(|h| {
                h.len() == 1 && h.get("/").is_some_and(|root| root["Proxy"] == target)
            })
        });
    if ours { Port::Ours } else { Port::Taken }
}

fn look(tailscale: &dyn Tailscale, https: u16, target: &str) -> Result<Port, BrowserState> {
    let status = run(tailscale, &["serve", "status", "--json"])?;
    let mut port = holder(&status, https, target);
    if let Some(sessions) = status["Foreground"].as_object() {
        // A foreground session is somebody else's, whatever it points at.
        if sessions
            .values()
            .any(|s| holder(s, https, target) != Port::Free)
        {
            port = Port::Taken;
        }
    }
    Ok(port)
}

fn target(local: u16) -> String {
    format!("http://127.0.0.1:{local}")
}

/// Makes `https` serve our listener on `local`, if the port is free or already ours.
pub(crate) fn serve(tailscale: &dyn Tailscale, https: u16, local: u16) -> Result<(), BrowserState> {
    let target = target(local);
    match look(tailscale, https, &target)? {
        Port::Ours => Ok(()),
        Port::Taken => Err(BrowserState::PortInUse),
        Port::Free => tailscale
            .run(&["serve", "--bg", &format!("--https={https}"), &target])
            .map(drop)
            .map_err(|_| BrowserState::Failed),
    }
}

/// Removes our port, only if it is ours.
pub(crate) fn unserve(tailscale: &dyn Tailscale, https: u16, local: u16) {
    if look(tailscale, https, &target(local)) == Ok(Port::Ours) {
        // Nothing to do if it fails: the listener behind it is closed either way.
        let _ = tailscale.run(&["serve", &format!("--https={https}"), "off"]);
    }
}
