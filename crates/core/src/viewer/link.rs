//! Links: areas of a page that lead to another place of the same Score.

use serde::Serialize;

use super::Page;

/// A Link of a Score: the area of its page that is followed, and where it
/// leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Link {
    /// The page it sits on.
    #[serde(serialize_with = "number")]
    pub page: Page,
    pub area: Area,
    pub to: Destination,
}

/// A rectangle of a page, as shares of its width and height from its top
/// left corner: within the page, and never empty.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Area {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

/// Never NaN: equality is reflexive.
impl Eq for Area {}

/// An area that covers nothing of its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a link covers part of its page")]
pub struct EmptyArea;

impl Area {
    /// The rectangle between these shares of the page, in any order, cut
    /// to the page.
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Result<Self, EmptyArea> {
        let [left, top, right, bottom] = [left, top, right, bottom].map(share);
        let area = Self {
            left: left.min(right),
            top: top.min(bottom),
            right: left.max(right),
            bottom: top.max(bottom),
        };
        if area.left < area.right && area.top < area.bottom {
            Ok(area)
        } else {
            Err(EmptyArea)
        }
    }

    pub fn left(self) -> f32 {
        self.left
    }

    pub fn top(self) -> f32 {
        self.top
    }

    pub fn right(self) -> f32 {
        self.right
    }

    pub fn bottom(self) -> f32 {
        self.bottom
    }
}

/// Where a Link leads: a page, and the point of it to show at the top left
/// of the Viewer, as shares of the page; a missing share keeps where the
/// Viewer is that way.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Destination {
    #[serde(serialize_with = "number")]
    pub page: Page,
    x: Option<f32>,
    y: Option<f32>,
}

/// Never NaN: equality is reflexive.
impl Eq for Destination {}

impl Destination {
    /// The point (`x`, `y`) of `page`, cut to the page.
    pub fn new(page: Page, x: Option<f32>, y: Option<f32>) -> Self {
        Self {
            page,
            x: x.map(share),
            y: y.map(share),
        }
    }

    pub fn x(self) -> Option<f32> {
        self.x
    }

    pub fn y(self) -> Option<f32> {
        self.y
    }
}

/// `value` within the page: from 0 to 1, NaN as 0.
fn share(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// A page as the UI reads it: its number.
fn number<S: serde::Serializer>(page: &Page, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u16(page.number())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_area_is_cut_to_its_page_and_put_in_order() {
        let area = Area::new(0.8, 1.5, -0.2, 0.25).unwrap();
        assert_eq!(
            (area.left(), area.top(), area.right(), area.bottom()),
            (0.0, 0.25, 0.8, 1.0)
        );
    }

    #[test]
    fn an_area_that_covers_nothing_is_refused() {
        for (left, top, right, bottom) in [
            (0.2, 0.2, 0.2, 0.5),
            (0.2, 0.3, 0.5, 0.3),
            (1.2, 0.2, 1.5, 0.5),
            (f32::NAN, 0.2, f32::NAN, 0.5),
        ] {
            assert_eq!(
                Area::new(left, top, right, bottom),
                Err(EmptyArea),
                "{left}, {top}, {right}, {bottom}"
            );
        }
    }

    #[test]
    fn a_destination_is_cut_to_its_page() {
        let page = Page::new(3).unwrap();
        let to = Destination::new(page, Some(-0.5), Some(1.01));
        assert_eq!((to.page, to.x(), to.y()), (page, Some(0.0), Some(1.0)));
        let to = Destination::new(page, None, Some(f32::NAN));
        assert_eq!((to.x(), to.y()), (None, Some(0.0)));
    }

    #[test]
    fn the_ui_reads_a_link_with_page_numbers_and_shares() {
        let link = Link {
            page: Page::new(2).unwrap(),
            area: Area::new(0.25, 0.5, 0.75, 0.625).unwrap(),
            to: Destination::new(Page::new(7).unwrap(), None, Some(0.125)),
        };
        assert_eq!(
            serde_json::to_value(link).unwrap(),
            json!({
                "page": 2,
                "area": { "left": 0.25, "top": 0.5, "right": 0.75, "bottom": 0.625 },
                "to": { "page": 7, "x": null, "y": 0.125 }
            })
        );
    }
}
