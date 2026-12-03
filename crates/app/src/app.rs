//! The application shell: tools panel, persistence and window title.

use eframe::egui::{self, Button, Panel, Role, Ui, ViewportCommand, WidgetInfo, vec2};
use myguitar_core::metronome::{Metronome, Player, Settings};

use crate::metronome_view;

pub const APP_NAME: &str = "myguitar";
const METRONOME_KEY: &str = "metronome";
const TOOL_KEY: &str = "tool";
const PANEL_OPEN_KEY: &str = "tools_panel_open";

/// The tools of myguitar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolId {
    Metronome,
}

impl ToolId {
    /// Every tool, in panel order.
    pub const ALL: [Self; 1] = [Self::Metronome];

    /// The name shown to the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::Metronome => "Metronome",
        }
    }

    /// Stable identifier in saved data, independent of the displayed name.
    fn storage_key(self) -> &'static str {
        match self {
            Self::Metronome => "metronome",
        }
    }

    fn from_storage_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.storage_key() == key)
    }
}

/// What the shell shows: the open tool and whether the tools panel is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// `None` only until the user chooses a tool: a tool cannot be closed.
    pub tool: Option<ToolId>,
    /// Ignored while no tool is open: the panel is then the only way forward.
    pub panel_open: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            tool: None,
            panel_open: true,
        }
    }
}

/// Reads the saved metronome settings; defaults when missing or invalid.
pub fn load_settings(storage: Option<&dyn eframe::Storage>) -> Settings {
    // Values are validated on deserialization: anything invalid gives `None`.
    storage
        .and_then(|storage| eframe::get_value(storage, METRONOME_KEY))
        .unwrap_or_default()
}

/// Reads the saved layout; an unknown or corrupt tool opens no tool.
pub fn load_layout(storage: Option<&dyn eframe::Storage>) -> Layout {
    let Some(storage) = storage else {
        return Layout::default();
    };
    let tool = eframe::get_value::<String>(storage, TOOL_KEY)
        .and_then(|key| ToolId::from_storage_key(&key));
    let panel_open = eframe::get_value(storage, PANEL_OPEN_KEY).unwrap_or(true);
    Layout { tool, panel_open }
}

/// The window title: the application name, then the open tool if any.
pub fn window_title(tool: Option<ToolId>) -> String {
    match tool {
        Some(tool) => format!("{APP_NAME} — {}", tool.name()),
        None => APP_NAME.to_owned(),
    }
}

/// The myguitar application.
pub struct MyGuitarApp<P> {
    metronome: Metronome<P>,
    layout: Layout,
    audio_error: Option<String>,
    /// The title last sent to the window, to send it only on change.
    shown_title: Option<String>,
}

impl<P: Player> MyGuitarApp<P> {
    /// `audio_error` explains why there is no sound, if so.
    pub fn new(settings: Settings, layout: Layout, player: P, audio_error: Option<String>) -> Self {
        Self {
            metronome: Metronome::new(settings, player),
            layout,
            audio_error,
            shown_title: None,
        }
    }

    pub fn metronome(&self) -> &Metronome<P> {
        &self.metronome
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Draws the application in `ui`.
    pub fn show(&mut self, ui: &mut Ui) {
        self.update_title(ui.ctx());
        let panel_shown = self.layout.tool.is_none() || self.layout.panel_open;
        if panel_shown {
            Panel::left("tools")
                .resizable(false)
                .show(ui, |ui| self.tools_panel(ui));
        }
        match self.layout.tool {
            None => {
                ui.label("Choose a tool in the side panel.");
            }
            Some(tool) => {
                if !panel_shown {
                    self.panel_toggle(ui);
                }
                match tool {
                    ToolId::Metronome => {
                        metronome_view::show(ui, &mut self.metronome, self.audio_error.as_deref());
                    }
                }
            }
        }
    }

    fn tools_panel(&mut self, ui: &mut Ui) {
        if self.layout.tool.is_some() {
            self.panel_toggle(ui);
        }
        for tool in ToolId::ALL {
            if ui
                .selectable_label(self.layout.tool == Some(tool), tool.name())
                .clicked()
            {
                self.layout.tool = Some(tool);
            }
        }
    }

    /// The menu button: three painted bars, since egui's default fonts lack
    /// a menu glyph. Its accessible label says what it does.
    fn panel_toggle(&mut self, ui: &mut Ui) {
        let label = if self.layout.panel_open {
            "Hide tools"
        } else {
            "Show tools"
        };
        let response = ui
            .add(Button::new("").min_size(vec2(28.0, 24.0)))
            .on_hover_text(label);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let stroke = ui.style().interact(&response).fg_stroke;
        let center = response.rect.center();
        for dy in [-5.0, 0.0, 5.0] {
            let y = center.y + dy;
            ui.painter()
                .hline((center.x - 7.0)..=(center.x + 7.0), y, stroke);
        }
        if response.clicked() {
            self.layout.panel_open = !self.layout.panel_open;
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = window_title(self.layout.tool);
        if self.shown_title.as_ref() != Some(&title) {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.shown_title = Some(title);
        }
    }
}

impl<P: Player> eframe::App for MyGuitarApp<P> {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Frame::central_panel(ui.style()).show(ui, |ui| self.show(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, METRONOME_KEY, self.metronome.settings());
        match self.layout.tool {
            Some(tool) => eframe::set_value(storage, TOOL_KEY, &tool.storage_key()),
            None => storage.remove_string(TOOL_KEY),
        }
        eframe::set_value(storage, PANEL_OPEN_KEY, &self.layout.panel_open);
    }
}
