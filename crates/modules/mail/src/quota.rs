//! Staying within what Gmail lets one user ask in a minute.
//!
//! Gmail counts every request in units and allows 6,000 a minute for each user of a project, which
//! other tools of the user's may share. A whole conversation costs 120, so loading a mailbox as fast
//! as it goes is stopped within seconds. Everything asked is counted here; only loading waits for
//! room, so that what the user does is never held up by it.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What a whole conversation costs.
pub(crate) const CONVERSATION: u32 = 120;

/// What a request costs, by Google's list; the path is what follows `users/me/`.
pub(crate) fn cost(path: &str, posts: bool) -> u32 {
    // Headers alone.
    if path.starts_with("messages/") && path.contains("format=metadata") {
        return 20;
    }
    let path = path.split('?').next().unwrap_or_default();
    match path {
        "history" => 2,
        "profile" => 1,
        "drafts/send" => 100,
        "messages/batchModify" => 50,
        _ if path.starts_with("threads/") && path.ends_with("/untrash") => 10,
        _ if path.starts_with("threads/") && path.ends_with("/trash") => 20,
        "threads" | "drafts" | "messages" => 10,
        _ if path.starts_with("threads/") && !posts => CONVERSATION,
        _ if path.starts_with("messages/") && path.contains("/attachments/") => 20,
        _ if path.starts_with("messages/") && !posts => 60,
        _ => 20,
    }
}

struct State {
    /// Units that may be spent now. Below nothing after what did not wait.
    left: f64,
    at: Instant,
    /// Google said to slow down until then.
    until: Option<Instant>,
}

pub(crate) struct Meter {
    state: Mutex<State>,
    minute: Duration,
    each: f64,
}

impl Meter {
    /// `each` units may be spent in every `minute`.
    pub fn new(each: u32, minute: Duration) -> Self {
        let each = f64::from(each);
        Self {
            state: Mutex::new(State {
                left: each / 5.0,
                at: Instant::now(),
                until: None,
            }),
            minute,
            each,
        }
    }

    fn with<T>(&self, work: impl FnOnce(&mut State, Instant) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let passed = now.duration_since(state.at).as_secs_f64() / self.minute.as_secs_f64();
        // Never more at once than a fifth: a minute counted by Google may have begun before.
        state.left = (state.left + passed * self.each).min(self.each / 5.0);
        state.at = now;
        work(&mut state, now)
    }

    pub fn spend(&self, units: u32) {
        self.with(|state, _| state.left = (state.left - f64::from(units)).max(-self.each));
    }

    /// How long until `units` may be spent.
    pub fn room(&self, units: u32) -> Duration {
        self.with(|state, now| {
            let told = state
                .until
                .map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
            let short = (f64::from(units) - state.left).max(0.0) / self.each;
            told.max(self.minute.mul_f64(short))
        })
    }

    /// Google said that it was too much: nothing that can wait is asked for a while.
    pub fn slow_down(&self, asked: Option<Duration>) {
        let wait = asked.unwrap_or(self.minute).min(self.minute * 10);
        self.with(|state, now| {
            state.left = 0.0;
            state.until = state.until.max(Some(now + wait));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_never_holds_more_than_is_allowed() {
        let meter = Meter::new(600, Duration::from_millis(300));
        let begin = Instant::now();
        let mut spent = 0;
        while begin.elapsed() < Duration::from_millis(600) {
            let wait = meter.room(CONVERSATION);
            if wait.is_zero() {
                meter.spend(CONVERSATION);
                spent += CONVERSATION;
            } else {
                std::thread::sleep(wait);
            }
        }
        // Two minutes' worth, and the fifth that may go at once.
        assert!((480..=1440).contains(&spent), "{spent}");
    }

    #[test]
    fn what_google_says_is_waited_for() {
        let meter = Meter::new(6000, Duration::from_mins(1));
        assert!(meter.room(CONVERSATION).is_zero());
        meter.slow_down(Some(Duration::from_secs(20)));
        assert!(meter.room(1) > Duration::from_secs(19));
        // An hour said by mistake does not stop Mail for an hour.
        meter.slow_down(Some(Duration::from_hours(9)));
        assert!(meter.room(1) <= Duration::from_mins(10));
    }

    #[test]
    fn requests_cost_what_google_lists() {
        assert_eq!(cost("threads/18c?format=full", false), 120);
        assert_eq!(cost("threads?maxResults=100", false), 10);
        assert_eq!(cost("history?startHistoryId=1", false), 2);
        assert_eq!(cost("drafts/send", true), 100);
        assert_eq!(cost("threads/18c/modify", true), 20);
        assert_eq!(cost("messages/batchModify", true), 50);
        assert_eq!(cost("threads/18c/trash", true), 20);
        assert_eq!(cost("threads/18c/untrash", true), 10);
    }
}
