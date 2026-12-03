//! What the UI can ask for ([`Action`]) and what it shows ([`View`]).
//!
//! The web UI sends one action per user gesture and renders the view it
//! gets back. Every value coming from the UI is validated here.

use std::time::Instant;

use myguitar_core::metronome::{
    BeatUnit, InvalidSetting, Metronome, Player, Settings, Subdivision, Tempo, TimeSignature,
    Volume,
};
use serde::{Deserialize, Serialize};

pub const APP_NAME: &str = "myguitar";

/// The tools of myguitar. Serialized names are stable: they are saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolId {
    Metronome,
}

impl ToolId {
    /// The name shown to the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::Metronome => "Metronome",
        }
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

/// The window title: the application name, then the open tool if any.
pub fn window_title(tool: Option<ToolId>) -> String {
    match tool {
        Some(tool) => format!("{APP_NAME} — {}", tool.name()),
        None => APP_NAME.to_owned(),
    }
}

/// A request from the UI, one per user gesture.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    /// Changes nothing: returns the current view.
    Refresh,
    ChooseTool {
        tool: ToolId,
    },
    TogglePanel,
    /// Starts or stops the metronome.
    Toggle,
    /// Adds `delta` BPM, staying within bounds.
    Nudge {
        delta: i32,
    },
    SetTempo {
        bpm: u16,
    },
    Tap,
    SetSignature {
        beats: u8,
        unit: u8,
    },
    SetSubdivision {
        subdivision: Subdivision,
    },
    SetVolume {
        percent: u8,
    },
}

/// Everything the UI shows, sent back after every action.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub tool: Option<ToolId>,
    /// Whether the tools panel is visible.
    pub panel_shown: bool,
    /// Why there is no sound, if so.
    pub audio_error: Option<String>,
    pub metronome: MetronomeView,
}

/// The metronome's state, with the bounds of each control.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetronomeView {
    pub bpm: u16,
    pub min_bpm: u16,
    pub max_bpm: u16,
    pub beats: u8,
    pub max_beats: u8,
    pub beat_unit: u8,
    pub beat_units: Vec<u8>,
    pub subdivision: Subdivision,
    pub volume: u8,
    pub max_volume: u8,
    pub running: bool,
    pub can_tap: bool,
    /// Index of the beat being played, from 0, while running.
    pub current_beat: Option<u8>,
}

/// The application state behind the UI.
pub struct Backend<P> {
    metronome: Metronome<P>,
    layout: Layout,
    audio_error: Option<String>,
    /// The title last given to the window, to change it only when needed.
    shown_title: Option<String>,
}

impl<P: Player> Backend<P> {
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

    /// Applies `action`, which happened at `now`, and returns the new view.
    /// An invalid value changes nothing.
    pub fn dispatch(&mut self, action: Action, now: Instant) -> Result<View, InvalidSetting> {
        let metronome = &mut self.metronome;
        match action {
            Action::Refresh => {}
            Action::ChooseTool { tool } => self.layout.tool = Some(tool),
            Action::TogglePanel => self.layout.panel_open = !self.layout.panel_open,
            Action::Toggle => metronome.toggle(),
            Action::Nudge { delta } => metronome.change_tempo(delta),
            Action::SetTempo { bpm } => metronome.set_tempo(Tempo::new(bpm)?),
            Action::Tap => {
                metronome.tap(now);
            }
            Action::SetSignature { beats, unit } => {
                metronome.set_signature(TimeSignature::new(beats, BeatUnit::try_from(unit)?)?);
            }
            Action::SetSubdivision { subdivision } => metronome.set_subdivision(subdivision),
            Action::SetVolume { percent } => metronome.set_volume(Volume::new(percent)?),
        }
        Ok(self.view())
    }

    pub fn view(&self) -> View {
        let metronome = &self.metronome;
        let settings = metronome.settings();
        View {
            tool: self.layout.tool,
            panel_shown: self.layout.tool.is_none() || self.layout.panel_open,
            audio_error: self.audio_error.clone(),
            metronome: MetronomeView {
                bpm: settings.tempo.bpm(),
                min_bpm: Tempo::MIN.bpm(),
                max_bpm: Tempo::MAX.bpm(),
                beats: settings.signature.beats(),
                max_beats: TimeSignature::MAX_BEATS,
                beat_unit: settings.signature.unit().denominator(),
                beat_units: BeatUnit::ALL.map(BeatUnit::denominator).to_vec(),
                subdivision: settings.subdivision,
                volume: settings.volume.percent(),
                max_volume: Volume::MAX.percent(),
                running: metronome.is_running(),
                can_tap: metronome.can_tap(),
                current_beat: metronome.current_beat(),
            },
        }
    }

