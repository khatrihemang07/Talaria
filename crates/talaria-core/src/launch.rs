//! Starting the modules that were on, side by side, and who has to wait for that.

use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// How far the start has come.
#[derive(Default)]
pub(crate) struct Launch {
    state: Mutex<State>,
    moved: Condvar,
}

#[derive(Default)]
struct State {
    begun: bool,
    /// The modules whose start has ended, however it ended.
    ended: BTreeSet<&'static str>,
    /// Nobody waits any more.
    over: bool,
}

impl Launch {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn until(&self, ready: impl Fn(&State) -> bool) {
        let mut state = self.state();
        while !ready(&state) {
            state = self
                .moved
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether this is the first to begin.
    pub(crate) fn begin(&self) -> bool {
        !std::mem::replace(&mut self.state().begun, true)
    }

    pub(crate) fn begun(&self) -> bool {
        self.state().begun
    }

    pub(crate) fn is_over(&self) -> bool {
        self.state().over
    }

    /// Waits until the modules have started.
    pub(crate) fn wait(&self) {
        self.until(|state| state.over);
    }

    /// Waits until the start of `module` has ended.
    pub(crate) fn wait_for(&self, module: &str) {
        self.until(|state| state.over || state.ended.contains(module));
    }

    /// Says, when dropped, that the start of `module` has ended.
    pub(crate) fn ending(&self, module: &'static str) -> impl Drop + '_ {
        Ending(self, Some(module))
    }

    /// Says, when dropped, that the whole start has ended.
    pub(crate) fn finishing(&self) -> impl Drop + '_ {
        Ending(self, None)
    }

    pub(crate) fn finish(&self) {
        self.state().over = true;
        self.moved.notify_all();
    }
}

struct Ending<'a>(&'a Launch, Option<&'static str>);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        match self.1 {
            Some(module) => {
                self.0.state().ended.insert(module);
                self.0.moved.notify_all();
            }
            None => self.0.finish(),
        }
    }
}
