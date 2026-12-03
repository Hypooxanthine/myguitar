//! The metronome view and its keyboard shortcuts.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Button, Color32, ComboBox, Key, Modifiers, RichText, Sense, Slider, Ui, vec2,
};
use myguitar_core::metronome::{
    BeatUnit, Metronome, Player, Subdivision, Tempo, TimeSignature, Volume,
};

/// How often the beat indicator refreshes while playing.
const REFRESH: Duration = Duration::from_millis(15);
/// How long a button looks pressed after its shortcut, in seconds.
const PRESSED_LOOK_SECONDS: f64 = 0.15;
const SHORTCUTS_HELP: &str = "Space: start/stop · Arrows: ±1 BPM · Shift + arrows: ±5 BPM · T: tap";

/// Draws the metronome and handles its shortcuts. `audio_error` explains
/// why there is no sound, if so.
pub(crate) fn show<P: Player>(
    ui: &mut Ui,
    metronome: &mut Metronome<P>,
    audio_error: Option<&str>,
) {
    // Before any widget, so a focused button cannot also react to Space.
    let shortcuts = read_shortcuts(ui.ctx());

    if let Some(error) = audio_error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Sound unavailable: {error}"),
        );
        ui.separator();
    }
    ui.heading("Metronome");
    tempo_controls(ui, metronome, &shortcuts);
    ui.separator();
    time_signature_controls(ui, metronome);
    subdivision_controls(ui, metronome);
    volume_control(ui, metronome);
    ui.separator();
    beat_indicator(ui, metronome);
    transport(ui, metronome, &shortcuts);
    ui.small(SHORTCUTS_HELP);

    if metronome.is_running() {
        ui.ctx().request_repaint_after(REFRESH);
    }
}

/// Consumes this frame's shortcut keys and returns the commands they trigger.
fn read_shortcuts(ctx: &egui::Context) -> Vec<Command> {
    if ctx.egui_wants_keyboard_input() {
        return Vec::new();
    }
    ctx.input_mut(|input| {
        let mut commands = Vec::new();
        for (key, sign) in [
            (Key::ArrowUp, 1),
            (Key::ArrowRight, 1),
            (Key::ArrowDown, -1),
            (Key::ArrowLeft, -1),
        ] {
            // Shift first: the plain shortcut would also match with Shift held.
            if input.consume_key(Modifiers::SHIFT, key) {
                commands.push(Command::Nudge(5 * sign));
            }
            if input.consume_key(Modifiers::NONE, key) {
                commands.push(Command::Nudge(sign));
            }
        }
        if input.consume_key(Modifiers::NONE, Key::T) {
            commands.push(Command::Tap);
        }
        if input.consume_key(Modifiers::NONE, Key::Space) {
            commands.push(Command::Toggle);
        }
        commands
    })
}

/// Adds a button that its shortcut activates as if clicked: same action,
/// same pressed look, and nothing when disabled. Returns the response and
/// whether the button was activated.
fn command_button(
    ui: &mut Ui,
    button: Button<'_>,
    command: Command,
    shortcuts: &[Command],
    enabled: bool,
) -> (egui::Response, bool) {
    let by_shortcut = enabled && shortcuts.contains(&command);
    if by_shortcut {
        let now = ui.input(|input| input.time);
        ui.data_mut(|data| data.insert_temp(pressed_look_id(command), now));
        ui.ctx().request_repaint();
    }
    let pressed = has_pressed_look(ui.ctx(), command);
    let response = ui
        .scope(|ui| {
            if pressed {
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive = widgets.active;
                widgets.hovered = widgets.active;
            }
            ui.add_enabled(enabled, button)
        })
        .inner;
    if pressed {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(PRESSED_LOOK_SECONDS));
    }
    let activated = by_shortcut || response.clicked();
    (response, activated)
}

fn pressed_look_id(command: Command) -> egui::Id {
    // Same id every frame: `unique` hashes its source, which is app-wide unique.
    egui::Id::unique(("metronome-pressed-look", command))
}

