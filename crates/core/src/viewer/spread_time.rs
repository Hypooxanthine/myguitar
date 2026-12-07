//! How long the Autoscroll takes to move by one Spread.

use serde::{Deserialize, Serialize};

/// The whole seconds, from [`SpreadTime::MIN`] to [`SpreadTime::MAX`],
/// the Autoscroll takes to move by one Spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct SpreadTime(u16);

/// A Spread time off the bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a spread time is from {} to {} seconds",
    SpreadTime::MIN,
    SpreadTime::MAX
)]
pub struct InvalidSpreadTime;

impl SpreadTime {
    pub const MIN: u16 = 1;
    pub const MAX: u16 = 600;

    pub fn new(seconds: u16) -> Result<Self, InvalidSpreadTime> {
        (Self::MIN..=Self::MAX)
            .contains(&seconds)
            .then_some(Self(seconds))
            .ok_or(InvalidSpreadTime)
    }

    pub fn seconds(self) -> u16 {
        self.0
    }
}

/// A Score never set takes a minute per Spread.
impl Default for SpreadTime {
    fn default() -> Self {
        Self(60)
    }
}

impl TryFrom<u16> for SpreadTime {
    type Error = InvalidSpreadTime;

    fn try_from(seconds: u16) -> Result<Self, InvalidSpreadTime> {
        Self::new(seconds)
    }
}

impl From<SpreadTime> for u16 {
    fn from(time: SpreadTime) -> Self {
        time.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_spread_time_is_from_1_to_600_seconds() {
        assert_eq!(SpreadTime::new(0), Err(InvalidSpreadTime));
        assert_eq!(SpreadTime::new(1).unwrap().seconds(), 1);
        assert_eq!(SpreadTime::new(600).unwrap().seconds(), 600);
        assert_eq!(SpreadTime::new(601), Err(InvalidSpreadTime));
    }

    #[test]
    fn a_score_never_set_takes_a_minute() {
        assert_eq!(SpreadTime::default().seconds(), 60);
    }

    #[test]
    fn it_reads_and_writes_as_seconds() {
        let time = SpreadTime::new(45).unwrap();
        assert_eq!(serde_json::to_value(time).unwrap(), json!(45));
        assert_eq!(
            serde_json::from_value::<SpreadTime>(json!(45)).unwrap(),
            time
        );
        for wrong in [json!(0), json!(601), json!(1.5), json!("45"), json!(-3)] {
            assert!(
                serde_json::from_value::<SpreadTime>(wrong.clone()).is_err(),
                "{wrong}"
            );
        }
    }
}
