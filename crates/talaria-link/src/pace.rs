//! Every wait and time limit, in one place so tests can shorten them.

use std::time::Duration;

/// How long things take. [`Pace::default`] is what the apps use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pace {
    /// How long a pairing code lives.
    pub code_life: Duration,
    /// To finish a TLS handshake, or a request's head and body.
    pub request: Duration,
    /// Between the comments that show a change stream is alive.
    pub heartbeat: Duration,
    /// Silence after which a companion gives up on a change stream.
    pub silence: Duration,
    /// To reach one address.
    pub connect: Duration,
    /// For one answer to a call, before it counts as lost.
    pub answer: Duration,
    /// How long a change whose answer was lost is asked for again, without reaching the engine.
    pub retry_for: Duration,
    /// Between those askings.
    pub retry_gap: Duration,
    /// Waits between attempts to reach the engine, in order.
    pub backoff: Vec<Duration>,
    /// The wait once those are used up.
    pub backoff_steady: Duration,
    /// How long a peer may leave an answer unread before its connection is ended.
    pub unread: Duration,
    /// How long the engine still listens after telling a removed device, in case that answer
    /// was lost.
    pub told_grace: Duration,
    /// How long an idle connection is kept for the next call.
    pub idle: Duration,
    /// The least time between two stored `lastSeen` moments of a device.
    pub last_seen_every: Duration,
    /// For one run of the Tailscale command.
    pub command: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        let secs = Duration::from_secs;
        Self {
            code_life: secs(120),
            request: secs(10),
            heartbeat: secs(10),
            silence: secs(25),
            connect: secs(5),
            answer: secs(20),
            retry_for: secs(30),
            retry_gap: Duration::from_millis(500),
            backoff: [1, 2, 5].map(secs).to_vec(),
            backoff_steady: secs(10),
            unread: secs(30),
            told_grace: secs(60),
            idle: secs(5),
            last_seen_every: secs(60),
            command: secs(10),
        }
    }
}
