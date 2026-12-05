//! In which order the shown scores come.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use super::score::Score;

/// How the library sorts the shown scores. Unlike the filter, it never
/// hides a score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    /// By title, from A to Z.
    #[default]
    Title,
    /// Most recently opened first, then the never opened ones by title.
    LastOpened,
}

impl Order {
    /// Sorts `shown`, which comes sorted by title.
    pub(crate) fn sort(self, shown: &mut [&Score]) {
        match self {
            Order::Title => {}
            // Stable, and `None < Some`: ties and never opened scores keep
            // the title order, the latter at the end.
            Order::LastOpened => shown.sort_by_key(|score| Reverse(score.last_opened)),
        }
    }
}

/// How the filter sorts the tags that are not selected but count at least
/// one shown score. The others always come by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TagOrder {
    /// By name, from A to Z.
    #[default]
    Name,
    /// The tags carried by the most shown scores first, then by name.
    Scores,
}

#[cfg(test)]
mod tests {
    use super::super::score::tests::score;
    use super::*;

    fn sorted(order: Order) -> Vec<String> {
        let mut scores = [
            score(1, "Blackbird", &[]),
            score(2, "Éléanor", &[]),
            score(3, "Layla", &[]),
            score(4, "Tears", &[]),
            score(5, "Wonderwall", &[]),
        ];
        scores[1].last_opened = Some(10);
        scores[2].last_opened = Some(30);
        scores[4].last_opened = Some(10);
        let mut shown: Vec<&Score> = scores.iter().collect();
        order.sort(&mut shown);
        shown.iter().map(|score| score.title.to_string()).collect()
    }

    #[test]
    fn by_title_keeps_the_title_order() {
        assert_eq!(
            sorted(Order::Title),
            ["Blackbird", "Éléanor", "Layla", "Tears", "Wonderwall"]
        );
    }

    #[test]
    fn by_last_opened_puts_the_most_recent_first_and_never_opened_last() {
        assert_eq!(
            sorted(Order::LastOpened),
            ["Layla", "Éléanor", "Wonderwall", "Blackbird", "Tears"]
        );
    }
}
