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
/// A new connection while an answer is to be lost: its handshake passes, and if its answer is
/// the first of any connection's, it is lost. The phone may open two at once.
const LOSE_FIRST: u8 = 4;

#[derive(Default)]
struct Shared {
    wires: Mutex<Vec<Arc<AtomicU8>>>,
    /// New connections are accepted and then left silent.
    silent: AtomicBool,
    /// New connections are closed at once.
    refusing: AtomicBool,
    cut: AtomicUsize,
    lose_next: AtomicBool,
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
                let state = if kept.silent.load(Ordering::SeqCst) {
                    SILENT
                } else if kept.lose_next.load(Ordering::SeqCst) {
                    LOSE_FIRST
                } else {
                    PASSING
                };
                let wire = Arc::new(AtomicU8::new(state));
                kept.wires.lock().unwrap().push(wire.clone());
                let target = SocketAddr::from(([127, 0, 0, 1], to));
                let Ok(to) = TcpStream::connect(target) else {
                    continue;
                };
                let spoken = Arc::new(AtomicBool::new(false));
                pump(
                    &from,
                    &to,
                    wire.clone(),
                    kept.clone(),
                    false,
                    spoken.clone(),
                );
                pump(&to, &from, wire, kept.clone(), true, spoken);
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

    /// The first answer on the next connection is lost, after the Mac has sent it.
    pub fn lose_first_answer(&self) {
        self.shared.lose_next.store(true, Ordering::SeqCst);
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
    spoken: Arc<AtomicBool>,
) {
    let (mut from, mut to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        // In TLS 1.3 the Mac's handshake follows the phone's first words; anything it says
        // after the phone has spoken again is an answer.
        let mut said = 0;
        while let Ok(read @ 1..) = from.read(&mut buffer) {
            if !from_mac {
                let _ = wire.compare_exchange(ARMED, CUT_REPLY, Ordering::SeqCst, Ordering::SeqCst);
            }
            if !from_mac {
                said += 1;
                if said == 2 {
                    spoken.store(true, Ordering::SeqCst);
                }
            }
            match wire.load(Ordering::SeqCst) {
                LOSE_FIRST
                    if from_mac
                        && spoken.load(Ordering::SeqCst)
                        && shared.lose_next.swap(false, Ordering::SeqCst) =>
                {
                    shared.cut.fetch_add(1, Ordering::SeqCst);
                    break;
                }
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
