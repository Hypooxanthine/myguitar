//! Drives the application shell: the tools panel and the window title.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use myguitar::{Layout, MyGuitarApp, ToolId, window_title};
use myguitar_core::metronome::Settings;
use myguitar_core::metronome::testing::RecordingPlayer;

type App = MyGuitarApp<RecordingPlayer>;

fn harness_with(layout: Layout) -> Harness<'static, App> {
    let app = App::new(
        Settings::default(),
        layout,
        RecordingPlayer::default(),
        None,
    );
    Harness::new_ui_state(|ui, app: &mut App| app.show(ui), app)
}

fn metronome_open(panel_open: bool) -> Layout {
    Layout {
        tool: Some(ToolId::Metronome),
        panel_open,
    }
}

/// How many widgets are labelled "Metronome": its panel entry and heading.
fn metronome_labels(harness: &Harness<'_, App>) -> usize {
    harness.query_all_by_label("Metronome").count()
}

/// Processes queued input, then renders the resulting state.
fn settle(harness: &mut Harness<'_, App>) {
    harness.run_steps(2);
}

#[test]
fn without_a_tool_the_panel_invites_to_choose_one() {
    let mut harness = harness_with(Layout::default());
    harness.run();
    harness.get_by_label("Choose a tool in the side panel.");
    harness.get_by_label("Metronome");
    assert!(harness.query_by_label("120 BPM").is_none());
    assert!(harness.query_by_label("Hide tools").is_none());
}

#[test]
fn without_a_tool_the_panel_shows_even_if_saved_hidden() {
    let mut harness = harness_with(Layout {
        tool: None,
        panel_open: false,
    });
    harness.run();
    harness.get_by_label("Metronome");
    assert!(harness.query_by_label("Show tools").is_none());
}

#[test]
fn choosing_a_tool_in_the_panel_opens_it() {
    let mut harness = harness_with(Layout::default());
    harness.get_by_label("Metronome").click();
    settle(&mut harness);
    assert_eq!(harness.state().layout().tool, Some(ToolId::Metronome));
    harness.get_by_label("120 BPM");
    assert!(
        harness
            .query_by_label("Choose a tool in the side panel.")
            .is_none()
    );
}

#[test]
fn the_panel_can_be_hidden_and_shown_again() {
    let mut harness = harness_with(metronome_open(true));
    harness.get_by_label("Hide tools").click();
    settle(&mut harness);
    assert!(!harness.state().layout().panel_open);
    // Only the metronome heading is left, not its panel entry.
    assert_eq!(metronome_labels(&harness), 1);
    harness.get_by_label("120 BPM");

    harness.get_by_label("Show tools").click();
    settle(&mut harness);
    assert!(harness.state().layout().panel_open);
    assert_eq!(metronome_labels(&harness), 2);
}

#[test]
fn the_window_title_names_the_open_tool() {
    assert_eq!(window_title(None), "myguitar");
    assert_eq!(
        window_title(Some(ToolId::Metronome)),
        "myguitar — Metronome"
    );
}
