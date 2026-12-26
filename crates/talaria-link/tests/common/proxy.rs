//! A wire between the phone and the Mac that a test can damage.

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const PASSING: u8 = 0;
/// Nothing gets through and nothing closes, as on a dead network.
const SILENT: u8 = 1;
/// Waiting for the phone to ask something.
const ARMED: u8 = 2;
/// The next thing the Mac says is lost and the connection ends.
const CUT_REPLY: u8 = 3;

#[derive(Default)]
struct Shared {
    wires: Mutex<Vec<Arc<AtomicU8>>>,
    /// New connections are accepted and then left silent.
    silent: AtomicBool,
    /// New connections are closed at once.
    refusing: AtomicBool,
    cut: AtomicUsize,
}

pub struct Proxy {
    pub port: u16,
    shared: Arc<Shared>,
}

impl Proxy {
    pub fn new(to: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let shared = Arc::<Shared>::default();
        let kept = shared.clone();
        std::thread::spawn(move || {
            for from in listener.incoming().flatten() {
                if kept.refusing.load(Ordering::SeqCst) {
                    continue;
                }
                let wire = Arc::new(AtomicU8::new(if kept.silent.load(Ordering::SeqCst) {
                    SILENT
                } else {
                    PASSING
                }));
                kept.wires.lock().unwrap().push(wire.clone());
                let target = SocketAddr::from(([127, 0, 0, 1], to));
                let Ok(to) = TcpStream::connect(target) else {
                    continue;
                };
                pump(&from, &to, wire.clone(), kept.clone(), false);
                pump(&to, &from, wire, kept.clone(), true);
            }
        });
        Self { port, shared }
    }

    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    fn set(&self, state: u8) {
        for wire in self.shared.wires.lock().unwrap().iter() {
            wire.store(state, Ordering::SeqCst);
        }
    }

    /// The connections open now go quiet without closing.
    pub fn stall(&self) {
        self.set(SILENT);
    }

    /// Nothing gets through at all, on old connections or new.
    pub fn black_hole(&self) {
        self.shared.silent.store(true, Ordering::SeqCst);
        self.stall();
    }

    /// New connections get through again; the ones that went quiet stay dead.
    pub fn mend(&self) {
        self.shared.silent.store(false, Ordering::SeqCst);
    }

    /// The answer to the next request on each open connection is lost, after the Mac has
    /// acted. The change stream, which asks nothing more, is left alone.
    pub fn cut_replies(&self) {
        self.set(ARMED);
    }

    /// Whether new connections are turned away.
    pub fn refuse(&self, on: bool) {
        self.shared.refusing.store(on, Ordering::SeqCst);
    }

    /// How many answers have been lost.
    pub fn cut(&self) -> usize {
        self.shared.cut.load(Ordering::SeqCst)
    }
}

fn pump(
    from: &TcpStream,
    to: &TcpStream,
    wire: Arc<AtomicU8>,
    shared: Arc<Shared>,
    from_mac: bool,
) {
    let (mut from, mut to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(read @ 1..) = from.read(&mut buffer) {
            if !from_mac {
                let _ = wire.compare_exchange(ARMED, CUT_REPLY, Ordering::SeqCst, Ordering::SeqCst);
            }
            match wire.load(Ordering::SeqCst) {
                SILENT => {}
                CUT_REPLY if from_mac => {
                    shared.cut.fetch_add(1, Ordering::SeqCst);
                    break;
                }
                _ => {
                    if to.write_all(&buffer[..read]).is_err() {
                        break;
                    }
                }
            }
        }
        if wire.load(Ordering::SeqCst) != SILENT {
            let _ = to.shutdown(Shutdown::Both);
            let _ = from.shutdown(Shutdown::Both);
        }
    });
}
