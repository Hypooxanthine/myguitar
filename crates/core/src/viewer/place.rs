//! Where on its page the Viewer was looking, to come back there.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The point of a page at the centre of the Viewer, as shares of the
/// page's width and height, from its top left corner. Shares keep the
/// point whatever the size the page is shown at.
///
/// Kept in ten-thousandths, far finer than a pixel, so that places can be
/// compared exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place {
    x: u16,
    y: u16,
}

/// A share outside the page, or not a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a place is a share of the page, from 0 to 1 each way")]
pub struct InvalidPlace;

/// The ten-thousandths in a whole page.
const WHOLE: f64 = 10_000.0;

impl Place {
    pub fn new(x: f64, y: f64) -> Result<Self, InvalidPlace> {
        let share = |value: f64| {
            if (0.0..=1.0).contains(&value) {
                Ok((value * WHOLE).round() as u16)
            } else {
                Err(InvalidPlace)
            }
        };
        Ok(Self {
            x: share(x)?,
            y: share(y)?,
        })
    }

    /// The share of the page's width left of the place.
    pub fn x(self) -> f64 {
        f64::from(self.x) / WHOLE
    }

    /// The share of the page's height above the place.
    pub fn y(self) -> f64 {
        f64::from(self.y) / WHOLE
    }
}

/// `{"x": 0.5, "y": 0.25}`, in shares of the page.
#[derive(Serialize, Deserialize)]
struct Shares {
    x: f64,
    y: f64,
}

impl Serialize for Place {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Shares {
            x: self.x(),
            y: self.y(),
        }
        .serialize(serializer)
    }
}

/// Refuses a place outside the page.
impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Shares { x, y } = Shares::deserialize(deserializer)?;
        Self::new(x, y).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_place_lies_within_its_page() {
        for (x, y) in [
            (-0.1, 0.5),
            (0.5, 1.01),
            (f64::NAN, 0.5),
            (0.5, f64::INFINITY),
        ] {
            assert_eq!(Place::new(x, y), Err(InvalidPlace), "{x}, {y}");
        }
        let place = Place::new(0.25, 1.0).unwrap();
        assert_eq!((place.x(), place.y()), (0.25, 1.0));
    }

    #[test]
    fn places_closer_than_a_ten_thousandth_are_the_same() {
        assert_eq!(Place::new(0.5, 0.5), Place::new(0.500_01, 0.499_99));
    }

    #[test]
    fn a_place_reads_and_writes_as_shares() {
        let place: Place = serde_json::from_value(json!({ "x": 0.5, "y": 0.75 })).unwrap();
        assert_eq!(place, Place::new(0.5, 0.75).unwrap());
        assert_eq!(
            serde_json::to_value(place).unwrap(),
            json!({ "x": 0.5, "y": 0.75 })
        );
        for value in [json!({ "x": 2, "y": 0 }), json!({ "x": 0.5 }), json!("top")] {
            assert!(
                serde_json::from_value::<Place>(value.clone()).is_err(),
                "{value}"
            );
        }
    }
}
