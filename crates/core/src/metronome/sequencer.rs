//! Sample-accurate click scheduling.

use super::{Settings, Subdivision, Tempo, TimeSignature};

/// What a click marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickKind {
    /// First beat of a bar.
    Accent,
    /// Any other beat.
    Beat,
    /// A subdivision inside a beat.
    Subdivision,
}

/// A click to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Click {
    pub kind: ClickKind,
    /// Index of the beat in its bar, from 0.
    pub beat: u8,
}

/// Places clicks on a sample clock, so timing never drifts.
///
/// Tick times are kept as fractional sample positions and rounded up only
/// when emitted. Setting changes are deferred: tempo and subdivision apply
/// from the next beat, the time signature from the next bar.
#[derive(Debug, Clone)]
pub struct Sequencer {
    sample_rate: f64,
    tempo: Tempo,
    signature: TimeSignature,
    subdivision: Subdivision,
    requested: Settings,
    beat: u8,
    part: u8,
    now: u64,
    next_tick: f64,
}

impl Sequencer {
    /// Starts on the first beat of a bar, at sample 0.
    ///
    /// # Panics
    /// If `sample_rate` is 0.
    pub fn new(sample_rate: u32, settings: &Settings) -> Self {
        assert!(sample_rate > 0, "sample rate must be positive");
        Self {
            sample_rate: f64::from(sample_rate),
            tempo: settings.tempo,
            signature: settings.signature,
            subdivision: settings.subdivision,
            requested: *settings,
            beat: 0,
            part: 0,
            now: 0,
            next_tick: 0.0,
        }
    }

    /// Requests new settings, applied at the next beat or bar.
    pub fn update(&mut self, settings: &Settings) {
        self.requested = *settings;
    }

    /// Advances the clock by `frames` samples, calling `on_click` with the
    /// offset in this block of each click that falls within it.
    pub fn advance(&mut self, frames: usize, mut on_click: impl FnMut(usize, Click)) {
        let end = self.now + frames as u64;
        loop {
            // Tick times are non-negative and far below 2^53, so the cast is exact.
            let tick = self.next_tick.ceil() as u64;
            if tick >= end {
                break;
            }
            self.apply_requested_settings();
            on_click((tick - self.now) as usize, self.click());
            self.next_tick += self.tick_samples();
            self.move_to_next_tick();
        }
        self.now = end;
    }

    fn apply_requested_settings(&mut self) {
        if self.part != 0 {
            return;
        }
        if self.beat == 0 {
            self.signature = self.requested.signature;
        }
        self.tempo = self.requested.tempo;
        self.subdivision = self.requested.subdivision;
    }

    fn click(&self) -> Click {
        let kind = match (self.beat, self.part) {
            (0, 0) => ClickKind::Accent,
            (_, 0) => ClickKind::Beat,
            _ => ClickKind::Subdivision,
        };
        Click {
            kind,
            beat: self.beat,
        }
    }

    fn tick_samples(&self) -> f64 {
        self.sample_rate * self.signature.beat_seconds(self.tempo)
            / f64::from(self.subdivision.parts())
    }