fn tempo_controls<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>, shortcuts: &[Command]) {
    let tempo = metronome.settings().tempo;
    ui.label(
        RichText::new(format!("{} BPM", tempo.bpm()))
            .size(40.0)
            .strong(),
    );
    ui.horizontal(|ui| {
        for delta in [-5, -1, 1, 5] {
            let button = Button::new(format!("{delta:+}"));
            let (_, activated) = command_button(ui, button, Command::Nudge(delta), shortcuts, true);
            if activated {
                metronome.change_tempo(delta);
            }
        }
        let (tap, activated) = command_button(
            ui,
            Button::new("Tap"),
            Command::Tap,
            shortcuts,
            metronome.can_tap(),
        );
        tap.on_hover_text("Tap the tempo (T)")
            .on_disabled_hover_text("Stop the metronome to tap the tempo");
        if activated {
            metronome.tap(Instant::now());
        }
    });
    let mut bpm = tempo.bpm();
    let range = Tempo::MIN.bpm()..=Tempo::MAX.bpm();
    if ui.add(Slider::new(&mut bpm, range).text("Tempo")).changed() {
        metronome.set_tempo(Tempo::clamped(f64::from(bpm)));
    }
}

fn time_signature_controls<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    let signature = metronome.settings().signature;
    let (mut beats, mut unit) = (signature.beats(), signature.unit());
    ui.horizontal(|ui| {
        ComboBox::from_label("Beats per bar")
            .selected_text(beats.to_string())
            .show_ui(ui, |ui| {
                for n in 1..=TimeSignature::MAX_BEATS {
                    ui.selectable_value(&mut beats, n, n.to_string());
                }
            });
        ComboBox::from_label("Beat unit")
            .selected_text(unit.denominator().to_string())
            .show_ui(ui, |ui| {
                for option in BeatUnit::ALL {
                    ui.selectable_value(&mut unit, option, option.denominator().to_string());
                }
            });
    });
    if (beats, unit) != (signature.beats(), signature.unit())
        && let Ok(signature) = TimeSignature::new(beats, unit)
    {
        metronome.set_signature(signature);
    }
}

fn subdivision_controls<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    let current = metronome.settings().subdivision;
    ui.horizontal(|ui| {
        ui.label("Subdivision");
        for option in Subdivision::ALL {
            if ui
                .selectable_label(current == option, subdivision_label(option))
                .clicked()
            {
                metronome.set_subdivision(option);
            }
        }
    });
}

fn subdivision_label(subdivision: Subdivision) -> &'static str {
    match subdivision {
        Subdivision::Off => "None",
        Subdivision::Two => "×2",
        Subdivision::Three => "×3",
        Subdivision::Four => "×4",
    }
}

fn volume_control<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    let mut percent = metronome.settings().volume.percent();
    let slider = Slider::new(&mut percent, 0..=Volume::MAX.percent())
        .text("Volume")
        .suffix("%");
    if ui.add(slider).changed()
        && let Ok(volume) = Volume::new(percent)
    {
        metronome.set_volume(volume);
    }
}

/// One dot per beat, the current one lit, plus the same information as text.
fn beat_indicator<P: Player>(ui: &mut Ui, metronome: &Metronome<P>) {
    const RADIUS: f32 = 9.0;
    const SPACING: f32 = 26.0;
    let beats = metronome.settings().signature.beats();
    let current = metronome.current_beat();
    let (rect, _) =
        ui.allocate_exact_size(vec2(SPACING * f32::from(beats), SPACING), Sense::hover());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    for beat in 0..beats {
        let center = rect.left_center() + vec2(SPACING * (f32::from(beat) + 0.5), 0.0);
        let lit = current == Some(beat);
        let color = match (lit, beat) {
            (true, 0) => visuals.warn_fg_color,
            (true, _) => visuals.selection.bg_fill,
            (false, _) => Color32::TRANSPARENT,
        };
        painter.circle(center, RADIUS, color, visuals.widgets.inactive.fg_stroke);
    }
    ui.label(match current {
        Some(beat) => format!("Beat {} of {beats}", beat + 1),
        None => "Stopped".to_owned(),
    });
}

