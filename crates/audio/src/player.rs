//! The [`Player`] implementation and its link to the audio thread.

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Sender};

use myguitar_core::metronome::{Player, Settings};

use crate::renderer::Renderer;

/// A request from the UI thread to the audio thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    Start(Settings),
    Stop,
    Update(Settings),
}

/// The beat being played, written by the audio thread and read by the UI.
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedBeat(Arc<AtomicU8>);

impl SharedBeat {
    // Stored as beat + 1, with 0 meaning "none". Beats never exceed 16.
    pub(crate) fn set(&self, beat: u8) {
        self.0.store(beat.saturating_add(1), Ordering::Relaxed);
    }

    pub(crate) fn clear(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> Option<u8> {
        self.0.load(Ordering::Relaxed).checked_sub(1)
    }
}

/// Plays the metronome on an audio output.
pub struct AudioPlayer {
    commands: Sender<Command>,
    beat: SharedBeat,
    /// The audio stream, kept open as long as the player lives.
    _output: Option<Box<dyn Any + Send>>,
}

impl AudioPlayer {
    /// Creates a player and the renderer it drives, for an output running
    /// at `sample_rate`.
    pub(crate) fn new(sample_rate: u32) -> (Self, Renderer) {
        let (commands, receiver) = mpsc::channel();
        let beat = SharedBeat::default();
        let renderer = Renderer::new(sample_rate, receiver, beat.clone());
        let player = Self {
            commands,
            beat,
            _output: None,
        };
        (player, renderer)
    }

    /// Keeps `output` alive for as long as the player.
    pub(crate) fn keep_alive(&mut self, output: impl Any + Send) {
        self._output = Some(Box::new(output));
    }

    fn send(&self, command: Command) {
        // Fails only if the audio thread is gone (device lost): the metronome
        // then stays silent, which the user notices; nothing else to do.
        let _ = self.commands.send(command);
    }
}

impl Player for AudioPlayer {
    fn start(&mut self, settings: &Settings) {
        self.send(Command::Start(*settings));
    }

    fn stop(&mut self) {
        self.send(Command::Stop);
    }

    fn update(&mut self, settings: &Settings) {
        self.send(Command::Update(*settings));
    }

    fn current_beat(&self) -> Option<u8> {
        self.beat.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_beat_round_trips_between_handles() {
        let beat = SharedBeat::default();
        let reader = beat.clone();
        assert_eq!(reader.get(), None);
        beat.set(0);
        assert_eq!(reader.get(), Some(0));
        beat.set(15);
        assert_eq!(reader.get(), Some(15));
        beat.clear();
        assert_eq!(reader.get(), None);
    }

    #[test]
    fn sending_after_the_audio_thread_is_gone_does_not_panic() {
        let (mut player, renderer) = AudioPlayer::new(48_000);
        drop(renderer);
        player.start(&Settings::default());
        player.update(&Settings::default());
        player.stop();
        assert_eq!(player.current_beat(), None);
    }

    #[test]
    fn keeps_the_output_alive() {
        let (mut player, _renderer) = AudioPlayer::new(48_000);
        let output = Arc::new(());
        player.keep_alive(Arc::clone(&output));
        assert_eq!(Arc::strong_count(&output), 2);
        drop(player);
        assert_eq!(Arc::strong_count(&output), 1);
    }
}
