//! The line of a Stroke: the points it runs through after its start.

use serde::{Deserialize, Serialize};

use crate::viewer::Place;

/// The points a Stroke runs through after its start, the Annotation's
/// place: none for a dot, at most [`Points::MAX`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Place>", into = "Vec<Place>")]
pub struct Points(Vec<Place>);

/// The Color of a Stroke, from the fixed palette of the Pen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Color {
    #[default]
    Blue,
    Red,
    Green,
    Orange,
    Purple,
    Black,
}

/// The Thickness of a Stroke.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Thickness {
    Fine,
    #[default]
    Medium,
    Thick,
}

/// A Stroke too long to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a stroke holds at most {} points", Points::MAX)]
pub struct InvalidStroke;

/// How far from the line drawn a point may be dropped, in shares of the
/// page: a twentieth of a percent, half a pixel on a page a thousand
/// pixels wide.
const TOLERANCE: f64 = 0.0005;

impl Points {
    pub const MAX: usize = 20_000;

    /// The points of a Stroke drawn from `start` through `drawn`, with
    /// those the line hardly bends at dropped. It draws the same line in
    /// far fewer points.
    pub fn drawn(start: Place, drawn: &[Place]) -> Result<Self, InvalidStroke> {
        if drawn.len() > Self::MAX {
            return Err(InvalidStroke);
        }
        let mut line = vec![start];
        for &point in drawn {
            if line.last() != Some(&point) {
                line.push(point);
            }
        }
        let kept = simplify(&line);
        Ok(Self(kept.into_iter().skip(1).collect()))
    }

    pub fn as_slice(&self) -> &[Place] {
        &self.0
    }
}

/// Ramer–Douglas–Peucker: keeps both ends, and between two kept points the
/// one farthest from the line joining them, if farther than the
/// tolerance, until none is. A stack rather than recursion: a long
/// stroke would go deep.
fn simplify(line: &[Place]) -> Vec<Place> {
    let Some(last) = line.len().checked_sub(1) else {
        return Vec::new();
    };
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    keep[last] = true;
    let mut spans = vec![(0, last)];
    while let Some((from, to)) = spans.pop() {
        let farthest = (from + 1..to)
            .map(|at| (at, distance(line[at], line[from], line[to])))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((at, away)) = farthest
            && away > TOLERANCE
        {
            keep[at] = true;
            spans.push((from, at));
            spans.push((at, to));
        }
    }
    line.iter()
        .zip(keep)
        .filter_map(|(&point, kept)| kept.then_some(point))
        .collect()
}

/// How far `point` is from the segment `from`–`to`.
fn distance(point: Place, from: Place, to: Place) -> f64 {
    let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
    let (px, py) = (point.x() - from.x(), point.y() - from.y());
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        ((px * dx + py * dy) / length).clamp(0.0, 1.0)
    };
    (px - along * dx).hypot(py - along * dy)
}

/// Saved points, refused when too many.
impl TryFrom<Vec<Place>> for Points {
    type Error = String;

    fn try_from(saved: Vec<Place>) -> Result<Self, String> {
        if saved.len() > Self::MAX {
            return Err(InvalidStroke.to_string());
        }
        Ok(Self(saved))
    }
}

impl From<Points> for Vec<Place> {
    fn from(points: Points) -> Self {
        points.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Place {
        Place::new(x, y).unwrap()
    }

    #[test]
    fn a_straight_line_keeps_its_ends_only() {
        let drawn: Vec<_> = (1..=10)
            .map(|step| at(0.1 * f64::from(step) / 2.0, 0.5))
            .collect();
        let points = Points::drawn(at(0.0, 0.5), &drawn).unwrap();
        assert_eq!(points.as_slice(), [at(0.5, 0.5)]);
    }

    #[test]
    fn a_bend_is_kept_and_a_tremor_dropped() {
        let drawn = [at(0.1, 0.1002), at(0.2, 0.2), at(0.3, 0.1), at(0.4, 0.0)];
        let points = Points::drawn(at(0.0, 0.0), &drawn).unwrap();
        assert_eq!(points.as_slice(), [at(0.2, 0.2), at(0.4, 0.0)]);
    }

    #[test]
    fn a_press_without_moving_is_a_dot() {
        let start = at(0.3, 0.3);
        assert_eq!(Points::drawn(start, &[]).unwrap(), Points::default());
        assert_eq!(
            Points::drawn(start, &[start, start]).unwrap(),
            Points::default()
        );
    }

    #[test]
    fn a_line_that_comes_back_keeps_its_far_end() {
        let points = Points::drawn(at(0.1, 0.1), &[at(0.5, 0.1), at(0.1, 0.1)]).unwrap();
        assert_eq!(points.as_slice(), [at(0.5, 0.1), at(0.1, 0.1)]);
    }

    #[test]
    fn a_stroke_holds_at_most_20000_points() {
        let start = at(0.0, 0.0);
        // Along a line: simplified at once, to its far end.
        let line = |count: usize| -> Vec<Place> {
            (1..=count)
                .map(|step| at(step as f64 / count as f64, 0.0))
                .collect()
        };
        assert_eq!(
            Points::drawn(start, &line(20_000)).unwrap().as_slice(),
            [at(1.0, 0.0)]
        );
        assert_eq!(Points::drawn(start, &line(20_001)), Err(InvalidStroke));
        assert_eq!(
            InvalidStroke.to_string(),
            "a stroke holds at most 20000 points"
        );
        // Saved points are kept as they are.
        assert_eq!(
            Points::try_from(line(20_000)).unwrap().as_slice().len(),
            20_000
        );
        assert!(Points::try_from(line(20_001)).is_err());
        assert_eq!(Vec::from(Points::try_from(line(2)).unwrap()), line(2));
    }
}
