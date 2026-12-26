//! Listeners and their connections, with every limit applied before anything is trusted.

use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdListener};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, oneshot, watch};
use tokio_rustls::TlsAcceptor;

use super::gate::Handshake;
use super::unread::Unread;
use super::{Inner, app, web};
use crate::net::tls::public_key_of;
use crate::net::wire::MOST_HEAD;

/// A running listener. Dropping it stops accepting; the connections it accepted carry on.
pub(crate) struct Listening {
    pub port: u16,
    stop: oneshot::Sender<()>,
    done: mpsc::Receiver<()>,
    end: watch::Sender<bool>,
}

impl Listening {
    /// Stops accepting; with `wait`, returns once the port is closed. With `end_connections`,
    /// those already open finish the answer they are writing and close.
    pub(crate) fn close(self, end_connections: bool, wait: bool) {
        if end_connections {
            let _ = self.end.send(true);
        }
        drop(self.stop);
        if wait {
            let _ = self.done.recv_timeout(Duration::from_secs(2));
        }
    }
}

/// The first of `ports` that can be had on `address`.
pub(crate) fn bind(address: Ipv4Addr, ports: &[u16]) -> Option<StdListener> {
    ports.iter().find_map(|&port| {
        let listener = StdListener::bind(SocketAddr::from((address, port))).ok()?;
        listener.set_nonblocking(true).ok()?;
        Some(listener)
    })
}

/// Which routes a listener serves.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    App,
    Browser,
}

/// Accepts on `listener` until closed.
pub(crate) fn listen(inner: &Arc<Inner>, listener: StdListener, kind: Kind) -> Option<Listening> {
    let _runtime = inner.handle.enter();
    let port = listener.local_addr().ok()?.port();
    let listener = TcpListener::from_std(listener).ok()?;
    let (stop, mut stopped) = oneshot::channel();
    let (finished, done) = mpsc::channel();
    let (end, ending) = watch::channel(false);
    let inner = inner.clone();
    tokio::spawn(async move {
        loop {
            let accepted = tokio::select! {
                _ = &mut stopped => break,
                accepted = listener.accept() => accepted,
            };
            let Ok((tcp, from)) = accepted else {
                // Out of file handles or the like: do not spin.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            match kind {
                Kind::App => {
                    let turn = inner.gate.handshake(from.ip());
                    tokio::spawn(secured(inner.clone(), tcp, from.ip(), turn, ending.clone()));
                }
                // Over the limit, the connection is dropped before a byte is read.
                Kind::Browser => {
                    if let Ok(place) = inner.gate.browsers.clone().try_acquire_owned() {
                        tokio::spawn(plain(inner.clone(), tcp, ending.clone(), place));
                    }
                }
            }
        }
        drop(listener);
        let _ = finished.send(());
    });
    Some(Listening {
        port,
        stop,
        done,
        end,
    })
}

async fn secured(
    inner: Arc<Inner>,
    tcp: TcpStream,
    from: IpAddr,
    mut turn: Handshake,
    end: watch::Receiver<bool>,
) {
    let _open = inner.connection();
    let acceptor = TlsAcceptor::from(inner.tls.clone());
    let tcp = Unread::new(tcp, inner.config.pace.unread);
    let accept = tokio::time::timeout(inner.config.pace.request, acceptor.accept(tcp));
    let tls = tokio::select! {
        _ = &mut turn.pushed_out => return,
        tls = accept => tls,
    };
    drop(turn);
    let Ok(Ok(tls)) = tls else {
        return;
    };
    let certificates = tls.get_ref().1.peer_certificates();
    let Some(key) = certificates.and_then(|c| public_key_of(c.first()?)) else {
        return;
    };
    let known = {
        let state = inner.state();
        state.store.by_key(&key).is_some() || state.store.was_removed(&key)
    };
    let (mut _paired, mut _stranger) = (None, None);
    if known {
        let Ok(place) = inner.gate.paired.clone().try_acquire_owned() else {
            return;
        };
        _paired = Some(place);
    } else {
        let Some(place) = inner.gate.stranger(from) else {
            return;
        };
        _stranger = Some(place);
    }
    let conn = Arc::new(app::Conn::new(key));
    let mut revoked = inner.revoked.subscribe();
    let removed = {
        let inner = inner.clone();
        async move {
            while revoked.changed().await.is_ok() {
                if inner.state().store.was_removed(&key) {
                    return;
                }
            }
            std::future::pending::<()>().await;
        }
    };
    let service = {
        let (inner, end) = (inner.clone(), end.clone());
        service_fn(move |request| app::handle(inner.clone(), conn.clone(), end.clone(), request))
    };
    drive(&inner, tls, service, end, removed).await;
}

async fn plain(
    inner: Arc<Inner>,
    tcp: TcpStream,
    end: watch::Receiver<bool>,
    _place: OwnedSemaphorePermit,
) {
    let _open = inner.connection();
    let tcp = Unread::new(tcp, inner.config.pace.unread);
    let service = {
        let (inner, end) = (inner.clone(), end.clone());
        service_fn(move |request| web::handle(inner.clone(), end.clone(), request))
    };
    drive(&inner, tcp, service, end, std::future::pending()).await;
}

/// Resolves when the signal is set; never if nobody can set it any more.
pub(crate) async fn asked(signal: &mut watch::Receiver<bool>) {
    if signal.wait_for(|set| *set).await.is_err() {
        std::future::pending::<()>().await;
    }
}

async fn drive<I, S>(
    inner: &Arc<Inner>,
    io: I,
    service: S,
    mut end: watch::Receiver<bool>,
    removed: impl Future<Output = ()>,
) where
    I: AsyncRead + AsyncWrite + Unpin,
    S: hyper::service::HttpService<hyper::body::Incoming, ResBody = super::reply::Reply>,
    S::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let limit = inner.config.pace.request;
    let mut stopping = inner.stopping.subscribe();
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(limit)
        .max_buf_size(MOST_HEAD)
        .serve_connection(TokioIo::new(io), service);
    let mut connection = std::pin::pin!(connection);
    tokio::select! {
        _ = connection.as_mut() => return,
        () = asked(&mut stopping) => return,
        () = asked(&mut end) => {}
        () = removed => {}
    }
    connection.as_mut().graceful_shutdown();
    tokio::select! {
        _ = connection => {}
        () = asked(&mut stopping) => {}
        () = tokio::time::sleep(limit) => {}
    }
}
