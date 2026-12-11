//! How the Viewer shows a Score: each Score keeps its own.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use super::{Page, PageSizes, PagesPerSpread, SpreadTime, Spreads, Zoom};

/// How the Viewer moves from one page to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scrolling {
    /// One page or Spread at a time.
    #[default]
    PageByPage,
    /// Every page, one under the other.
    Vertical,
    /// Every page, side by side.
    Horizontal,
}

/// How the Viewer shows a Score, kept with it in the Library. Each value
/// is left out of the index while it is the default, and a corrupt value
/// reads as the default rather than spoil the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub zoom: Zoom,
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub pages_per_spread: PagesPerSpread,
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub first_page_of_music: Page,
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub scrolling: Scrolling,
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub spread_time: SpreadTime,
    /// Whether its Annotations are hidden.
    #[serde(
        default,
        skip_serializing_if = "is_default",
        deserialize_with = "or_default"
    )]
    pub annotations_hidden: bool,
}

impl Settings {
    /// The Spreads of a Score of these `sizes`: a First page of music past
    /// the last page counts as the last page.
    pub fn spreads(&self, sizes: &PageSizes) -> Spreads {
        Spreads {
            per: self.pages_per_spread,
            music: self.first_page_of_music.min(sizes.last()),
        }
    }
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use std::num::NonZeroU16;

    #[test]
    fn default_settings_write_nothing() {
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap(),
            json!({})
        );
        assert_eq!(
            serde_json::from_value::<Settings>(json!({})).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn settings_read_back_as_written() {
        let settings = Settings {
            zoom: Zoom::FullWidth,
            pages_per_spread: PagesPerSpread::new(3).unwrap(),
            first_page_of_music: Page::new(2).unwrap(),
            scrolling: Scrolling::Horizontal,
            spread_time: SpreadTime::new(45).unwrap(),
            annotations_hidden: true,
        };
        let value = serde_json::to_value(settings).unwrap();
        assert_eq!(
            value,
            json!({
                "zoom": "fullWidth",
                "pagesPerSpread": 3,
                "firstPageOfMusic": 2,
                "scrolling": "horizontal",
                "spreadTime": 45,
                "annotationsHidden": true
            })
        );
        assert_eq!(serde_json::from_value::<Settings>(value).unwrap(), settings);
    }

    #[test]
    fn a_corrupt_value_reads_as_the_default() {
        let read: Settings = serde_json::from_value(json!({
            "zoom": "huge",
            "pagesPerSpread": 5,
            "firstPageOfMusic": 0,
            "scrolling": "diagonal",
            "spreadTime": 0,
            "annotationsHidden": "yes"
        }))
        .unwrap();
        assert_eq!(read, Settings::default());
    }

    #[test]
    fn a_first_page_of_music_past_the_last_page_counts_as_the_last() {
        let settings = Settings {
            first_page_of_music: Page::new(9).unwrap(),
            ..Settings::default()
        };
        let sizes = |count| PageSizes::a4(NonZeroU16::new(count).unwrap());
        assert_eq!(settings.spreads(&sizes(4)).music, Page::new(4).unwrap());
        assert_eq!(settings.spreads(&sizes(12)).music, Page::new(9).unwrap());
        assert_eq!(settings.spreads(&sizes(12)).per, PagesPerSpread::default());
    }
}
