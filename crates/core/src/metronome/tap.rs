//! Tap tempo: deriving the tempo from the user's taps.

use std::time::{Duration, Instant};

use super::Tempo;

/// Mean interval of a tap series, each tap counting as a quarter note.
///
/// A tap deviating from the mean by more than [`TapTempo::TOLERANCE`] starts
/// a new series from that last interval. A pause longer than
/// [`TapTempo::SERIES_TIMEOUT`] starts a new, empty series.
#[derive(Debug, Clone, Default)]
pub struct TapTempo {
    last_tap: Option<Instant>,
    total: Duration,
    intervals: u32,
}

impl TapTempo {
    pub const SERIES_TIMEOUT: Duration = Duration::from_secs(3);
    pub const TOLERANCE: f64 = 0.2;

    pub fn new() -> Self {
        Self::default()
    }

    /// Records a tap and returns the series tempo once it holds
    /// at least two taps.
    pub fn tap(&mut self, at: Instant) -> Option<Tempo> {
        let last_tap = self.last_tap.replace(at)?;
        let interval = at.saturating_duration_since(last_tap);
        if interval.is_zero() {
            // The same tap reported twice: keep the series as it was.
            self.last_tap = Some(last_tap);
            return self.tempo();
        }
        if interval > Self::SERIES_TIMEOUT {
            self.clear_intervals();
            return None;
        }
        if self.deviates(interval) {
            self.clear_intervals();
        }
        self.total += interval;
        self.intervals += 1;
        self.tempo()
    }

    /// Ends the current series.
    pub fn reset(&mut self) {
        self.last_tap = None;
        self.clear_intervals();
    }

    fn clear_intervals(&mut self) {
        self.total = Duration::ZERO;
        self.intervals = 0;
    }

    fn mean_seconds(&self) -> Option<f64> {
        (self.intervals > 0).then(|| self.total.as_secs_f64() / f64::from(self.intervals))
    }

    fn deviates(&self, interval: Duration) -> bool {
        self.mean_seconds()
            .is_some_and(|mean| (interval.as_secs_f64() - mean).abs() > Self::TOLERANCE * mean)
    }

    fn tempo(&self) -> Option<Tempo> {
        self.mean_seconds().map(|mean| Tempo::clamped(60.0 / mean))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Taps at the given instants (in seconds) and returns the last result.
    fn taps(tap: &mut TapTempo, origin: Instant, seconds: &[f64]) -> Option<u16> {
        let mut result = None;
        for &s in seconds {
            result = tap.tap(origin + Duration::from_secs_f64(s)).map(Tempo::bpm);
        }
        result
    }

    #[test]
    fn a_single_tap_gives_no_tempo() {
        let mut tap = TapTempo::new();
        assert_eq!(tap.tap(Instant::now()), None);
    }

    #[test]
    fn two_taps_give_the_tempo_of_their_interval() {
        let mut tap = TapTempo::new();
        assert_eq!(taps(&mut tap, Instant::now(), &[0.0, 0.5]), Some(120));
    }

    #[test]
    fn the_tempo_is_the_mean_of_every_interval_of_the_series() {
        let mut tap = TapTempo::new();
        let t0 = Instant::now();
        assert_eq!(taps(&mut tap, t0, &[0.0, 0.5, 1.05]), Some(114));
        assert_eq!(taps(&mut tap, t0, &[1.5, 2.0, 2.5]), Some(120));
    }

    #[test]
    fn a_change_of_rhythm_starts_a_new_series_from_the_last_interval() {
        let mut tap = TapTempo::new();
        let t0 = Instant::now();
        assert_eq!(taps(&mut tap, t0, &[0.0, 0.6, 1.2]), Some(100));
        assert_eq!(taps(&mut tap, t0, &[1.6]), Some(150));
        assert_eq!(taps(&mut tap, t0, &[2.0]), Some(150));
    }

    #[test]
    fn a_deviation_within_tolerance_refines_the_series() {
        let mut tap = TapTempo::new();
        assert_eq!(taps(&mut tap, Instant::now(), &[0.0, 0.6, 1.3]), Some(92));
    }

    #[test]
    fn a_long_pause_starts_an_empty_series() {
        let mut tap = TapTempo::new();
        let t0 = Instant::now();
        assert_eq!(taps(&mut tap, t0, &[0.0, 0.5]), Some(120));
        assert_eq!(taps(&mut tap, t0, &[3.6]), None);
        assert_eq!(taps(&mut tap, t0, &[4.2]), Some(100));
    }

    #[test]
    fn reset_ends_the_series() {
        let mut tap = TapTempo::new();
        let t0 = Instant::now();
        taps(&mut tap, t0, &[0.0, 0.5]);
        tap.reset();
        assert_eq!(taps(&mut tap, t0, &[1.0]), None);
        assert_eq!(taps(&mut tap, t0, &[1.6]), Some(100));
    }

    #[test]
    fn tempo_is_clamped_to_its_bounds() {
        let mut tap = TapTempo::new();
        assert_eq!(taps(&mut tap, Instant::now(), &[0.0, 0.1]), Some(300));
        let mut tap = TapTempo::new();
        assert_eq!(taps(&mut tap, Instant::now(), &[0.0, 2.9]), Some(30));
    }

    #[test]
    fn a_duplicate_tap_at_the_same_instant_is_ignored() {
        let mut tap = TapTempo::new();
        assert_eq!(taps(&mut tap, Instant::now(), &[0.0, 0.0, 0.5]), Some(120));
    }
}
