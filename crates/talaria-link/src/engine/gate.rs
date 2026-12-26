//! Who may hold a place, so that a device that is not paired can never keep a paired one out.
//!
//! Before TLS nobody is known: those connections are few, and a newcomer pushes out the oldest
//! rather than being turned away. After TLS, paired devices have places of their own.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, oneshot};

/// Paired devices' connections at once, and browsers' separately.
pub(crate) const MOST_PAIRED: usize = 64;
/// Connections of devices that are not paired.
const MOST_STRANGERS: usize = 8;
const MOST_STRANGERS_PER_ADDRESS: usize = 4;
/// Handshakes under way.
const MOST_PENDING: usize = 32;
const MOST_PENDING_PER_ADDRESS: usize = 8;

#[derive(Default)]
struct Pending {
    next: u64,
    waiting: VecDeque<(u64, IpAddr, oneshot::Sender<()>)>,
}

impl Pending {
    /// Takes a place, pushing out the oldest if there is none. The receiver resolves when this
    /// one is pushed out.
    fn enter(&mut self, from: IpAddr) -> (u64, oneshot::Receiver<()>) {
        let same = self.waiting.iter().filter(|(_, ip, _)| *ip == from).count();
        if same >= MOST_PENDING_PER_ADDRESS
            && let Some(at) = self.waiting.iter().position(|(_, ip, _)| *ip == from)
        {
            self.waiting.remove(at);
        }
        if self.waiting.len() >= MOST_PENDING {
            self.waiting.pop_front();
        }
        self.next += 1;
        let (out, pushed) = oneshot::channel();
        self.waiting.push_back((self.next, from, out));
        (self.next, pushed)
    }

    fn leave(&mut self, id: u64) {
        self.waiting.retain(|(other, ..)| *other != id);
    }
}

pub(crate) struct Gate {
    pending: Mutex<Pending>,
    pub(crate) paired: Arc<Semaphore>,
    pub(crate) browsers: Arc<Semaphore>,
    strangers: Arc<Semaphore>,
    by_address: Mutex<HashMap<IpAddr, usize>>,
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            pending: Mutex::default(),
            paired: Arc::new(Semaphore::new(MOST_PAIRED)),
            browsers: Arc::new(Semaphore::new(MOST_PAIRED)),
            strangers: Arc::new(Semaphore::new(MOST_STRANGERS)),
            by_address: Mutex::default(),
        }
    }
}

/// A place in the handshake queue, given up when dropped.
pub(crate) struct Handshake {
    gate: Arc<Gate>,
    id: u64,
    pub(crate) pushed_out: oneshot::Receiver<()>,
}

impl Drop for Handshake {
    fn drop(&mut self) {
        self.gate.pending().leave(self.id);
    }
}

/// A stranger's place.
pub(crate) struct Stranger {
    gate: Arc<Gate>,
    from: IpAddr,
    _place: OwnedSemaphorePermit,
}

impl Drop for Stranger {
    fn drop(&mut self) {
        let mut all = self.gate.by_address();
        if let Some(count) = all.get_mut(&self.from) {
            *count -= 1;
            if *count == 0 {
                all.remove(&self.from);
            }
        }
    }
}

impl Gate {
    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn by_address(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        self.by_address
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn handshake(self: &Arc<Self>, from: IpAddr) -> Handshake {
        let (id, pushed_out) = self.pending().enter(from);
        Handshake {
            gate: self.clone(),
            id,
            pushed_out,
        }
    }

    pub(crate) fn stranger(self: &Arc<Self>, from: IpAddr) -> Option<Stranger> {
        let place = self.strangers.clone().try_acquire_owned().ok()?;
        let mut all = self.by_address();
        let count = all.entry(from).or_default();
        if *count >= MOST_STRANGERS_PER_ADDRESS {
            return None;
        }
        *count += 1;
        drop(all);
        Some(Stranger {
            gate: self.clone(),
            from,
            _place: place,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newcomer_pushes_out_the_oldest_handshake_of_a_full_address() {
        let gate = Arc::new(Gate::default());
        let one: IpAddr = "192.168.1.2".parse().unwrap();
        let other: IpAddr = "192.168.1.3".parse().unwrap();
        let mut kept = gate.handshake(other);
        let mut held: Vec<_> = (0..9).map(|_| gate.handshake(one)).collect();
        let out = |h: &mut Handshake| {
            h.pushed_out.try_recv() == Err(oneshot::error::TryRecvError::Closed)
        };
        assert!(out(&mut held[0]));
        assert!(held[1..].iter_mut().all(|h| !out(h)));
        assert!(!out(&mut kept));
    }

    #[test]
    fn one_address_cannot_take_every_stranger_place() {
        let gate = Arc::new(Gate::default());
        let one: IpAddr = "192.168.1.2".parse().unwrap();
        let other: IpAddr = "192.168.1.3".parse().unwrap();
        let held: Vec<_> = (0..4).filter_map(|_| gate.stranger(one)).collect();
        assert_eq!(held.len(), 4);
        assert!(gate.stranger(one).is_none());
        let more: Vec<_> = (0..4).filter_map(|_| gate.stranger(other)).collect();
        assert_eq!(more.len(), 4);
        assert!(gate.stranger("192.168.1.4".parse().unwrap()).is_none());
        drop(held);
        assert!(gate.stranger(one).is_some());
    }
}
