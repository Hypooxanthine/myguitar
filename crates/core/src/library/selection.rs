//! Which shown scores the user picked, to act on them together.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::score::ScoreId;

/// How a pick changes the selection, as clicks with Ctrl and Shift do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SelectMode {
    /// This score alone; it becomes the anchor.
    Replace,
    /// Adds or removes this score; it becomes the anchor.
    Toggle,
    /// The scores from the anchor to this one, in place of the selection.
    Range,
    /// The scores from the anchor to this one, added to the selection.
    AddRange,
}

/// Selected scores, all shown, and the anchor ranges start from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    ids: HashSet<ScoreId>,
    anchor: Option<ScoreId>,
}

impl Selection {
    pub fn contains(&self, id: ScoreId) -> bool {
        self.ids.contains(&id)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn anchor(&self) -> Option<ScoreId> {
        self.anchor
    }

    /// Picks `id`, one of `shown` (the scores shown, in order). Without an
    /// anchor, a range is the score alone.
    pub fn pick(&mut self, shown: &[ScoreId], id: ScoreId, mode: SelectMode) {
        let range = || -> Option<Vec<ScoreId>> {
            let from = shown.iter().position(|&s| Some(s) == self.anchor)?;
            let to = shown.iter().position(|&s| s == id)?;
            Some(shown[from.min(to)..=from.max(to)].to_vec())
        };
        match (mode, range()) {
            (SelectMode::Range, Some(range)) => self.ids = range.into_iter().collect(),
            (SelectMode::AddRange, Some(range)) => self.ids.extend(range),
            (SelectMode::Toggle, _) => {
                if !self.ids.remove(&id) {
                    self.ids.insert(id);
                }
                self.anchor = Some(id);
            }
            _ => {
                self.ids = HashSet::from([id]);
                self.anchor = Some(id);
            }
        }
    }

    /// Selects every shown score; the anchor stays.
    pub fn all(&mut self, shown: &[ScoreId]) {
        self.ids = shown.iter().copied().collect();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Forgets the scores no longer shown, the anchor too.
    pub fn keep(&mut self, shown: &[ScoreId]) {
        self.ids.retain(|id| shown.contains(id));
        if self.anchor.is_some_and(|anchor| !shown.contains(&anchor)) {
            self.anchor = None;
        }
    }

    /// The selected scores, in the order of `shown`.
    pub fn in_order(&self, shown: &[ScoreId]) -> Vec<ScoreId> {
        shown
            .iter()
            .copied()
            .filter(|id| self.contains(*id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: [ScoreId; 5] = [ScoreId(1), ScoreId(2), ScoreId(3), ScoreId(4), ScoreId(5)];

    fn ids(selection: &Selection) -> Vec<u64> {
        selection.in_order(&SHOWN).iter().map(|id| id.0).collect()
    }

    fn pick(selection: &mut Selection, id: u64, mode: SelectMode) {
        selection.pick(&SHOWN, ScoreId(id), mode);
    }

    #[test]
    fn replace_selects_one_score_and_anchors_there() {
        let mut selection = Selection::default();
        assert!(selection.is_empty());
        pick(&mut selection, 2, SelectMode::Replace);
        pick(&mut selection, 4, SelectMode::Replace);
        assert_eq!(ids(&selection), [4]);
        assert_eq!(selection.anchor(), Some(ScoreId(4)));
        assert_eq!(selection.len(), 1);
    }

    #[test]
    fn toggle_adds_or_removes_and_moves_the_anchor() {
        let mut selection = Selection::default();
        pick(&mut selection, 1, SelectMode::Replace);
        pick(&mut selection, 3, SelectMode::Toggle);
        assert_eq!(ids(&selection), [1, 3]);
        pick(&mut selection, 1, SelectMode::Toggle);
        assert_eq!(ids(&selection), [3]);
        assert_eq!(selection.anchor(), Some(ScoreId(1)));
    }

    #[test]
    fn a_range_goes_from_the_anchor_either_way_and_keeps_it() {
        let mut selection = Selection::default();
        pick(&mut selection, 3, SelectMode::Replace);
        pick(&mut selection, 5, SelectMode::Range);
        assert_eq!(ids(&selection), [3, 4, 5]);
        pick(&mut selection, 2, SelectMode::Range);
        assert_eq!(ids(&selection), [2, 3]);
        assert_eq!(selection.anchor(), Some(ScoreId(3)));
    }

    #[test]
    fn an_added_range_keeps_the_rest_of_the_selection() {
        let mut selection = Selection::default();
        pick(&mut selection, 1, SelectMode::Replace);
        pick(&mut selection, 4, SelectMode::Toggle);
        pick(&mut selection, 5, SelectMode::AddRange);
        assert_eq!(ids(&selection), [1, 4, 5]);
    }

    #[test]
    fn without_an_anchor_a_range_is_the_score_alone() {
        for mode in [SelectMode::Range, SelectMode::AddRange] {
            let mut selection = Selection::default();
            pick(&mut selection, 4, mode);
            assert_eq!(ids(&selection), [4]);
            assert_eq!(selection.anchor(), Some(ScoreId(4)));
        }
    }

    #[test]
    fn all_selects_every_shown_score_and_clear_forgets_everything() {
        let mut selection = Selection::default();
        pick(&mut selection, 2, SelectMode::Replace);
        selection.all(&SHOWN);
        assert_eq!(ids(&selection), [1, 2, 3, 4, 5]);
        assert_eq!(selection.anchor(), Some(ScoreId(2)));
        selection.clear();
        assert_eq!(selection, Selection::default());
    }

    #[test]
    fn hidden_scores_leave_the_selection_and_the_anchor() {
        let mut selection = Selection::default();
        pick(&mut selection, 2, SelectMode::Replace);
        pick(&mut selection, 4, SelectMode::Range);
        selection.keep(&[ScoreId(3), ScoreId(4)]);
        assert_eq!(ids(&selection), [3, 4]);
        assert_eq!(selection.anchor(), None);
        pick(&mut selection, 4, SelectMode::Replace);
        selection.keep(&[ScoreId(4)]);
        assert_eq!(selection.anchor(), Some(ScoreId(4)));
    }
}
