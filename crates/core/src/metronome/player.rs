//! The port through which the metronome makes sound.

use super::Settings;

/// Plays the metronome. Implemented by the audio layer.
pub trait Player {
    /// Starts playing from the first beat of a bar.
    fn start(&mut self, settings: &Settings);
    fn stop(&mut self);
    /// Passes new settings to a running playback.
    fn update(&mut self, settings: &Settings);
    /// Index of the beat being played, from 0, if any.
    fn current_beat(&self) -> Option<u8>;
}

/// A player that makes no sound, used when no audio output is available.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullPlayer;

impl Player for NullPlayer {
    fn start(&mut self, _: &Settings) {}
    fn stop(&mut self) {}
    fn update(&mut self, _: &Settings) {}
    fn current_beat(&self) -> Option<u8> {
        None
    }
}