    /// The window title, if it changed since the last call.
    pub fn title_change(&mut self) -> Option<String> {
        let title = window_title(self.layout.tool);
        if self.shown_title.as_ref() == Some(&title) {
            return None;
        }
        self.shown_title = Some(title.clone());
        Some(title)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use myguitar_core::metronome::testing::{PlayerCall, RecordingPlayer};
    use serde_json::json;

    use super::*;

    type TestBackend = Backend<RecordingPlayer>;

    fn backend_with(layout: Layout) -> TestBackend {
        Backend::new(
            Settings::default(),
            layout,
            RecordingPlayer::default(),
            None,
        )
    }

    fn backend() -> TestBackend {
        backend_with(Layout {
            tool: Some(ToolId::Metronome),
            panel_open: true,
        })
    }

    fn send(backend: &mut TestBackend, action: Action) -> View {
        backend.dispatch(action, Instant::now()).unwrap()
    }

    /// Parses an action as the UI sends it.
    fn action(value: serde_json::Value) -> Action {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn actions_are_read_from_the_ui_json() {
        let cases = [
            (json!({ "type": "refresh" }), Action::Refresh),
            (
                json!({ "type": "chooseTool", "tool": "metronome" }),
                Action::ChooseTool {
                    tool: ToolId::Metronome,
                },
            ),
            (json!({ "type": "togglePanel" }), Action::TogglePanel),
            (json!({ "type": "toggle" }), Action::Toggle),
            (
                json!({ "type": "nudge", "delta": -5 }),
                Action::Nudge { delta: -5 },
            ),
            (
                json!({ "type": "setTempo", "bpm": 90 }),
                Action::SetTempo { bpm: 90 },
            ),
            (json!({ "type": "tap" }), Action::Tap),
            (
                json!({ "type": "setSignature", "beats": 7, "unit": 8 }),
                Action::SetSignature { beats: 7, unit: 8 },
            ),
            (
                json!({ "type": "setSubdivision", "subdivision": "Three" }),
                Action::SetSubdivision {
                    subdivision: Subdivision::Three,
                },
            ),
            (
                json!({ "type": "setVolume", "percent": 40 }),
                Action::SetVolume { percent: 40 },
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(action(value.clone()), expected, "{value}");
        }
    }

    #[test]
    fn malformed_actions_are_rejected() {
        for value in [
            json!({ "type": "explode" }),
            json!({ "type": "chooseTool", "tool": "tuner" }),
            json!({ "type": "setTempo", "bpm": -3 }),
            json!({ "type": "setVolume", "percent": 1000 }),
            json!({ "type": "nudge" }),
            json!("toggle"),
        ] {
            assert!(
                serde_json::from_value::<Action>(value.clone()).is_err(),
                "{value}"
            );
        }
    }

    #[test]
    fn the_view_shows_the_settings_and_their_bounds() {
        let view = backend().view();
        assert_eq!(
            serde_json::to_value(&view).unwrap(),
            json!({
                "tool": "metronome",
                "panelShown": true,
                "audioError": null,
                "metronome": {
                    "bpm": 120, "minBpm": 30, "maxBpm": 300,
                    "beats": 4, "maxBeats": 16, "beatUnit": 4, "beatUnits": [4, 8],
                    "subdivision": "Off", "volume": 50, "maxVolume": 100,
                    "running": false, "canTap": true, "currentBeat": null
                }
            })
        );
    }

    #[test]
    fn tempo_actions_adjust_the_tempo() {
        let mut backend = backend();
        for (delta, expected) in [(5, 125), (-1, 124), (-5, 119), (1, 120), (-1000, 30)] {
            let view = send(&mut backend, Action::Nudge { delta });
            assert_eq!(view.metronome.bpm, expected, "after {delta:+}");
        }
        assert_eq!(
            send(&mut backend, Action::SetTempo { bpm: 90 })
                .metronome
                .bpm,
            90
        );
    }

    #[test]
    fn toggle_starts_and_stops_playback() {
        let mut backend = backend();
        let view = send(&mut backend, Action::Toggle);
        assert!(view.metronome.running);
        assert!(!view.metronome.can_tap);
        assert!(!send(&mut backend, Action::Toggle).metronome.running);
        assert_eq!(
            backend.metronome().player().calls,
            [PlayerCall::Start(Settings::default()), PlayerCall::Stop]
        );
    }

    #[test]
    fn tapping_sets_the_tempo_while_stopped() {
        let mut backend = backend();
        let t0 = Instant::now();
        backend.dispatch(Action::Tap, t0).unwrap();
        let view = backend
            .dispatch(Action::Tap, t0 + Duration::from_millis(600))
            .unwrap();
        assert_eq!(view.metronome.bpm, 100);
        assert!(backend.metronome().player().calls.is_empty());
    }

    #[test]
    fn tapping_is_ignored_while_running() {
        let mut backend = backend();
        send(&mut backend, Action::Toggle);
        let t0 = Instant::now();
        backend.dispatch(Action::Tap, t0).unwrap();
        let view = backend
            .dispatch(Action::Tap, t0 + Duration::from_millis(600))
            .unwrap();
        assert_eq!(view.metronome.bpm, 120);
    }

    #[test]
    fn signature_subdivision_and_volume_are_set() {
        let mut backend = backend();
        send(&mut backend, Action::SetSignature { beats: 7, unit: 8 });
        send(
            &mut backend,
            Action::SetSubdivision {
                subdivision: Subdivision::Three,
            },
        );
        let view = send(&mut backend, Action::SetVolume { percent: 40 });
        let settings = backend.metronome().settings();
        assert_eq!(
            settings.signature,
            TimeSignature::new(7, BeatUnit::Eighth).unwrap()
        );
        assert_eq!(settings.subdivision, Subdivision::Three);
        assert_eq!((view.metronome.beats, view.metronome.beat_unit), (7, 8));
        assert_eq!(view.metronome.volume, 40);
    }

    #[test]
    fn out_of_range_values_change_nothing() {
        let mut backend = backend();
        let invalid = [
            (Action::SetTempo { bpm: 301 }, InvalidSetting::Tempo(301)),
            (
                Action::SetSignature { beats: 17, unit: 4 },
                InvalidSetting::Beats(17),
            ),
            (
                Action::SetSignature { beats: 3, unit: 2 },
                InvalidSetting::BeatUnit(2),
            ),
            (
                Action::SetVolume { percent: 101 },
                InvalidSetting::Volume(101),
            ),
        ];
        for (action, error) in invalid {
            assert_eq!(backend.dispatch(action, Instant::now()), Err(error));
        }
        assert_eq!(*backend.metronome().settings(), Settings::default());
    }

    #[test]
    fn shows_the_beat_being_played_only_while_running() {
        let mut backend = backend();
        backend.metronome().player().set_beat(Some(2));
        assert_eq!(
            send(&mut backend, Action::Refresh).metronome.current_beat,
            None
        );
        let view = send(&mut backend, Action::Toggle);
        assert_eq!(view.metronome.current_beat, Some(2));
    }

    #[test]
    fn reports_a_missing_audio_output() {
        let backend = Backend::new(
            Settings::default(),
            Layout::default(),
            RecordingPlayer::default(),
            Some("no audio output device found".to_owned()),
        );
        assert_eq!(
            backend.view().audio_error.as_deref(),
            Some("no audio output device found")
        );
    }

    #[test]
    fn without_a_tool_the_panel_shows_even_if_saved_hidden() {
        for panel_open in [true, false] {
            let backend = backend_with(Layout {
                tool: None,
                panel_open,
            });
            assert!(backend.view().panel_shown, "panel_open: {panel_open}");
        }
    }

    #[test]
    fn choosing_a_tool_opens_it() {
        let mut backend = backend_with(Layout::default());
        let view = send(
            &mut backend,
            Action::ChooseTool {
                tool: ToolId::Metronome,
            },
        );
        assert_eq!(view.tool, Some(ToolId::Metronome));
        assert_eq!(backend.layout().tool, Some(ToolId::Metronome));
    }

    #[test]
    fn the_panel_can_be_hidden_and_shown_again() {
        let mut backend = backend();
        assert!(!send(&mut backend, Action::TogglePanel).panel_shown);
        assert!(!backend.layout().panel_open);
        assert!(send(&mut backend, Action::TogglePanel).panel_shown);
    }

    #[test]
    fn the_window_title_names_the_open_tool() {
        assert_eq!(window_title(None), "myguitar");
        assert_eq!(
            window_title(Some(ToolId::Metronome)),
            "myguitar — Metronome"
        );
    }

    #[test]
    fn the_title_is_reported_only_when_it_changes() {
        let mut backend = backend_with(Layout::default());
        assert_eq!(backend.title_change().as_deref(), Some("myguitar"));
        assert_eq!(backend.title_change(), None);
        send(
            &mut backend,
            Action::ChooseTool {
                tool: ToolId::Metronome,
            },
        );
        assert_eq!(
            backend.title_change().as_deref(),
            Some("myguitar — Metronome")
        );
        assert_eq!(backend.title_change(), None);
    }
}
