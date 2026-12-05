//! How the Viewer shows a Score: each Score keeps its own.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use super::{PagesShown, Zoom};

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
    pub pages_shown: PagesShown,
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
    use crate::viewer::{LeftPages, PageCount};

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
            pages_shown: PagesShown {
                count: PageCount::Two,
                left: LeftPages::Even,
            },
        };
        let value = serde_json::to_value(settings).unwrap();
        assert_eq!(
            value,
            json!({ "zoom": "fullWidth", "pagesShown": { "count": "two", "left": "even" } })
        );
        assert_eq!(serde_json::from_value::<Settings>(value).unwrap(), settings);
    }

    #[test]
    fn a_corrupt_value_reads_as_the_default() {
        let read: Settings = serde_json::from_value(json!({
            "zoom": "huge",
            "pagesShown": { "count": 2 }
        }))
        .unwrap();
        assert_eq!(read, Settings::default());
    }
}
