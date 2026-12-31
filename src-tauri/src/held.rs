//! What the interface has not been told yet, because its window was closed or minimised.

use talaria_core::Changes;

/// Changes kept back, put together.
#[derive(Default)]
pub struct Held(Changes);

impl Held {
    /// Takes on `changes`. Returns what to tell now, which is nothing while the window is away.
    pub fn hear(&mut self, changes: &Changes, away: bool) -> Option<Changes> {
        self.0.merge(changes);
        self.back(away)
    }

    /// What was kept back, once the window is no longer away.
    pub fn back(&mut self, away: bool) -> Option<Changes> {
        (!away && !self.0.is_empty()).then(|| std::mem::take(&mut self.0))
    }
}

#[cfg(test)]
mod tests {
    use talaria_core::Touched;

    use super::*;

    #[test]
    fn what_changed_while_the_window_was_away_is_told_once_when_it_is_back() {
        let mut held = Held::default();
        let mail = Changes::from(Touched::Module("mail"));
        let apply = Changes::from(Touched::Module("apply"));
        assert_eq!(held.hear(&mail, false), Some(mail.clone()));
        assert_eq!(held.hear(&mail, true), None);
        assert_eq!(held.hear(&apply, true), None);
        assert_eq!(held.back(true), None);
        let both = Changes::of(Some(vec!["apply".into(), "mail".into()]));
        assert_eq!(held.back(false), Some(both));
        assert_eq!(held.back(false), None);
    }
}
