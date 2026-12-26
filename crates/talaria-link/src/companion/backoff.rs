//! How long to wait before reaching for the engine again: the steps in turn, then the steady
//! wait for as long as the app is in front. A success, a network change or the app coming to the
//! front starts over. A call never waits for any of this.

use std::time::Duration;

/// Where the schedule stands.
pub(crate) struct Backoff {
    steps: Vec<Duration>,
    steady: Duration,
    failures: usize,
}

impl Backoff {
    pub(crate) fn new(steps: Vec<Duration>, steady: Duration) -> Self {
        Self {
            steps,
            steady,
            failures: 0,
        }
    }

    /// An attempt failed: how long to wait before the next one.
    pub(crate) fn next_delay(&mut self) -> Duration {
        let wait = self
            .steps
            .get(self.failures)
            .copied()
            .unwrap_or(self.steady);
        self.failures = self.failures.saturating_add(1);
        wait
    }

    pub(crate) fn reset(&mut self) {
        self.failures = 0;
    }
}

/// `wait` made up to a tenth longer or shorter, so devices do not all come at once.
pub(crate) fn jittered(wait: Duration, chance: u8) -> Duration {
    wait / 1275 * (1148 + u32::from(chance))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pace;

    fn usual() -> Backoff {
        let pace = Pace::default();
        Backoff::new(pace.backoff, pace.backoff_steady)
    }

    fn secs(b: &mut Backoff, n: usize) -> Vec<u64> {
        (0..n).map(|_| b.next_delay().as_secs()).collect()
    }

    #[test]
    fn waits_1_then_2_then_5_seconds_and_then_10_for_good() {
        assert_eq!(secs(&mut usual(), 6), [1, 2, 5, 10, 10, 10]);
    }

    #[test]
    fn a_reset_starts_the_schedule_over() {
        let mut b = usual();
        secs(&mut b, 5);
        b.reset();
        assert_eq!(secs(&mut b, 3), [1, 2, 5]);
    }

    #[test]
    fn a_reset_with_nothing_failed_changes_nothing() {
        let mut b = usual();
        b.reset();
        assert_eq!(b.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn jitter_stays_within_a_tenth() {
        let ten = Duration::from_secs(10);
        for chance in 0..=u8::MAX {
            let wait = jittered(ten, chance);
            assert!(wait >= Duration::from_millis(8990), "{wait:?}");
            assert!(wait <= Duration::from_millis(11_010), "{wait:?}");
        }
        assert!(jittered(ten, 0) < jittered(ten, u8::MAX));
    }
}
