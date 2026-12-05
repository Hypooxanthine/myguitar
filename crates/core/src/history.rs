//! The History: the steps shown during a session, walked with Back and
//! Forward, as in a web browser.
//!
//! A step is whatever the shell shows, such as a Tool. The History keeps
//! steps as they were when left: each move first records the present.

/// The steps shown, oldest first, and where the session is among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<S> {
    steps: Vec<S>,
    /// The present step, within `steps` unless it is empty.
    at: usize,
}

impl<S> Default for History<S> {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            at: 0,
        }
    }
}

impl<S: PartialEq> History<S> {
    /// How many steps are kept: the oldest are forgotten past it.
    pub const MAX_STEPS: usize = 100;

    /// A History whose only step is `start`, the one shown at launch.
    pub fn starting_at(start: S) -> Self {
        Self {
            steps: vec![start],
            at: 0,
        }
    }

    /// Shows `next` after the present step, which is `now`, if any. The
    /// steps left by Back are forgotten. Showing the present step again
    /// adds nothing.
    pub fn visit(&mut self, now: Option<S>, next: S) {
        if let Some(now) = now {
            self.record(now);
        }
        if self.steps.get(self.at) == Some(&next) {
            return;
        }
        self.steps.truncate(self.at + 1);
        self.steps.push(next);
        if self.steps.len() > Self::MAX_STEPS {
            self.steps.remove(0);
        }
        self.at = self.steps.len() - 1;
    }

    /// Goes back from the present step, which is `now`, to the nearest
    /// earlier step that is still `usable`, if any.
    pub fn back(&mut self, now: S, usable: impl Fn(&S) -> bool) -> Option<&S> {
        self.record(now);
        let to = (0..self.at).rev().find(|&at| usable(&self.steps[at]))?;
        self.at = to;
        Some(&self.steps[to])
    }

    /// Goes forward from the present step, which is `now`, to the nearest
    /// later step that is still `usable`, if any.
    pub fn forward(&mut self, now: S, usable: impl Fn(&S) -> bool) -> Option<&S> {
        self.record(now);
        let to = (self.at + 1..self.steps.len()).find(|&at| usable(&self.steps[at]))?;
        self.at = to;
        Some(&self.steps[to])
    }

    /// Replaces the present step with `now`, as it is when left.
    fn record(&mut self, now: S) {
        match self.steps.get_mut(self.at) {
            Some(present) => *present = now,
            None => self.steps.push(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn always(_: &&str) -> bool {
        true
    }

    /// Metronome, then Library, then Viewer.
    fn three() -> History<&'static str> {
        let mut history = History::starting_at("metronome");
        history.visit(Some("metronome"), "library");
        history.visit(Some("library"), "viewer");
        history
    }

    #[test]
    fn back_and_forward_walk_the_steps_shown() {
        let mut history = three();
        assert_eq!(history.back("viewer", always), Some(&"library"));
        assert_eq!(history.back("library", always), Some(&"metronome"));
        assert_eq!(history.forward("metronome", always), Some(&"library"));
        assert_eq!(history.forward("library", always), Some(&"viewer"));
    }

    #[test]
    fn nothing_lies_before_the_first_step_or_after_the_last() {
        let mut history = three();
        assert_eq!(history.forward("viewer", always), None);
        history.back("viewer", always);
        history.back("library", always);
        assert_eq!(history.back("metronome", always), None);
        assert_eq!(History::<&str>::default().back("viewer", always), None);
    }

    #[test]
    fn a_step_is_kept_as_it_was_when_left() {
        let mut history = History::starting_at(("viewer", 1));
        history.visit(Some(("viewer", 5)), ("library", 0));
        assert_eq!(history.back(("library", 0), |_| true), Some(&("viewer", 5)));
        history.forward(("viewer", 7), |_| true);
        assert_eq!(history.back(("library", 0), |_| true), Some(&("viewer", 7)));
    }

    #[test]
    fn showing_a_step_after_back_forgets_the_later_ones() {
        let mut history = three();
        history.back("viewer", always);
        history.visit(Some("library"), "metronome");
        assert_eq!(history.forward("metronome", always), None);
        assert_eq!(history.back("metronome", always), Some(&"library"));
    }

    #[test]
    fn showing_the_present_step_again_adds_nothing() {
        let mut history = History::starting_at("metronome");
        history.visit(Some("metronome"), "library");
        history.visit(Some("library"), "library");
        assert_eq!(history.back("library", always), Some(&"metronome"));
        assert_eq!(history.back("metronome", always), None);
    }

    #[test]
    fn the_first_step_may_come_without_a_present_one() {
        let mut history = History::default();
        history.visit(None, "metronome");
        history.visit(Some("metronome"), "library");
        assert_eq!(history.back("library", always), Some(&"metronome"));
        assert_eq!(history.back("metronome", always), None);
    }

    #[test]
    fn steps_no_longer_usable_are_skipped() {
        let mut history = History::starting_at("a");
        for (now, next) in [("a", "library"), ("library", "b"), ("b", "library2")] {
            history.visit(Some(now), next);
        }
        let usable = |step: &&str| *step != "b";
        assert_eq!(history.back("library2", usable), Some(&"library"));
        assert_eq!(history.forward("library", usable), Some(&"library2"));
        let only_a = |step: &&str| *step == "a";
        assert_eq!(history.back("library2", only_a), Some(&"a"));
        assert_eq!(history.forward("a", |_| false), None);
    }

    #[test]
    fn the_oldest_steps_are_forgotten_past_the_limit() {
        let mut history = History::starting_at(0);
        for step in 1..=History::<usize>::MAX_STEPS {
            history.visit(Some(step - 1), step);
        }
        let mut now = History::<usize>::MAX_STEPS;
        while let Some(&before) = history.back(now, |_| true) {
            now = before;
        }
        assert_eq!(now, 1);
    }
}
