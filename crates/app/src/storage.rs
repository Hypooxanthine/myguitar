//! Saves the settings and layout to a JSON file between runs.
//!
//! Bad stored data never prevents starting: each value that is missing,
//! corrupt or out of range falls back to its default on its own.

use std::fs;
use std::io;
use std::path::Path;

use myguitar_core::metronome::Settings;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::backend::{Layout, ToolId};

const METRONOME_KEY: &str = "metronome";
const TOOL_KEY: &str = "tool";
const PANEL_OPEN_KEY: &str = "toolsPanelOpen";

/// What is kept between runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Saved {
    pub settings: Settings,
    pub layout: Layout,
}

impl Saved {
    /// Reads saved data; any unreadable part gives its default.
    pub fn from_json(text: &str) -> Self {
        let root: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        Self {
            settings: field(&root, METRONOME_KEY).unwrap_or_default(),
            layout: Layout {
                // An unknown or corrupt tool opens no tool.
                tool: field::<ToolId>(&root, TOOL_KEY),
                panel_open: field(&root, PANEL_OPEN_KEY).unwrap_or(true),
            },
        }
    }

    pub fn to_json(&self) -> String {
        json!({
            METRONOME_KEY: self.settings,
            TOOL_KEY: self.layout.tool,
            PANEL_OPEN_KEY: self.layout.panel_open,
        })
        .to_string()
    }

    /// Reads the file at `path`; defaults if it is missing or unreadable.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::from_json(&text))
            .unwrap_or_default()
    }

    /// Writes the file at `path`, creating its folder if needed.
    ///
    /// Writes a temporary file first, then renames it: a crash while saving
    /// leaves the previous file intact.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, self.to_json())?;
        fs::rename(&temporary, path)
    }
}

/// The value of `key`, if present and valid.
fn field<T: DeserializeOwned>(root: &Value, key: &str) -> Option<T> {
    root.get(key).and_then(|value| T::deserialize(value).ok())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use myguitar_core::metronome::{Subdivision, Tempo};

    use super::*;

    fn customized() -> Saved {
        Saved {
            settings: Settings {
                tempo: Tempo::new(92).unwrap(),
                subdivision: Subdivision::Four,
                ..Settings::default()
            },
            layout: Layout {
                tool: Some(ToolId::Metronome),
                panel_open: false,
            },
        }
    }

    /// A file path unique to the calling test, in a fresh folder.
    fn temp_path(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("myguitar-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder.join("nested").join("state.json")
    }

    #[test]
    fn the_first_layout_has_no_tool_and_an_open_panel() {
        let saved = Saved::default();
        assert_eq!(saved.settings, Settings::default());
        assert_eq!(
            saved.layout,
            Layout {
                tool: None,
                panel_open: true
            }
        );
    }

    #[test]
    fn saved_data_is_restored() {
        for saved in [customized(), Saved::default()] {
            assert_eq!(Saved::from_json(&saved.to_json()), saved, "{saved:?}");
        }
    }

    #[test]
    fn corrupt_files_give_defaults() {
        for text in ["", "not json at all", "42", "[]", "{}"] {
            assert_eq!(Saved::from_json(text), Saved::default(), "{text}");
        }
    }

    #[test]
    fn each_bad_value_falls_back_on_its_own() {
        let text = r#"{"metronome": {"tempo": 999}, "tool": "metronome", "toolsPanelOpen": "yes"}"#;
        let saved = Saved::from_json(text);
        assert_eq!(saved.settings, Settings::default());
        assert_eq!(saved.layout.tool, Some(ToolId::Metronome));
        assert!(saved.layout.panel_open);
    }

    #[test]
    fn an_unknown_or_corrupt_tool_opens_no_tool() {
        for tool in [r#""tuner""#, "42", "null"] {
            let text = format!(r#"{{"tool": {tool}}}"#);
            assert_eq!(Saved::from_json(&text).layout.tool, None, "{tool}");
        }
    }

    #[test]
    fn saves_to_a_file_and_loads_it_back() {
        let path = temp_path("roundtrip");
        assert_eq!(Saved::load(&path), Saved::default(), "missing file");
        customized().save(&path).unwrap();
        assert_eq!(Saved::load(&path), customized());
        Saved::default().save(&path).unwrap();
        assert_eq!(Saved::load(&path), Saved::default(), "overwritten");
        assert!(!path.with_extension("json.tmp").exists());
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn saving_reports_an_unwritable_place() {
        let path = temp_path("unwritable");
        let blocker = path.parent().unwrap();
        fs::create_dir_all(blocker.parent().unwrap()).unwrap();
        // A file where the folder should be.
        fs::write(blocker, "").unwrap();
        assert!(customized().save(&path).is_err());
        fs::remove_dir_all(blocker.parent().unwrap()).unwrap();
    }
}
