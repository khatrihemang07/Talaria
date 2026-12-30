//! What the open change stream last said the engine holds, and so which saved copies are still
//! what the engine has.

use std::collections::HashMap;

use serde_json::Value;

/// What a saved copy is of, which decides what can have made it old.
#[derive(Clone, Copy)]
pub(crate) enum Scope<'a> {
    /// One module's answer: old once that module has changed.
    Module(&'a str),
    /// The settings, which no module's change touches.
    Settings,
    /// Home and what else any change may alter.
    Any,
}

impl<'a> Scope<'a> {
    pub(crate) fn of(method: &str, params: &'a Value) -> Self {
        match (method, params["module"].as_str()) {
            ("module_query", Some(module)) => Self::Module(module),
            ("settings_get", _) => Self::Settings,
            _ => Self::Any,
        }
    }
}

pub(crate) struct Heard {
    /// What the engine holds now.
    state: String,
    /// A copy read before this count is not known to be unchanged, whatever it is of.
    floor: u64,
    /// The count at which each module named since then last changed.
    touched: HashMap<String, u64>,
}

/// A state as this start of the engine and its count of changes.
fn parts(state: &str) -> Option<(&str, u64)> {
    let (boot, count) = state.rsplit_once('.')?;
    Some((boot, count.parse().ok()?))
}

impl Heard {
    /// A new stream: only what was read at this very state is known to be current.
    pub(crate) fn opened(state: String) -> Self {
        let floor = parts(&state).map_or(0, |(_, count)| count);
        Self {
            state,
            floor,
            touched: HashMap::new(),
        }
    }

    /// The same stream moved on. `modules` names all that changed since what it said last.
    pub(crate) fn moved(mut self, state: String, modules: Option<Vec<String>>) -> Self {
        let (Some((boot, before)), Some((next_boot, count))) = (parts(&self.state), parts(&state))
        else {
            return Self::opened(state);
        };
        if boot != next_boot || count < before {
            return Self::opened(state);
        }
        // With nothing counted, nothing the engine holds has changed.
        if count > before {
            match modules {
                Some(modules) => self
                    .touched
                    .extend(modules.into_iter().map(|module| (module, count))),
                None => return Self::opened(state),
            }
        }
        self.state = state;
        self
    }

    fn holds(&self, read: &str, scope: Scope<'_>) -> bool {
        if read == self.state {
            return true;
        }
        let (Some((boot, now)), Some((read_boot, read))) = (parts(&self.state), parts(read)) else {
            return false;
        };
        let changed = match scope {
            Scope::Module(module) => self.touched.get(module).copied(),
            Scope::Settings => None,
            Scope::Any => return false,
        };
        boot == read_boot && read <= now && read >= self.floor.max(changed.unwrap_or(0))
    }
}

/// Whether a copy read at `read` is what the engine holds. A copy without a number is not
/// judged, and while nothing is heard none is current.
pub(crate) fn current(read: Option<&str>, heard: Option<&Heard>, scope: Scope<'_>) -> Option<bool> {
    read.map(|read| heard.is_some_and(|heard| heard.holds(read, scope)))
}
