//! Click synthesis: a short sine burst with a fast exponential decay.

use std::f32::consts::TAU;

use myguitar_core::metronome::ClickKind;

/// Click length. Shorter than the fastest tick (300 BPM, eighth-note beats,
/// four subdivisions: 25 ms), so a click never overlaps the next one.
const LENGTH_SECONDS: f32 = 0.020;
/// Envelope time constant.
const DECAY_SECONDS: f32 = 0.004;

/// Pitch and loudness of each kind of click.
fn timbre(kind: ClickKind) -> (f32, f32) {
    match kind {
        ClickKind::Accent => (1_600.0, 1.0),
        ClickKind::Beat => (1_000.0, 0.8),
        ClickKind::Subdivision => (800.0, 0.45),
    }
}

/// Plays one click at a time; a new click replaces the current one.
#[derive(Debug, Clone)]
pub(crate) struct ClickVoice {
    sample_rate: f32,
    length: u32,
    frequency: f32,
    amplitude: f32,
    position: u32,
}

impl ClickVoice {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate as f32;
        let length = (sample_rate * LENGTH_SECONDS).round() as u32;
        Self {
            sample_rate,
            length,
            frequency: 0.0,
            amplitude: 0.0,
            // Starts finished: silent until triggered.
            position: length,
        }
    }

    pub(crate) fn trigger(&mut self, kind: ClickKind) {
        (self.frequency, self.amplitude) = timbre(kind);
        self.position = 0;
    }

    pub(crate) fn next_sample(&mut self) -> f32 {
        if self.position >= self.length {
            return 0.0;
        }
        let t = self.position as f32 / self.sample_rate;
        self.position += 1;
        self.amplitude * (-t / DECAY_SECONDS).exp() * (TAU * self.frequency * t).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(voice: &mut ClickVoice, frames: usize) -> Vec<f32> {
        (0..frames).map(|_| voice.next_sample()).collect()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    #[test]
    fn is_silent_until_triggered() {
        let mut voice = ClickVoice::new(48_000);
        assert_eq!(peak(&render(&mut voice, 1000)), 0.0);
    }

    #[test]
    fn a_click_lasts_20_ms_then_stops() {
        let mut voice = ClickVoice::new(48_000);
        voice.trigger(ClickKind::Beat);
        let samples = render(&mut voice, 2000);
        assert!(peak(&samples[..960]) > 0.1);
        assert_eq!(peak(&samples[960..]), 0.0);
    }

    #[test]
    fn accents_are_louder_than_beats_and_beats_than_subdivisions() {
        let peak_of = |kind| {
            let mut voice = ClickVoice::new(48_000);
            voice.trigger(kind);
            peak(&render(&mut voice, 960))
        };
        let (accent, beat, sub) = (
            peak_of(ClickKind::Accent),
            peak_of(ClickKind::Beat),
            peak_of(ClickKind::Subdivision),
        );
        assert!(accent > beat && beat > sub, "{accent} {beat} {sub}");
        assert!(accent <= 1.0);
    }

    #[test]
    fn a_new_click_restarts_the_sound() {
        let mut voice = ClickVoice::new(48_000);
        voice.trigger(ClickKind::Beat);
        let first = render(&mut voice, 100);
        voice.trigger(ClickKind::Beat);
        assert_eq!(render(&mut voice, 100), first);
    }
}
