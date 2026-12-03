//! Settings survive a restart, and bad stored data never prevents starting.

use std::collections::HashMap;

use eframe::{App as _, Storage};
use myguitar::{Layout, MyGuitarApp, ToolId, load_layout, load_settings};
use myguitar_core::metronome::{NullPlayer, Settings, Subdivision, Tempo};

#[derive(Default)]
struct MemoryStorage(HashMap<String, String>);

impl Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn first_launch_uses_defaults() {
    assert_eq!(load_settings(None), Settings::default());
    assert_eq!(
        load_settings(Some(&MemoryStorage::default())),
        Settings::default()
    );
    assert_eq!(load_layout(None), Layout::default());
    assert_eq!(
        load_layout(Some(&MemoryStorage::default())),
        Layout::default()
    );
}

#[test]
fn the_first_layout_has_no_tool_and_an_open_panel() {
    assert_eq!(
        Layout::default(),
        Layout {
            tool: None,
            panel_open: true
        }
    );
}

#[test]
fn saved_settings_are_restored() {
    let settings = Settings {
        tempo: Tempo::new(92).unwrap(),
        subdivision: Subdivision::Four,
        ..Settings::default()
    };
    let mut app = MyGuitarApp::new(settings, Layout::default(), NullPlayer, None);
    let mut storage = MemoryStorage::default();
    app.save(&mut storage);
    assert_eq!(load_settings(Some(&storage)), settings);
}

#[test]
fn saved_layout_is_restored() {
    for layout in [
        Layout {
            tool: Some(ToolId::Metronome),
            panel_open: false,
        },
        Layout::default(),
    ] {
        let mut app = MyGuitarApp::new(Settings::default(), layout, NullPlayer, None);
        // A previous save must not leak into this one.
        let mut storage = MemoryStorage::default();
        storage.0.insert("tool".into(), "\"metronome\"".into());
        app.save(&mut storage);
        assert_eq!(load_layout(Some(&storage)), layout, "{layout:?}");
    }
}

#[test]
fn corrupt_or_out_of_range_data_falls_back_to_defaults() {
    for stored in ["not ron at all", "(tempo: 999)"] {
        let mut storage = MemoryStorage::default();
        storage.0.insert("metronome".into(), stored.into());
        assert_eq!(
            load_settings(Some(&storage)),
            Settings::default(),
            "{stored}"
        );
    }
}

#[test]
fn an_unknown_or_corrupt_tool_opens_no_tool() {
    for stored in ["\"tuner\"", "not ron at all", "42"] {
        let mut storage = MemoryStorage::default();
        storage.0.insert("tool".into(), stored.into());
        assert_eq!(load_layout(Some(&storage)).tool, None, "{stored}");
    }
}
