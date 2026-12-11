//! Undo and Redo of the changes of a Score's Annotations.

use super::Step;

/// The Steps of a Score's Annotations that can be taken back (Undo) and
/// done again (Redo), the latest last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edits {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl Edits {
    /// Keeps a new change, which forgets the Steps left to redo.
    pub fn record(&mut self, step: Step) {
        self.undo.push(step);
        self.redo.clear();
    }

    /// The Step Undo takes back, if any.
    pub fn to_undo(&self) -> Option<&Step> {
        self.undo.last()
    }

    /// The Step Redo does again, if any.
    pub fn to_redo(&self) -> Option<&Step> {
        self.redo.last()
    }

    /// Once the Step to undo is taken back: Redo can do it again.
    pub fn undone(&mut self) {
        if let Some(step) = self.undo.pop() {
            self.redo.push(step);
        }
    }

    /// Once the Step to redo is done again: Undo can take it back.
    pub fn redone(&mut self) {
        if let Some(step) = self.redo.pop() {
            self.undo.push(step);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AnnotationId, Change};
    use super::*;

    fn step(id: u64) -> Step {
        Step::from(Change {
            id: AnnotationId(id),
            before: None,
            after: None,
        })
    }

    #[test]
    fn steps_are_undone_and_redone_latest_first() {
        let mut edits = Edits::default();
        assert_eq!((edits.to_undo(), edits.to_redo()), (None, None));
        edits.undone();
        edits.redone();
        assert_eq!(edits, Edits::default());
        edits.record(step(1));
        edits.record(step(2));
        assert_eq!(edits.to_undo(), Some(&step(2)));
        edits.undone();
        assert_eq!(edits.to_undo(), Some(&step(1)));
        assert_eq!(edits.to_redo(), Some(&step(2)));
        edits.undone();
        assert_eq!((edits.to_undo(), edits.to_redo()), (None, Some(&step(1))));
        edits.redone();
        assert_eq!(edits.to_undo(), Some(&step(1)));
        assert_eq!(edits.to_redo(), Some(&step(2)));
    }

    #[test]
    fn a_new_change_forgets_what_was_left_to_redo() {
        let mut edits = Edits::default();
        edits.record(step(1));
        edits.undone();
        edits.record(step(2));
        assert_eq!(edits.to_redo(), None);
        assert_eq!(edits.to_undo(), Some(&step(2)));
    }
}