fn transport<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>, shortcuts: &[Command]) {
    let label = if metronome.is_running() {
        "Stop"
    } else {
        "Start"
    };
    let button = Button::new(RichText::new(label).size(20.0)).min_size(vec2(120.0, 40.0));
    let (response, activated) = command_button(ui, button, Command::Toggle, shortcuts, true);
    response.on_hover_text("Space");
    if activated {
        metronome.toggle();
    }
}

/// What a button does, whether clicked or triggered by its shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Command {
    Nudge(i32),
    Tap,
    Toggle,
}

/// Whether the button of `command` currently shows its pressed look
/// because its shortcut was used.
fn has_pressed_look(ctx: &egui::Context, command: Command) -> bool {
    let now = ctx.input(|input| input.time);
    ctx.data(|data| data.get_temp::<f64>(pressed_look_id(command)))
        .is_some_and(|since| now - since < PRESSED_LOOK_SECONDS)
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use myguitar_core::metronome::Settings;
    use myguitar_core::metronome::testing::RecordingPlayer;

    use super::*;

    type TestMetronome = Metronome<RecordingPlayer>;

    fn harness() -> Harness<'static, TestMetronome> {
        let metronome = Metronome::new(Settings::default(), RecordingPlayer::default());
        Harness::builder()
            .with_step_dt(STEP_SECONDS)
            .build_ui_state(|ui, m: &mut TestMetronome| show(ui, m, None), metronome)
    }

    /// Simulated time per frame: a key press takes a few frames.
    const STEP_SECONDS: f32 = 0.01;

    /// Presses a shortcut and renders the frames that handle it.
    fn press(harness: &mut Harness<'_, TestMetronome>, modifiers: Modifiers, key: Key) {
        harness.key_press_modifiers(modifiers, key);
        harness.step();
    }

    #[test]
    fn a_shortcut_presses_its_button() {
        let cases = [
            (Modifiers::NONE, Key::ArrowUp, Command::Nudge(1)),
            (Modifiers::NONE, Key::ArrowRight, Command::Nudge(1)),
            (Modifiers::NONE, Key::ArrowDown, Command::Nudge(-1)),
            (Modifiers::NONE, Key::ArrowLeft, Command::Nudge(-1)),
            (Modifiers::SHIFT, Key::ArrowUp, Command::Nudge(5)),
            (Modifiers::SHIFT, Key::ArrowDown, Command::Nudge(-5)),
            (Modifiers::NONE, Key::T, Command::Tap),
            (Modifiers::NONE, Key::Space, Command::Toggle),
        ];
        for (modifiers, key, command) in cases {
            let mut harness = harness();
            press(&mut harness, modifiers, key);
            assert!(
                has_pressed_look(&harness.ctx, command),
                "{key:?} -> {command:?}"
            );
        }
    }

    #[test]
    fn only_the_shortcut_button_is_pressed() {
        let mut harness = harness();
        press(&mut harness, Modifiers::SHIFT, Key::ArrowUp);
        assert!(!has_pressed_look(&harness.ctx, Command::Nudge(1)));
        assert!(!has_pressed_look(&harness.ctx, Command::Toggle));
    }

    #[test]
    fn the_pressed_look_is_brief() {
        let mut harness = harness();
        press(&mut harness, Modifiers::NONE, Key::ArrowUp);
        assert!(has_pressed_look(&harness.ctx, Command::Nudge(1)));
        harness.run_steps((PRESSED_LOOK_SECONDS / f64::from(STEP_SECONDS)) as usize + 1);
        assert!(!has_pressed_look(&harness.ctx, Command::Nudge(1)));
    }

    #[test]
    fn a_disabled_button_ignores_its_shortcut() {
        let mut harness = harness();
        press(&mut harness, Modifiers::NONE, Key::Space);
        press(&mut harness, Modifiers::NONE, Key::T);
        assert!(!has_pressed_look(&harness.ctx, Command::Tap));
    }
}
