//! How long to wait before reaching for the engine again: the steps in turn, then the steady
//! wait for as long as the app is in front. A success, a network change or the app coming to the
//! front starts over.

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
    fn waits_5_then_15_then_60_seconds_and_then_5_minutes_for_good() {
        assert_eq!(secs(&mut usual(), 7), [5, 15, 60, 300, 300, 300, 300]);
    }

    #[test]
    fn a_reset_starts_the_schedule_over() {
        let mut b = usual();
        secs(&mut b, 5);
        b.reset();
        assert_eq!(secs(&mut b, 3), [5, 15, 60]);
    }

    #[test]
    fn a_reset_with_nothing_failed_changes_nothing() {
        let mut b = usual();
        b.reset();
        assert_eq!(b.next_delay(), Duration::from_secs(5));
    }
}
