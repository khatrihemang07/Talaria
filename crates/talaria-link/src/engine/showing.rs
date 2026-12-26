//! The one pairing code being shown. Every wrong try counts, the third ends it, and it works
//! once: each try is settled under one lock.

use std::time::Instant;

use talaria_core::DeviceKind;

use crate::net::same;
use crate::pair::code;

/// It holds both secrets, so it has no `Debug`.
pub(crate) struct Showing {
    pub serial: u64,
    pub kind: DeviceKind,
    pub secret: String,
    pub digits: String,
    pub ends: Instant,
    wrong: u8,
}

/// What a try came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Try {
    Right,
    /// Wrong, with this many tries left.
    Wrong(u8),
    /// The code is not showing any more: used, cancelled, replaced or run out.
    Gone,
}

#[derive(Default)]
pub(crate) struct Codes {
    showing: Option<Showing>,
    serials: u64,
}

impl Codes {
    /// Shows a new code, replacing any other.
    pub(crate) fn show(
        &mut self,
        kind: DeviceKind,
        secret: String,
        digits: String,
        ends: Instant,
    ) -> u64 {
        self.serials += 1;
        self.showing = Some(Showing {
            serial: self.serials,
            kind,
            secret,
            digits,
            ends,
            wrong: 0,
        });
        self.serials
    }

    pub(crate) fn clear(&mut self) {
        self.showing = None;
    }

    /// Ends code `serial` if it is still the one.
    pub(crate) fn expire(&mut self, serial: u64) -> bool {
        let ran_out = self.showing.as_ref().is_some_and(|s| s.serial == serial);
        if ran_out {
            self.showing = None;
        }
        ran_out
    }

    /// The code that works now.
    pub(crate) fn current(&self) -> Option<&Showing> {
        self.showing.as_ref().filter(|s| Instant::now() < s.ends)
    }

    pub(crate) fn current_for(&self, kind: DeviceKind) -> Option<&Showing> {
        self.current().filter(|s| s.kind == kind)
    }

    /// Counts a try at code `serial`.
    pub(crate) fn settle(&mut self, serial: u64, right: bool) -> Try {
        if self.current().is_none_or(|s| s.serial != serial) {
            return Try::Gone;
        }
        let Some(showing) = self.showing.as_mut() else {
            return Try::Gone;
        };
        if right {
            self.showing = None;
            return Try::Right;
        }
        showing.wrong += 1;
        let left = code::MAX_TRIES.saturating_sub(showing.wrong);
        if left == 0 {
            self.showing = None;
        }
        Try::Wrong(left)
    }
}

impl Showing {
    /// Whether a browser sent this code's secret, or its digits.
    pub(crate) fn matches(&self, secret: Option<&str>, typed: Option<&str>) -> bool {
        match (secret, typed.and_then(code::normalise)) {
            (Some(s), _) => same(s.as_bytes(), self.secret.as_bytes()),
            (None, Some(d)) => same(d.as_bytes(), self.digits.as_bytes()),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn codes() -> (Codes, u64) {
        let mut codes = Codes::default();
        let ends = Instant::now() + Duration::from_mins(1);
        let serial = codes.show(
            DeviceKind::Android,
            "secret".into(),
            "48210937".into(),
            ends,
        );
        (codes, serial)
    }

    #[test]
    fn a_code_works_once() {
        let (mut codes, serial) = codes();
        assert_eq!(codes.settle(serial, true), Try::Right);
        assert_eq!(codes.settle(serial, true), Try::Gone);
    }

    #[test]
    fn the_third_wrong_try_ends_it() {
        let (mut codes, serial) = codes();
        assert_eq!(codes.settle(serial, false), Try::Wrong(2));
        assert_eq!(codes.settle(serial, false), Try::Wrong(1));
        assert_eq!(codes.settle(serial, false), Try::Wrong(0));
        assert_eq!(codes.settle(serial, true), Try::Gone);
    }

    #[test]
    fn a_replaced_or_run_out_code_is_gone() {
        let (mut codes, old) = codes();
        let new = codes.show(DeviceKind::Android, "s".into(), "1".into(), Instant::now());
        assert_eq!(codes.settle(old, true), Try::Gone);
        assert_eq!(codes.settle(new, true), Try::Gone);
    }
}
