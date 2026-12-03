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

/// Lets the application choose its player at run time, such as
/// `Box<dyn Player + Send>`, with or without an audio output.
impl<P: Player + ?Sized> Player for Box<P> {
    fn start(&mut self, settings: &Settings) {
        (**self).start(settings);
    }
    fn stop(&mut self) {
        (**self).stop();
    }
    fn update(&mut self, settings: &Settings) {
        (**self).update(settings);
    }
    fn current_beat(&self) -> Option<u8> {
        (**self).current_beat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metronome::testing::{PlayerCall, RecordingPlayer};

    #[test]
    fn a_boxed_player_forwards_every_call() {
        let mut player = Box::new(RecordingPlayer::default());
        player.set_beat(Some(1));
        let settings = Settings::default();
        Player::start(&mut player, &settings);
        Player::update(&mut player, &settings);
        Player::stop(&mut player);
        assert_eq!(Player::current_beat(&player), Some(1));
        assert_eq!(
            player.calls,
            [
                PlayerCall::Start(settings),
                PlayerCall::Update(settings),
                PlayerCall::Stop
            ]
        );
    }
}
