//! Drives the metronome UI as a user would: by accessible labels, clicks and keys.

use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use myguitar::{Layout, MyGuitarApp, ToolId};
use myguitar_core::metronome::testing::{PlayerCall, RecordingPlayer};
use myguitar_core::metronome::{BeatUnit, Settings, Subdivision, TimeSignature};

type App = MyGuitarApp<RecordingPlayer>;

fn harness_with(audio_error: Option<&str>) -> Harness<'static, App> {
    let app = App::new(
        Settings::default(),
        Layout {
            tool: Some(ToolId::Metronome),
            panel_open: true,
        },
        RecordingPlayer::default(),
        audio_error.map(String::from),
    );
    Harness::new_ui_state(|ui, app: &mut App| app.show(ui), app)
}

fn harness() -> Harness<'static, App> {
    harness_with(None)
}

/// Processes queued input, then renders the resulting state.
fn settle(harness: &mut Harness<'_, App>) {
    harness.run_steps(2);
}

fn settings(harness: &Harness<'_, App>) -> Settings {
    *harness.state().metronome().settings()
}

fn bpm(harness: &Harness<'_, App>) -> u16 {
    settings(harness).tempo.bpm()
}

#[test]
fn shows_the_tempo_with_accessible_controls() {
    let mut harness = harness();
    harness.run();
    harness.get_by_label("120 BPM");
    harness.get_by_label("Start");
    harness.get_by_label("Stopped");
}

#[test]
fn tempo_buttons_adjust_the_tempo() {
    let mut harness = harness();
    for (button, expected) in [("+5", 125), ("-1", 124), ("-5", 119), ("+1", 120)] {
        harness.get_by_label(button).click();
        settle(&mut harness);
        assert_eq!(bpm(&harness), expected, "after {button}");
    }
    harness.get_by_label("120 BPM");
}

#[test]
fn start_button_toggles_playback() {
    let mut harness = harness();
    harness.get_by_label("Start").click();
    settle(&mut harness);
    assert!(harness.state().metronome().is_running());
    harness.get_by_label("Stop").click();
    settle(&mut harness);
    assert!(!harness.state().metronome().is_running());
    assert_eq!(
        harness.state().metronome().player().calls,
        [PlayerCall::Start(Settings::default()), PlayerCall::Stop]
    );
}

#[test]
fn keyboard_shortcuts_drive_the_metronome() {
    let mut harness = harness();
    let presses = [
        (Modifiers::NONE, Key::ArrowUp, 121),
        (Modifiers::NONE, Key::ArrowRight, 122),
        (Modifiers::NONE, Key::ArrowDown, 121),
        (Modifiers::NONE, Key::ArrowLeft, 120),
        (Modifiers::SHIFT, Key::ArrowUp, 125),
        (Modifiers::SHIFT, Key::ArrowRight, 130),
        (Modifiers::SHIFT, Key::ArrowDown, 125),
        (Modifiers::SHIFT, Key::ArrowLeft, 120),
    ];
    for (modifiers, key, expected) in presses {
        harness.key_press_modifiers(modifiers, key);
        settle(&mut harness);
        assert_eq!(bpm(&harness), expected, "after {modifiers:?} {key:?}");
    }
    harness.key_press(Key::Space);
    settle(&mut harness);
    assert!(harness.state().metronome().is_running());
    harness.key_press(Key::Space);
    settle(&mut harness);
    assert!(!harness.state().metronome().is_running());
}

#[test]
fn tapping_sets_the_tempo_while_stopped() {
    let mut harness = harness();
    harness.key_press(Key::T);
    settle(&mut harness);
    harness.get_by_label("Tap").click();
    settle(&mut harness);
    // Two taps a few microseconds apart: far above the maximum tempo.
    assert_eq!(bpm(&harness), 300);
    assert!(harness.state().metronome().player().calls.is_empty());
}

#[test]
fn tapping_is_disabled_while_running() {
    let mut harness = harness();
    harness.key_press(Key::Space);
    settle(&mut harness);
    assert!(harness.get_by_label("Tap").accesskit_node().is_disabled());
    harness.key_press(Key::T);
    settle(&mut harness);
    harness.key_press(Key::T);
    settle(&mut harness);
    assert_eq!(bpm(&harness), 120);
}

#[test]
fn subdivision_buttons_select_the_subdivision() {
    let mut harness = harness();
    harness.get_by_label("×3").click();
    settle(&mut harness);
    assert_eq!(settings(&harness).subdivision, Subdivision::Three);
    harness.get_by_label("None").click();
    settle(&mut harness);
    assert_eq!(settings(&harness).subdivision, Subdivision::Off);
}

#[test]
fn time_signature_is_chosen_from_lists() {
    let mut harness = harness();
    harness.get_by_label("Beats per bar").click();
    settle(&mut harness);
    harness.get_by_label("7").click();
    settle(&mut harness);
    harness.get_by_label("Beat unit").click();
    settle(&mut harness);
    harness.get_by_label("8").click();
    settle(&mut harness);
    assert_eq!(
        settings(&harness).signature,
        TimeSignature::new(7, BeatUnit::Eighth).unwrap()
    );
}

#[test]
fn shows_the_beat_being_played() {
    let mut harness = harness();
    harness.state().metronome().player().set_beat(Some(2));
    harness.get_by_label("Start").click();
    settle(&mut harness);
    harness.get_by_label("Beat 3 of 4");
}

#[test]
fn reports_a_missing_audio_output() {
    let mut harness = harness_with(Some("no audio output device found"));
    harness.run();
    harness.get_by_label("Sound unavailable: no audio output device found");
}
