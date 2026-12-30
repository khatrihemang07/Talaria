//! What a change touched, so that only that is read again.

use std::collections::BTreeSet;

use serde::{Serialize, Serializer};

/// Whose data one change touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touched {
    /// Only this module's data. Home, the list of modules and Activity may change with it.
    Module(&'static str),
    /// Settings, AI, devices, modules on or off, data removed: anything may have changed.
    Everything,
}

/// Changes put together, for whoever hears of several at once. It serialises as
/// `{ "modules": ["mail"] }`, or `{ "modules": null }` for everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    everything: bool,
    modules: BTreeSet<String>,
}

impl Changes {
    /// Anything may have changed.
    #[must_use]
    pub fn everything() -> Self {
        Self {
            everything: true,
            modules: BTreeSet::new(),
        }
    }

    /// The modules named, or everything when none are.
    #[must_use]
    pub fn of(modules: Option<Vec<String>>) -> Self {
        modules.map_or_else(Self::everything, |modules| Self {
            everything: false,
            modules: modules.into_iter().collect(),
        })
    }

    /// The modules touched, or `None` for everything.
    #[must_use]
    pub fn modules(&self) -> Option<Vec<String>> {
        (!self.everything).then(|| self.modules.iter().cloned().collect())
    }

    /// Whether nothing has changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.everything && self.modules.is_empty()
    }

    /// Adds what `other` touched.
    pub fn merge(&mut self, other: &Self) {
        if self.everything || other.everything {
            *self = Self::everything();
        } else {
            self.modules.extend(other.modules.iter().cloned());
        }
    }
}

impl From<Touched> for Changes {
    fn from(touched: Touched) -> Self {
        Self::of(match touched {
            Touched::Module(id) => Some(vec![id.into()]),
            Touched::Everything => None,
        })
    }
}

impl Serialize for Changes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Said {
            modules: Option<Vec<String>>,
        }
        Said {
            modules: self.modules(),
        }
        .serialize(serializer)
    }
}
