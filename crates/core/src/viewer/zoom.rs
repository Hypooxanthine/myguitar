//! How large the Viewer shows the pages of a Score.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How large the Viewer shows a page: Whole page (100 %), Full width, or a
/// larger percentage of Whole page, one of [`Zoom::PERCENTS`].
///
/// Where Full width falls among the percentages depends on the page's
/// proportions and the Viewer's size, which only the UI knows: the UI
/// chooses the next step, the backend only checks it is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Zoom {
    /// The whole page fits in the Viewer.
    #[default]
    WholePage,
    /// The page fills the width of the Viewer.
    FullWidth,
    /// A percentage of Whole page, one of [`Zoom::PERCENTS`].
    Percent(u16),
}

/// A zoom off the ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a zoom is \"wholePage\", \"fullWidth\" or one of {:?} percent",
    Zoom::PERCENTS
)]
pub struct InvalidZoom;

impl Zoom {
    /// The percentages of Whole page above it, from the smallest. 100 is
    /// Whole page itself.
    pub const PERCENTS: [u16; 7] = [125, 150, 200, 300, 400, 600, 800];

    /// A percentage of Whole page, if it is on the ladder.
    pub fn percent(percent: u16) -> Result<Self, InvalidZoom> {
        if Self::PERCENTS.contains(&percent) {
            Ok(Self::Percent(percent))
        } else {
            Err(InvalidZoom)
        }
    }
}

/// The names of Whole page and Full width, as the UI and the files spell
/// them.
const WHOLE_PAGE: &str = "wholePage";
const FULL_WIDTH: &str = "fullWidth";

/// `"wholePage"`, `"fullWidth"`, or the percentage of Whole page.
impl Serialize for Zoom {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::WholePage => serializer.serialize_str(WHOLE_PAGE),
            Self::FullWidth => serializer.serialize_str(FULL_WIDTH),
            Self::Percent(percent) => serializer.serialize_u16(*percent),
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
            Raw::Name(name) if name == FULL_WIDTH => Ok(Self::FullWidth),
            Raw::Name(_) => Err(InvalidZoom),
            Raw::Percent(percent) => Self::percent(percent),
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
    fn percentages_are_steps_of_the_ladder() {
        assert_eq!(Zoom::percent(150), Ok(Zoom::Percent(150)));
        assert_eq!(Zoom::percent(800), Ok(Zoom::Percent(800)));
        for percent in [0, 50, 100, 110, 301, 1000] {
            assert_eq!(Zoom::percent(percent), Err(InvalidZoom), "{percent}");
        }
    }

    #[test]
    fn zooms_read_and_write_as_the_ui_spells_them() {
        for (zoom, value) in [
            (Zoom::WholePage, json!("wholePage")),
            (Zoom::FullWidth, json!("fullWidth")),
            (Zoom::Percent(125), json!(125)),
        ] {
            assert_eq!(serde_json::to_value(zoom).unwrap(), value);
            assert_eq!(serde_json::from_value::<Zoom>(value).unwrap(), zoom);
        }
    }

    #[test]
    fn zooms_off_the_ladder_are_refused() {
        for value in [
            json!("huge"),
            json!(100),
            json!(110),
            json!(-1),
            json!(null),
        ] {
            assert!(
                serde_json::from_value::<Zoom>(value.clone()).is_err(),
                "{value}"
            );
        }
    }
}
