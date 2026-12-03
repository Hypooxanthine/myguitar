//! The metronome's use cases: what the user can do, and when.

use std::time::Instant;

use super::{Player, Settings, Subdivision, TapTempo, Tempo, TimeSignature, Volume};

/// The metronome, driving a [`Player`].
///
/// Holds the rules the UI must not know: tap tempo only while stopped,
/// and a tap series ends when playback starts or the tempo is set otherwise.
#[derive(Debug)]
pub struct Metronome<P> {
    settings: Settings,
    player: P,
    running: bool,
    tap: TapTempo,
}

impl<P: Player> Metronome<P> {
    pub fn new(settings: Settings, player: P) -> Self {
        Self {
            settings,
            player,
            running: false,
            tap: TapTempo::new(),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn player(&self) -> &P {
        &self.player
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn start(&mut self) {
        if self.running {
            return;
        }
        self.tap.reset();
        self.player.start(&self.settings);
        self.running = true;
    }

    pub fn stop(&mut self) {
        if !self.running {
            return;
        }
        self.player.stop();
        self.running = false;
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.stop();
        } else {
            self.start();
        }
    }

    /// Sets the tempo and ends the tap series.
    pub fn set_tempo(&mut self, tempo: Tempo) {
        self.tap.reset();
        self.change(|s| s.tempo = tempo);
    }

    /// Adds `delta` BPM, staying within bounds.
    pub fn change_tempo(&mut self, delta: i32) {
        self.set_tempo(self.settings.tempo.offset(delta));
    }

    pub fn set_signature(&mut self, signature: TimeSignature) {
        self.change(|s| s.signature = signature);
    }

    pub fn set_subdivision(&mut self, subdivision: Subdivision) {
        self.change(|s| s.subdivision = subdivision);
    }

    pub fn set_volume(&mut self, volume: Volume) {
        self.change(|s| s.volume = volume);
    }

    pub fn can_tap(&self) -> bool {
        !self.running
    }

    /// Records a tap at `at`. Returns `false` if tapping is not allowed now.
    pub fn tap(&mut self, at: Instant) -> bool {
        if !self.can_tap() {
            return false;
        }
        if let Some(tempo) = self.tap.tap(at) {
            self.settings.tempo = tempo;
        }
        true
    }

    /// Index of the beat being played, from 0, while running.
    pub fn current_beat(&self) -> Option<u8> {
        if self.running {
            self.player.current_beat()
        } else {
            None
        }
    }

    /// Applies a settings change, passing it on to a running playback.
    fn change(&mut self, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.settings);
        if self.running {
            self.player.update(&self.settings);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::metronome::testing::{PlayerCall, RecordingPlayer};
    use crate::metronome::{BeatUnit, NullPlayer};

    fn metronome() -> Metronome<RecordingPlayer> {
        Metronome::new(Settings::default(), RecordingPlayer::default())
    }

    fn bpm(m: &Metronome<RecordingPlayer>) -> u16 {
        m.settings().tempo.bpm()
    }

    #[test]
    fn starts_stopped_with_the_given_settings() {
        let m = metronome();
        assert!(!m.is_running());
        assert_eq!(*m.settings(), Settings::default());
        assert!(m.player().calls.is_empty());
    }

    #[test]
    fn start_and_stop_drive_the_player_once() {
        let mut m = metronome();
        m.start();
        m.start();
        assert!(m.is_running());
        m.stop();
        m.stop();
        assert!(!m.is_running());
        assert_eq!(
            m.player().calls,
            [PlayerCall::Start(Settings::default()), PlayerCall::Stop]
        );
    }

    #[test]
    fn toggle_alternates() {
        let mut m = metronome();
        m.toggle();
        assert!(m.is_running());
        m.toggle();
        assert!(!m.is_running());
    }

    #[test]
    fn changes_while_stopped_do_not_reach_the_player() {
        let mut m = metronome();
        m.set_tempo(Tempo::new(90).unwrap());
        m.set_volume(Volume::MAX);
        assert_eq!(bpm(&m), 90);
        assert_eq!(m.settings().volume, Volume::MAX);
        assert!(m.player().calls.is_empty());
    }

    #[test]
    fn changes_while_running_update_the_player() {
        let mut m = metronome();
        m.start();
        let signature = TimeSignature::new(6, BeatUnit::Eighth).unwrap();
        m.set_signature(signature);
        m.set_subdivision(Subdivision::Three);
        m.change_tempo(5);
        let last = *m.settings();
        assert_eq!(last.signature, signature);
        assert_eq!(last.subdivision, Subdivision::Three);
        assert_eq!(last.tempo.bpm(), 125);
        assert_eq!(m.player().calls.len(), 4);
        assert_eq!(m.player().calls[3], PlayerCall::Update(last));
    }

    #[test]
    fn change_tempo_saturates() {
        let mut m = metronome();
        m.change_tempo(-1000);
        assert_eq!(m.settings().tempo, Tempo::MIN);
    }

    #[test]
    fn tapping_twice_sets_the_tempo_without_sound() {
        let mut m = metronome();
        let t0 = Instant::now();
        assert!(m.can_tap());
        assert!(m.tap(t0));
        assert_eq!(bpm(&m), 120);
        assert!(m.tap(t0 + Duration::from_millis(600)));
        assert_eq!(bpm(&m), 100);
        assert!(m.player().calls.is_empty());
    }

    #[test]
    fn tapping_is_refused_while_running() {
        let mut m = metronome();
        m.start();
        let t0 = Instant::now();
        assert!(!m.can_tap());
        assert!(!m.tap(t0));
        assert!(!m.tap(t0 + Duration::from_millis(600)));
        assert_eq!(bpm(&m), 120);
    }

    #[test]
    fn starting_ends_the_tap_series() {
        let mut m = metronome();
        let t0 = Instant::now();
        m.tap(t0);
        m.start();
        m.stop();
        m.tap(t0 + Duration::from_millis(600));
        assert_eq!(bpm(&m), 120);
    }

    #[test]
    fn setting_the_tempo_ends_the_tap_series() {
        let mut m = metronome();
        let t0 = Instant::now();
        m.tap(t0);
        m.set_tempo(Tempo::new(80).unwrap());
        m.tap(t0 + Duration::from_millis(600));
        assert_eq!(bpm(&m), 80);
    }

    #[test]
    fn current_beat_is_shown_only_while_running() {
        let mut m = metronome();
        m.player().set_beat(Some(2));
        assert_eq!(m.current_beat(), None);
        m.start();
        assert_eq!(m.current_beat(), Some(2));
    }

    #[test]
    fn works_without_audio_output() {
        let mut m = Metronome::new(Settings::default(), NullPlayer);
        m.start();
        m.set_volume(Volume::MAX);
        assert_eq!(m.current_beat(), None);
        m.stop();
        assert!(!m.is_running());
    }
}
