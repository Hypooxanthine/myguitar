//! Starts myguitar. Window and audio device setup only: excluded from coverage.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use myguitar::{APP_NAME, MyGuitarApp, load_layout, load_settings};
use myguitar_core::metronome::NullPlayer;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([720.0, 560.0])
            .with_min_inner_size([480.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            let settings = load_settings(cc.storage);
            let layout = load_layout(cc.storage);
            let app: Box<dyn eframe::App> = match myguitar_audio::open_default_output() {
                Ok(player) => Box::new(MyGuitarApp::new(settings, layout, player, None)),
                Err(error) => Box::new(MyGuitarApp::new(
                    settings,
                    layout,
                    NullPlayer,
                    Some(error.to_string()),
                )),
            };
            Ok(app)
        }),
    )
}
