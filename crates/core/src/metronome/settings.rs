//! Metronome settings, valid by construction.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A setting value outside its allowed range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum InvalidSetting {
    #[error("tempo {0} is outside 30–300")]
    Tempo(u16),
    #[error("beat count {0} is outside 1–16")]
    Beats(u8),
    #[error("beat unit {0} is invalid (expected 4 or 8)")]
    BeatUnit(u8),
    #[error("volume {0} is outside 0–100")]
    Volume(u8),
}

/// Playing speed, in quarter notes per minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Tempo(u16);

impl Tempo {
    pub const MIN: Self = Self(30);
    pub const MAX: Self = Self(300);

    pub fn new(bpm: u16) -> Result<Self, InvalidSetting> {
        if (Self::MIN.0..=Self::MAX.0).contains(&bpm) {
            Ok(Self(bpm))
        } else {
            Err(InvalidSetting::Tempo(bpm))
        }
    }

    /// Rounds `bpm` to the nearest integer and brings it within bounds.
    pub fn clamped(bpm: f64) -> Self {
        if bpm.is_nan() {
            return Self::MIN;
        }
        // In range after clamping, so the cast is exact.
        Self(
            bpm.round()
                .clamp(f64::from(Self::MIN.0), f64::from(Self::MAX.0)) as u16,
        )
    }

    pub fn bpm(self) -> u16 {
        self.0
    }

    /// Adds `delta` BPM, staying within bounds.
    #[must_use]
    pub fn offset(self, delta: i32) -> Self {
        let bpm = i32::from(self.0).saturating_add(delta);
        Self::clamped(f64::from(bpm))
    }
}

impl Default for Tempo {
    fn default() -> Self {
        Self(120)
    }
}

impl TryFrom<u16> for Tempo {
    type Error = InvalidSetting;
    fn try_from(bpm: u16) -> Result<Self, Self::Error> {
        Self::new(bpm)
    }
}

impl From<Tempo> for u16 {
    fn from(tempo: Tempo) -> Self {
        tempo.0
    }
}

/// A time signature's denominator: the note value of one beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum BeatUnit {
    #[default]
    Quarter,
    Eighth,
}

impl BeatUnit {
    pub const ALL: [Self; 2] = [Self::Quarter, Self::Eighth];

    /// The written denominator: 4 or 8.
    pub fn denominator(self) -> u8 {
        match self {
            Self::Quarter => 4,
            Self::Eighth => 8,
        }
    }

    /// How many beats of this unit fit in a quarter note.
    pub fn per_quarter(self) -> u8 {
        self.denominator() / 4
    }
}

impl TryFrom<u8> for BeatUnit {
    type Error = InvalidSetting;
    fn try_from(denominator: u8) -> Result<Self, Self::Error> {
        Self::ALL
            .into_iter()
            .find(|unit| unit.denominator() == denominator)
            .ok_or(InvalidSetting::BeatUnit(denominator))
    }
}

impl From<BeatUnit> for u8 {
    fn from(unit: BeatUnit) -> Self {
        unit.denominator()
    }
}

/// Time signature, such as 4/4 or 6/8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "SignatureRepr", into = "SignatureRepr")]
pub struct TimeSignature {
    beats: u8,
    unit: BeatUnit,
}

impl TimeSignature {
    pub const MAX_BEATS: u8 = 16;

    pub fn new(beats: u8, unit: BeatUnit) -> Result<Self, InvalidSetting> {
        if (1..=Self::MAX_BEATS).contains(&beats) {
            Ok(Self { beats, unit })
        } else {
            Err(InvalidSetting::Beats(beats))
        }
    }

    /// Beats per bar (the numerator).
    pub fn beats(self) -> u8 {
        self.beats
    }

    pub fn unit(self) -> BeatUnit {
        self.unit
    }

    /// Length of one beat at `tempo`, in seconds.
    pub fn beat_seconds(self, tempo: Tempo) -> f64 {
        60.0 / f64::from(tempo.bpm()) / f64::from(self.unit.per_quarter())
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            beats: 4,
            unit: BeatUnit::Quarter,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SignatureRepr {
    beats: u8,
    unit: u8,
}

impl TryFrom<SignatureRepr> for TimeSignature {
    type Error = InvalidSetting;
    fn try_from(repr: SignatureRepr) -> Result<Self, Self::Error> {
        Self::new(repr.beats, BeatUnit::try_from(repr.unit)?)
    }
}

impl From<TimeSignature> for SignatureRepr {
    fn from(signature: TimeSignature) -> Self {
        Self {
            beats: signature.beats,
            unit: signature.unit.into(),
        }
    }
}

/// Splitting of each beat into equal parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Subdivision {
    #[default]
    Off,
    Two,
    Three,
    Four,
}

impl Subdivision {
    pub const ALL: [Self; 4] = [Self::Off, Self::Two, Self::Three, Self::Four];

