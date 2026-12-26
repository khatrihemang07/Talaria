//! The waiting count beside the menu bar icon.

/// Text for `waiting` items: nothing when there are none.
pub fn text(waiting: usize) -> Option<String> {
    match waiting {
        0 => None,
        1..=99 => Some(waiting.to_string()),
        _ => Some("99+".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(text(0), None);
        assert_eq!(text(1).as_deref(), Some("1"));
        assert_eq!(text(99).as_deref(), Some("99"));
        assert_eq!(text(100).as_deref(), Some("99+"));
    }
}
