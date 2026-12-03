//! The application shell: tools, persistence and error reporting.

use eframe::egui;
use myguitar_core::metronome::{Metronome, Player, Settings};

use crate::metronome_view;

pub const APP_NAME: &str = "myguitar";
const METRONOME_KEY: &str = "metronome";

/// Reads the saved metronome settings; defaults when missing or invalid.
pub fn load_settings(storage: Option<&dyn eframe::Storage>) -> Settings {
    // Values are validated on deserialization: anything invalid gives `None`.
    storage
        .and_then(|storage| eframe::get_value(storage, METRONOME_KEY))
        .unwrap_or_default()
}

/// The myguitar application.
pub struct MyGuitarApp<P> {
    metronome: Metronome<P>,
    audio_error: Option<String>,
}

impl<P: Player> MyGuitarApp<P> {
    /// `audio_error` explains why there is no sound, if so.
    pub fn new(settings: Settings, player: P, audio_error: Option<String>) -> Self {
        Self {
            metronome: Metronome::new(settings, player),
            audio_error,
        }
    }

    pub fn metronome(&self) -> &Metronome<P> {
        &self.metronome
    }

    /// Draws the application in `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = &self.audio_error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("Sound unavailable: {error}"),
            );
            ui.separator();
        }
        metronome_view::show(ui, &mut self.metronome);
    }
}

impl<P: Player> eframe::App for MyGuitarApp<P> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Frame::central_panel(ui.style()).show(ui, |ui| self.show(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, METRONOME_KEY, self.metronome.settings());
    }
}
