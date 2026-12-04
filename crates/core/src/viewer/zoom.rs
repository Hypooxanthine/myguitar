//! How large the Viewer shows the pages of a Score.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How large the Viewer shows a page: the whole page, or a percentage of
/// Full width. The ladder, from the smallest: Whole page, then
/// [`Zoom::WIDTHS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Zoom {
    /// The whole page fits in the Viewer.
    #[default]
    WholePage,
    /// A percentage of Full width, one of [`Zoom::WIDTHS`].
    Width(u16),
}

/// A zoom off the ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a zoom is \"wholePage\" or one of {:?} percent", Zoom::WIDTHS)]
pub struct InvalidZoom;

impl Zoom {
    /// The percentages of Full width, from the smallest: 100 is Full width.
    pub const WIDTHS: [u16; 5] = [100, 125, 150, 200, 300];
    pub const FULL_WIDTH: Self = Self::Width(100);

    /// A percentage of Full width, if it is on the ladder.
    pub fn width(percent: u16) -> Result<Self, InvalidZoom> {
        if Self::WIDTHS.contains(&percent) {
            Ok(Self::Width(percent))
        } else {
            Err(InvalidZoom)
        }
    }

    /// The next step up the ladder, or this one at the top.
    pub fn larger(self) -> Self {
        Self::ladder()
            .skip_while(|step| *step != self)
            .nth(1)
            .unwrap_or(self)
    }

    /// The next step down the ladder, or this one at the bottom.
    pub fn smaller(self) -> Self {
        Self::ladder()
            .take_while(|step| *step != self)
            .last()
            .unwrap_or(self)
    }

    fn ladder() -> impl Iterator<Item = Self> {
        std::iter::once(Self::WholePage).chain(Self::WIDTHS.map(Self::Width))
    }
}

/// The name of Whole page as the UI and the files spell it.
const WHOLE_PAGE: &str = "wholePage";

/// `"wholePage"`, or the percentage of Full width.
impl Serialize for Zoom {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::WholePage => serializer.serialize_str(WHOLE_PAGE),
            Self::Width(percent) => serializer.serialize_u16(*percent),
        }
    }
}

/// Refuses anything off the ladder.
impl<'de> Deserialize<'de> for Zoom {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Name(String),
            Percent(u16),
        }
        let zoom = match Raw::deserialize(deserializer)? {
            Raw::Name(name) if name == WHOLE_PAGE => Ok(Self::WholePage),
            Raw::Name(_) => Err(InvalidZoom),
            Raw::Percent(percent) => Self::width(percent),
        };
        zoom.map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_score_never_zoomed_shows_the_whole_page() {
        assert_eq!(Zoom::default(), Zoom::WholePage);
    }

    #[test]
    fn widths_are_steps_of_the_ladder() {
        assert_eq!(Zoom::width(100), Ok(Zoom::FULL_WIDTH));
        assert_eq!(Zoom::width(150), Ok(Zoom::Width(150)));
        for percent in [0, 50, 99, 110, 301, 400] {
            assert_eq!(Zoom::width(percent), Err(InvalidZoom), "{percent}");
        }
    }

    #[test]
    fn zooming_walks_the_ladder_and_stays_at_its_ends() {
        let mut steps = vec![Zoom::WholePage];
        while *steps.last().unwrap() != steps.last().unwrap().larger() {
            steps.push(steps.last().unwrap().larger());
        }
        assert_eq!(
            steps,
            [
                Zoom::WholePage,
                Zoom::Width(100),
                Zoom::Width(125),
                Zoom::Width(150),
                Zoom::Width(200),
                Zoom::Width(300),
            ]
        );
        for pair in steps.windows(2) {
            assert_eq!(pair[1].smaller(), pair[0]);
        }
        assert_eq!(Zoom::WholePage.smaller(), Zoom::WholePage);
    }

    #[test]
    fn zooms_read_and_write_as_the_ui_spells_them() {
        for (zoom, value) in [
            (Zoom::WholePage, json!("wholePage")),
            (Zoom::Width(125), json!(125)),
        ] {
            assert_eq!(serde_json::to_value(zoom).unwrap(), value);
            assert_eq!(serde_json::from_value::<Zoom>(value).unwrap(), zoom);
        }
    }

    #[test]
    fn zooms_off_the_ladder_are_refused() {
        for value in [json!("fullWidth"), json!(110), json!(-1), json!(null)] {
            assert!(
                serde_json::from_value::<Zoom>(value.clone()).is_err(),
                "{value}"
            );
        }
    }
}
