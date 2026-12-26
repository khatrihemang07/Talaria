//! The browser listener's routes, on 127.0.0.1 behind Tailscale. Every request must name the
//! tailnet host; calls and the change stream need the cookie.

use std::convert::Infallible;
use std::sync::Arc;

use hyper::body::Incoming;
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use talaria_core::{AppError, DeviceKind, ErrorCode};
use tokio::sync::watch;

use super::app::{self, Attempt};
use super::reply::{self, Reply};
use super::{Inner, store};
use crate::net::{hex, random, sha256};
use crate::pair::link::base64url;

const SECURITY: [(&str, &str); 3] = [
    (
        "content-security-policy",
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    ),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
];

/// 400 days, the longest browsers keep a cookie.
const COOKIE_LIFE: u32 = 34_560_000;

pub(crate) async fn handle(
    inner: Arc<Inner>,
    end: watch::Receiver<bool>,
    request: Request<Incoming>,
) -> Result<Response<Reply>, Infallible> {
    let mut response = route(inner, end, request).await;
    for (name, value) in SECURITY {
        response.headers_mut().insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    Ok(response)
}

fn text<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

/// The cookie is named for the port, so the real app and the Sandbox do not share one.
fn cookie_name(inner: &Inner) -> String {
    format!("__Host-talaria-{}", inner.config.https_port)
}

fn token_of(inner: &Inner, headers: &HeaderMap) -> Option<String> {
    let name = cookie_name(inner);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| {
            let (found, value) = pair.trim().split_once('=')?;
            (found == name).then(|| value.to_owned())
        })
}

fn set_cookie(inner: &Inner, response: &mut Response<Reply>, token: &str) {
    let cookie = format!(
        "{}={token}; Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age={COOKIE_LIFE}",
        cookie_name(inner)
    );
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
}

async fn route(
    inner: Arc<Inner>,
    end: watch::Receiver<bool>,
    request: Request<Incoming>,
) -> Response<Reply> {
    let name = inner.state().browser_name.clone();
    let Some(host) = name.map(|n| inner.browser_host(&n)) else {
        return reply::refused(StatusCode::MISDIRECTED_REQUEST);
    };
    let headers = request.headers();
    let mut hosts = headers.get_all(header::HOST).iter();
    let named = hosts
        .next()
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| h.eq_ignore_ascii_case(&host));
    if !named || hosts.next().is_some() {
        return reply::refused(StatusCode::MISDIRECTED_REQUEST);
    }
    let ours = format!("https://{host}");
    if headers
        .get_all(header::ORIGIN)
        .iter()
        .any(|o| !o.as_bytes().eq_ignore_ascii_case(ours.as_bytes()))
    {
        return reply::refused(StatusCode::FORBIDDEN);
    }
    let method = request.method().clone();
    let json_body = text(headers, &header::CONTENT_TYPE)
        .and_then(|t| t.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"));
    if method == Method::POST && !json_body {
        return reply::refused(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let path = request.uri().path().to_owned();
    let token = token_of(&inner, headers);
    match (&method, path.as_str()) {
        (&Method::POST, "/pair") => pair(inner, request).await,
        (&Method::POST, "/call") | (&Method::GET, "/changes") => {
            let device = token.as_deref().and_then(|t| {
                let state = inner.state();
                state
                    .store
                    .by_token(t)
                    .map(|d| (d.id.clone(), d.name.clone()))
            });
            let Some(((id, name), token)) = device.zip(token) else {
                return reply::error(&AppError::new(
                    ErrorCode::NotPaired,
                    "This browser is not paired with your Mac.",
                ));
            };
            let mut response = if method == Method::POST {
                app::call(inner.clone(), id, name, request.into_body()).await
            } else {
                app::changes(inner.clone(), id, end)
            };
            if response.status() != StatusCode::UNAUTHORIZED {
                set_cookie(&inner, &mut response, &token);
            }
            response
        }
        (&Method::GET, "/hello") => reply::json(StatusCode::OK, &inner.hello()),
        (&Method::GET | &Method::HEAD, path) => file(&inner, path),
        _ => reply::refused(StatusCode::METHOD_NOT_ALLOWED),
    }
}

/// The interface's files are public.
fn file(inner: &Inner, path: &str) -> Response<Reply> {
    let path = match path {
        "/" | "/pair" => "/index.html",
        path => path,
    };
    match inner.config.web.get(path) {
        Some(file) => reply::whole(StatusCode::OK, &file.content_type, file.body),
        None => reply::whole(StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    }
}

/// What a browser calls itself, from what it says it runs on. `touch` is the page saying the
/// screen is touched: an iPad's Safari claims to be a Mac.
fn browser_name(agent: &str, touch: bool) -> &'static str {
    if touch && agent.contains("Macintosh") {
        return "iPad browser";
    }
    [
        ("iPad", "iPad browser"),
        ("iPhone", "iPhone browser"),
        ("Android", "Android browser"),
        ("Macintosh", "Mac browser"),
        ("Windows", "Windows browser"),
        ("Linux", "Linux browser"),
    ]
    .iter()
    .find(|(sign, _)| agent.contains(sign))
    .map_or("Web browser", |(_, name)| name)
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Offer {
    secret: Option<String>,
    code: Option<String>,
    touch: Option<bool>,
}

async fn pair(inner: Arc<Inner>, request: Request<Incoming>) -> Response<Reply> {
    let agent = text(request.headers(), &header::USER_AGENT)
        .unwrap_or_default()
        .to_owned();
    let serial = {
        let state = inner.state();
        state
            .code
            .current_for(DeviceKind::Browser)
            .map(|s| s.serial)
    };
    let Some(serial) = serial else {
        return reply::error(&app::gone());
    };
    let attempt = Attempt::new(inner.clone(), serial);
    let body = match app::read(&inner, request.into_body(), app::MOST_PAIRING).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let offer: Offer = serde_json::from_slice(&body).unwrap_or_default();
    let right = {
        let state = inner.state();
        state
            .code
            .current_for(DeviceKind::Browser)
            .is_some_and(|s| s.matches(offer.secret.as_deref(), offer.code.as_deref()))
    };
    if let Err(e) = attempt.settle(right) {
        return reply::error(&e);
    }
    let Some((id, token)) = random::<16>().zip(random::<32>()) else {
        return reply::error(&app::gone());
    };
    let token = base64url(&token);
    let name = browser_name(&agent, offer.touch == Some(true));
    let device = store::Device {
        id: hex(&id),
        name: name.into(),
        kind: DeviceKind::Browser,
        key: None,
        token: Some(sha256(token.as_bytes())),
        last_seen: None,
        seen_at: 0,
    };
    let add = inner.clone();
    let stored = tokio::task::spawn_blocking(move || add.add(device).map(|()| add.hello()));
    match stored.await {
        Ok(Ok(hello)) => {
            let mut response = reply::json(StatusCode::OK, &json!({ "name": hello.name }));
            set_cookie(&inner, &mut response, &token);
            response
        }
        Ok(Err(e)) => reply::error(&e),
        Err(_) => reply::error(&app::gone()),
    }
}