    /// Clicks per beat (1 without subdivision).
    pub fn parts(self) -> u8 {
        match self {
            Self::Off => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

/// Metronome volume, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Volume(u8);

impl Volume {
    pub const MAX: Self = Self(100);

    pub fn new(percent: u8) -> Result<Self, InvalidSetting> {
        if percent <= Self::MAX.0 {
            Ok(Self(percent))
        } else {
            Err(InvalidSetting::Volume(percent))
        }
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    /// Amplitude gain from 0 to 1. Quadratic, to follow loudness perception.
    pub fn gain(self) -> f32 {
        let linear = f32::from(self.0) / f32::from(Self::MAX.0);
        linear * linear
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self(50)
    }
}

impl TryFrom<u8> for Volume {
    type Error = InvalidSetting;
    fn try_from(percent: u8) -> Result<Self, Self::Error> {
        Self::new(percent)
    }
}

impl From<Volume> for u8 {
    fn from(volume: Volume) -> Self {
        volume.0
    }
}

/// All metronome settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tempo: Tempo,
    pub signature: TimeSignature,
    pub subdivision: Subdivision,
    pub volume: Volume,
}

impl Settings {
    /// Length of one beat, in seconds.
    pub fn beat_seconds(&self) -> f64 {
        self.signature.beat_seconds(self.tempo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_accepts_its_bounds_and_rejects_beyond() {
        assert_eq!(Tempo::new(30).map(Tempo::bpm), Ok(30));
        assert_eq!(Tempo::new(300).map(Tempo::bpm), Ok(300));
        assert_eq!(Tempo::new(29), Err(InvalidSetting::Tempo(29)));
        assert_eq!(Tempo::new(301), Err(InvalidSetting::Tempo(301)));
    }

    #[test]
    fn tempo_clamped_rounds_and_bounds() {
        assert_eq!(Tempo::clamped(99.5).bpm(), 100);
        assert_eq!(Tempo::clamped(99.4).bpm(), 99);
        assert_eq!(Tempo::clamped(12.0), Tempo::MIN);
        assert_eq!(Tempo::clamped(1e9), Tempo::MAX);
        assert_eq!(Tempo::clamped(f64::INFINITY), Tempo::MAX);
        assert_eq!(Tempo::clamped(f64::NEG_INFINITY), Tempo::MIN);
        assert_eq!(Tempo::clamped(f64::NAN), Tempo::MIN);
    }

    #[test]
    fn tempo_offset_saturates_at_bounds() {
        let tempo = Tempo::new(120).unwrap();
        assert_eq!(tempo.offset(5).bpm(), 125);
        assert_eq!(tempo.offset(-1).bpm(), 119);
        assert_eq!(tempo.offset(500), Tempo::MAX);
        assert_eq!(tempo.offset(-500), Tempo::MIN);
        assert_eq!(Tempo::MAX.offset(i32::MAX), Tempo::MAX);
        assert_eq!(Tempo::MIN.offset(i32::MIN), Tempo::MIN);
    }

    #[test]
    fn beat_unit_maps_to_denominator() {
        assert_eq!(BeatUnit::Quarter.denominator(), 4);
        assert_eq!(BeatUnit::Eighth.denominator(), 8);
        assert_eq!(BeatUnit::try_from(8), Ok(BeatUnit::Eighth));
        assert_eq!(BeatUnit::try_from(4), Ok(BeatUnit::Quarter));
        assert_eq!(BeatUnit::try_from(2), Err(InvalidSetting::BeatUnit(2)));
        assert_eq!(BeatUnit::Quarter.per_quarter(), 1);
        assert_eq!(BeatUnit::Eighth.per_quarter(), 2);
    }

    #[test]
    fn signature_beats_are_bounded() {
        assert!(TimeSignature::new(1, BeatUnit::Quarter).is_ok());
        assert!(TimeSignature::new(16, BeatUnit::Eighth).is_ok());
        assert_eq!(
            TimeSignature::new(0, BeatUnit::Quarter),
            Err(InvalidSetting::Beats(0))
        );
        assert_eq!(
            TimeSignature::new(17, BeatUnit::Quarter),
            Err(InvalidSetting::Beats(17))
        );
    }

    #[test]
    fn subdivision_parts() {
        let parts: Vec<u8> = Subdivision::ALL.iter().map(|s| s.parts()).collect();
        assert_eq!(parts, [1, 2, 3, 4]);
    }

    #[test]
    fn volume_is_bounded_and_gain_is_quadratic() {
        assert_eq!(Volume::new(101), Err(InvalidSetting::Volume(101)));
        assert_eq!(Volume::new(0).unwrap().gain(), 0.0);
        assert_eq!(Volume::MAX.gain(), 1.0);
        assert!((Volume::default().gain() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn defaults_match_first_launch() {
        let settings = Settings::default();
        assert_eq!(settings.tempo.bpm(), 120);
        assert_eq!(
            settings.signature,
            TimeSignature::new(4, BeatUnit::Quarter).unwrap()
        );
        assert_eq!(settings.subdivision, Subdivision::Off);
        assert_eq!(settings.volume.percent(), 50);
    }

    #[test]
    fn tempo_counts_quarter_notes_whatever_the_signature() {
        let mut settings = Settings {
            tempo: Tempo::new(60).unwrap(),
            ..Settings::default()
        };
        assert_eq!(settings.beat_seconds(), 1.0);
        settings.signature = TimeSignature::new(6, BeatUnit::Eighth).unwrap();
        assert_eq!(settings.beat_seconds(), 0.5);
    }

    #[test]
    fn settings_round_trip_through_json() {
        let settings = Settings {
            tempo: Tempo::new(87).unwrap(),
            signature: TimeSignature::new(7, BeatUnit::Eighth).unwrap(),
            subdivision: Subdivision::Three,
            volume: Volume::new(80).unwrap(),
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn invalid_stored_values_are_rejected() {
        for json in [
            r#"{"tempo":999}"#,
            r#"{"volume":200}"#,
            r#"{"signature":{"beats":0,"unit":4}}"#,
            r#"{"signature":{"beats":4,"unit":3}}"#,
            r#"{"subdivision":"Five"}"#,
        ] {
            assert!(serde_json::from_str::<Settings>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn missing_stored_fields_take_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"tempo":90}"#).unwrap();
        assert_eq!(settings.tempo.bpm(), 90);
        assert_eq!(settings.volume, Volume::default());
    }

    #[test]
    fn errors_explain_the_bounds() {
        assert_eq!(
            InvalidSetting::Tempo(5).to_string(),
            "tempo 5 is outside 30–300"
        );
    }
}
