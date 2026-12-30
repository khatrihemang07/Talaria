//! What changed lately, so that a change stream that fell behind can still say what to read
//! again.

use std::collections::VecDeque;

use talaria_core::Changes;

/// As many changes as a stream may fall behind and still name the modules.
const KEPT: usize = 64;

#[derive(Default)]
pub(crate) struct Log {
    count: u64,
    /// The newest changes, each with the count it made.
    recent: VecDeque<(u64, Changes)>,
}

impl Log {
    pub(crate) fn add(&mut self, changes: Changes) {
        self.count += 1;
        self.recent.push_back((self.count, changes));
        if self.recent.len() > KEPT {
            self.recent.pop_front();
        }
    }

    pub(crate) fn count(&self) -> u64 {
        self.count
    }

    /// What changed after `heard`; everything, if that is no longer kept.
    pub(crate) fn since(&self, heard: u64) -> Changes {
        if self.recent.front().is_some_and(|(at, _)| *at > heard + 1) {
            return Changes::everything();
        }
        let mut changes = Changes::default();
        for (_, one) in self.recent.iter().filter(|(at, _)| *at > heard) {
            changes.merge(one);
        }
        changes
    }
}