    fn move_to_next_tick(&mut self) {
        self.part += 1;
        if self.part >= self.subdivision.parts() {
            self.part = 0;
            self.beat = (self.beat + 1) % self.signature.beats();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metronome::BeatUnit;
    use ClickKind::{Accent, Beat, Subdivision as Sub};

    fn settings(bpm: u16, beats: u8, unit: BeatUnit, subdivision: Subdivision) -> Settings {
        Settings {
            tempo: Tempo::new(bpm).unwrap(),
            signature: TimeSignature::new(beats, unit).unwrap(),
            subdivision,
            ..Settings::default()
        }
    }

    /// Advances in blocks and returns each click with its absolute sample position.
    fn run(seq: &mut Sequencer, start: u64, frames: usize, block: usize) -> Vec<(u64, Click)> {
        let mut clicks = Vec::new();
        let mut done = 0;
        while done < frames {
            let len = block.min(frames - done);
            let base = start + done as u64;
            seq.advance(len, |offset, click| {
                clicks.push((base + offset as u64, click))
            });
            done += len;
        }
        clicks
    }

    fn kinds(clicks: &[(u64, Click)]) -> Vec<ClickKind> {
        clicks.iter().map(|(_, c)| c.kind).collect()
    }

    fn positions(clicks: &[(u64, Click)]) -> Vec<u64> {
        clicks.iter().map(|(p, _)| *p).collect()
    }

    #[test]
    fn plays_an_accent_then_beats_in_4_4() {
        let mut seq = Sequencer::new(
            48_000,
            &settings(120, 4, BeatUnit::Quarter, Subdivision::Off),
        );
        let clicks = run(&mut seq, 0, 96_001, 1024);
        assert_eq!(positions(&clicks), [0, 24_000, 48_000, 72_000, 96_000]);
        assert_eq!(kinds(&clicks), [Accent, Beat, Beat, Beat, Accent]);
        let beats: Vec<u8> = clicks.iter().map(|(_, c)| c.beat).collect();
        assert_eq!(beats, [0, 1, 2, 3, 0]);
    }

    #[test]
    fn counts_eighth_note_beats_in_6_8() {
        let mut seq = Sequencer::new(1000, &settings(60, 6, BeatUnit::Eighth, Subdivision::Off));
        let clicks = run(&mut seq, 0, 3001, 256);
        assert_eq!(positions(&clicks), [0, 500, 1000, 1500, 2000, 2500, 3000]);
        assert_eq!(
            kinds(&clicks),
            [Accent, Beat, Beat, Beat, Beat, Beat, Accent]
        );
    }

    #[test]
    fn splits_each_beat_into_subdivisions() {
        let mut seq = Sequencer::new(
            3000,
            &settings(60, 2, BeatUnit::Quarter, Subdivision::Three),
        );
        let clicks = run(&mut seq, 0, 6001, 100);
        assert_eq!(positions(&clicks), [0, 1000, 2000, 3000, 4000, 5000, 6000]);
        assert_eq!(kinds(&clicks), [Accent, Sub, Sub, Beat, Sub, Sub, Accent]);
    }

    #[test]
    fn block_size_does_not_change_timing() {
        let s = settings(97, 7, BeatUnit::Eighth, Subdivision::Four);
        let one_block = run(&mut Sequencer::new(44_100, &s), 0, 200_000, 200_000);
        let small_blocks = run(&mut Sequencer::new(44_100, &s), 0, 200_000, 441);
        assert_eq!(one_block, small_blocks);
    }

    #[test]
    fn timing_does_not_drift_over_a_long_session() {
        // 97 BPM at 44.1 kHz: a beat lasts 27 278.35... samples, never a whole number.
        let mut seq = Sequencer::new(
            44_100,
            &settings(97, 4, BeatUnit::Quarter, Subdivision::Off),
        );
        let beat = 44_100.0 * 60.0 / 97.0;
        let clicks = run(&mut seq, 0, (beat * 1000.0) as usize + 1, 512);
        assert_eq!(clicks.len(), 1000);
        let last = clicks.last().unwrap().0 as f64;
        assert!((last - beat * 999.0).abs() <= 1.0, "last click at {last}");
    }

    #[test]
    fn tempo_change_applies_from_the_next_beat() {
        let mut seq = Sequencer::new(1000, &settings(60, 4, BeatUnit::Quarter, Subdivision::Two));
        let first = run(&mut seq, 0, 600, 600);
        seq.update(&settings(120, 4, BeatUnit::Quarter, Subdivision::Two));
        let rest = run(&mut seq, 600, 1800, 600);
        assert_eq!(positions(&first), [0, 500]);
        assert_eq!(positions(&rest), [1000, 1250, 1500, 1750, 2000, 2250]);
    }

    #[test]
    fn subdivision_change_applies_from_the_next_beat() {
        let mut seq = Sequencer::new(1000, &settings(60, 4, BeatUnit::Quarter, Subdivision::Two));
        run(&mut seq, 0, 100, 100);
        seq.update(&settings(60, 4, BeatUnit::Quarter, Subdivision::Off));
        let clicks = run(&mut seq, 100, 2000, 100);
        assert_eq!(positions(&clicks), [500, 1000, 2000]);
        assert_eq!(kinds(&clicks), [Sub, Beat, Beat]);
    }

    #[test]
    fn signature_change_applies_from_the_next_bar() {
        let mut seq = Sequencer::new(1000, &settings(60, 4, BeatUnit::Quarter, Subdivision::Off));
        run(&mut seq, 0, 1500, 500);
        seq.update(&settings(60, 3, BeatUnit::Quarter, Subdivision::Off));
        let clicks = run(&mut seq, 1500, 6000, 500);
        assert_eq!(kinds(&clicks), [Beat, Beat, Accent, Beat, Beat, Accent]);
    }

    #[test]
    fn new_beat_unit_waits_for_the_next_bar() {
        let mut seq = Sequencer::new(1000, &settings(60, 2, BeatUnit::Quarter, Subdivision::Off));
        run(&mut seq, 0, 500, 500);
        seq.update(&settings(60, 2, BeatUnit::Eighth, Subdivision::Off));
        let clicks = run(&mut seq, 500, 2501, 500);
        assert_eq!(positions(&clicks), [1000, 2000, 2500, 3000]);
    }

    #[test]
    fn volume_change_does_not_affect_timing() {
        let s = settings(120, 4, BeatUnit::Quarter, Subdivision::Off);
        let mut seq = Sequencer::new(48_000, &s);
        run(&mut seq, 0, 1000, 1000);
        seq.update(&Settings {
            volume: crate::metronome::Volume::MAX,
            ..s
        });
        assert_eq!(positions(&run(&mut seq, 1000, 23_001, 1000)), [24_000]);
    }

    #[test]
    #[should_panic(expected = "sample rate")]
    fn rejects_a_zero_sample_rate() {
        Sequencer::new(0, &Settings::default());
    }
}
