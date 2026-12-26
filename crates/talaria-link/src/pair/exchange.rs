//! SPAKE2 with the password (the QR's secret or the 8 digits), then an HMAC each way over a
//! transcript that includes both TLS keys. A device in the middle has other TLS keys towards each
//! end, so its proofs fail, and a wrong password fails the same way.

use ring::hmac;
use spake2::{Ed25519Group, Identity, Password, Spake2};

use crate::net::identity::PublicKey;

const ID_COMPANION: &[u8] = b"talaria pairing companion";
const ID_ENGINE: &[u8] = b"talaria pairing engine";

/// Whose proof it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The device being paired.
    Companion,
    /// The engine.
    Engine,
}

/// One side's half-done exchange.
pub struct Exchange {
    spake: Spake2<Ed25519Group>,
    mine: Vec<u8>,
    side: Side,
}

/// The finished exchange: both sides can prove and check.
pub struct Shared {
    key: Vec<u8>,
    bound: Vec<u8>,
}

impl Exchange {
    /// Starts one side; [`Exchange::message`] is what it sends.
    pub fn start(side: Side, password: &str) -> Self {
        let password = Password::new(password);
        let (a, b) = (Identity::new(ID_COMPANION), Identity::new(ID_ENGINE));
        let (spake, mine) = match side {
            Side::Companion => Spake2::<Ed25519Group>::start_a(&password, &a, &b),
            Side::Engine => Spake2::<Ed25519Group>::start_b(&password, &a, &b),
        };
        Self { spake, mine, side }
    }

    /// The message for the other side.
    pub fn message(&self) -> &[u8] {
        &self.mine
    }

    /// Takes the other side's message. `None` if it is not one.
    pub fn finish(
        self,
        theirs: &[u8],
        companion: &PublicKey,
        engine: &PublicKey,
    ) -> Option<Shared> {
        let key = self.spake.finish(theirs).ok()?;
        let (a, b) = match self.side {
            Side::Companion => (self.mine.as_slice(), theirs),
            Side::Engine => (theirs, self.mine.as_slice()),
        };
        let mut bound = Vec::new();
        bound.extend_from_slice(companion.as_bytes());
        bound.extend_from_slice(engine.as_bytes());
        for part in [a, b] {
            bound.extend_from_slice(&u32::try_from(part.len()).ok()?.to_be_bytes());
            bound.extend_from_slice(part);
        }
        Some(Shared { key, bound })
    }
}

impl Shared {
    fn over(&self, side: Side) -> Vec<u8> {
        let label: &[u8] = match side {
            Side::Companion => b"companion\0",
            Side::Engine => b"engine\0",
        };
        [label, &self.bound].concat()
    }

    fn key(&self) -> hmac::Key {
        hmac::Key::new(hmac::HMAC_SHA256, &self.key)
    }

    /// The proof that `side` holds the same key.
    pub fn proof(&self, side: Side) -> Vec<u8> {
        hmac::sign(&self.key(), &self.over(side)).as_ref().to_vec()
    }

    /// Whether `proof` is `side`'s, compared in constant time.
    pub fn check(&self, side: Side, proof: &[u8]) -> bool {
        hmac::verify(&self.key(), &self.over(side), proof).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: PublicKey = PublicKey::from_bytes([1; 32]);
    const MAC: PublicKey = PublicKey::from_bytes([2; 32]);
    const OTHER: PublicKey = PublicKey::from_bytes([3; 32]);

    fn run(a: &str, b: &str, seen_by_engine: PublicKey) -> (Shared, Shared) {
        let phone = Exchange::start(Side::Companion, a);
        let mac = Exchange::start(Side::Engine, b);
        let (to_mac, to_phone) = (phone.message().to_vec(), mac.message().to_vec());
        (
            phone.finish(&to_phone, &PHONE, &MAC).unwrap(),
            mac.finish(&to_mac, &seen_by_engine, &MAC).unwrap(),
        )
    }

    #[test]
    fn the_same_password_and_keys_prove_each_other() {
        let (phone, mac) = run("48210937", "48210937", PHONE);
        assert!(mac.check(Side::Companion, &phone.proof(Side::Companion)));
        assert!(phone.check(Side::Engine, &mac.proof(Side::Engine)));
        // A proof cannot be handed back as the other side's.
        assert!(!phone.check(Side::Engine, &phone.proof(Side::Companion)));
    }

    #[test]
    fn a_wrong_password_or_a_device_in_the_middle_fails() {
        for (phone, mac) in [
            run("48210937", "48210938", PHONE),
            run("48210937", "48210937", OTHER),
        ] {
            assert!(!mac.check(Side::Companion, &phone.proof(Side::Companion)));
            assert!(!mac.check(Side::Companion, &[]));
        }
    }
}
