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
const SHORTCUTS_HELP: &str = "Space: start/stop · Arrows: ±1 BPM · Shift + arrows: ±5 BPM · T: tap";

pub(crate) fn show<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    // Before any widget, so a focused button cannot also react to Space.
    handle_shortcuts(ui.ctx(), metronome);

    ui.heading("Metronome");
    tempo_controls(ui, metronome);
    ui.separator();
    time_signature_controls(ui, metronome);
    subdivision_controls(ui, metronome);
    volume_control(ui, metronome);
    ui.separator();
    beat_indicator(ui, metronome);
    transport(ui, metronome);
    ui.small(SHORTCUTS_HELP);

    if metronome.is_running() {
        ui.ctx().request_repaint_after(REFRESH);
    }
}

fn handle_shortcuts<P: Player>(ctx: &egui::Context, metronome: &mut Metronome<P>) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    let (toggle, tap, delta) = ctx.input_mut(|input| {
        let mut delta = 0;
        for (key, sign) in [
            (Key::ArrowUp, 1),
            (Key::ArrowRight, 1),
            (Key::ArrowDown, -1),
            (Key::ArrowLeft, -1),
        ] {
            // Shift first: the plain shortcut would also match with Shift held.
            if input.consume_key(Modifiers::SHIFT, key) {
                delta += 5 * sign;
            }
            if input.consume_key(Modifiers::NONE, key) {
                delta += sign;
            }
        }
        let toggle = input.consume_key(Modifiers::NONE, Key::Space);
        let tap = input.consume_key(Modifiers::NONE, Key::T);
        (toggle, tap, delta)
    });
    if delta != 0 {
        metronome.change_tempo(delta);
    }
    if tap {
        metronome.tap(Instant::now());
    }
    if toggle {
        metronome.toggle();
    }
}

fn tempo_controls<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    let tempo = metronome.settings().tempo;
    ui.label(
        RichText::new(format!("{} BPM", tempo.bpm()))
            .size(40.0)
            .strong(),
    );
    ui.horizontal(|ui| {
        for delta in [-5, -1, 1, 5] {
            if ui.button(format!("{delta:+}")).clicked() {
                metronome.change_tempo(delta);
            }
        }
        let tap = ui
            .add_enabled(metronome.can_tap(), Button::new("Tap"))
            .on_hover_text("Tap the tempo (T)")
            .on_disabled_hover_text("Stop the metronome to tap the tempo");
        if tap.clicked() {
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

fn transport<P: Player>(ui: &mut Ui, metronome: &mut Metronome<P>) {
    let label = if metronome.is_running() {
        "Stop"
    } else {
        "Start"
    };
    let button = Button::new(RichText::new(label).size(20.0)).min_size(vec2(120.0, 40.0));
    if ui.add(button).on_hover_text("Space").clicked() {
        metronome.toggle();
    }
}
