//! Which shell settings belong to the phone rather than to the Mac: how it looks and is laid out.

use serde_json::Value;

const OWN: [&str; 5] = [
    "theme",
    "textSize",
    "sidebarWidth",
    "sidebarCollapsed",
    "figuresCollapsed",
];

/// Whether this setting stays in the phone's own settings file.
pub fn is_own(key: &str) -> bool {
    OWN.contains(&key)
}

/// Puts the phone's own settings over the Mac's.
pub fn merge(theirs: &mut Value, own: &Value) {
    let Some(theirs) = theirs.as_object_mut() else {
        return;
    };
    for key in OWN {
        if let Some(value) = own.get(key) {
            theirs.insert(key.into(), value.clone());
        }
    }
}
