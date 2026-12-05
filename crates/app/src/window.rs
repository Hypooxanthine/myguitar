//! Remembers the main window between runs: where it was and how big while
//! windowed, and whether it was maximized. Never full screen, never
//! minimized: myguitar always starts as a visible window.
//!
//! All values are physical pixels, as the window system gives them.

use std::fs;
use std::path::Path;

use myguitar_core::saved::{self, Step, VERSION_KEY};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The migrations of `window.json`, from version 1 (ADR 0009).
const STEPS: &[Step<'static>] = &[];

/// A rectangle on the desktop: top-left corner and size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// What the window looks like at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub frame: Frame,
    pub maximized: bool,
    pub minimized: bool,
    pub fullscreen: bool,
}

/// How the window is reopened: its windowed frame, maximized or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub frame: Frame,
    pub maximized: bool,
}

/// How much of the window must lie on a screen for it to be reachable: a
/// strip of its top edge, where the title bar is.
const MIN_VISIBLE_WIDTH: i64 = 100;
const MIN_VISIBLE_HEIGHT: i64 = 30;

/// What the window system reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Moved,
    Resized,
}

/// Follows the window to know its placement at any time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tracker {
    placement: Option<Placement>,
    /// The placement before the last move: maximizing moves the window
    /// before it tells it is maximized, and that move must not count.
    before_move: Option<Placement>,
}

impl Tracker {
    pub fn new(placement: Option<Placement>) -> Self {
        Self {
            placement,
            before_move: None,
        }
    }

    /// How to reopen the window; `None` while it was never seen.
    pub fn placement(&self) -> Option<Placement> {
        self.placement
    }

    /// Takes in a `change` after which the window is `seen`. Full screen
    /// and minimized are passing states: they change nothing. A maximized
    /// window keeps the frame it had before, to restore when it is
    /// unmaximized.
    pub fn observe(&mut self, change: Change, seen: Seen) {
        if seen.fullscreen || seen.minimized {
            return;
        }
        let last = self.placement;
        let windowed = |frame| {
            Some(Placement {
                frame,
                maximized: false,
            })
        };
        self.placement = match (seen.maximized, change) {
            (true, _) => {
                let before = match change {
                    Change::Resized => self.before_move.take().or(last),
                    Change::Moved => last,
                };
                // Never seen windowed: the maximized frame is all there is.
                let frame = before.map_or(seen.frame, |before| before.frame);
                Some(Placement {
                    frame,
                    maximized: true,
                })
            }
            // Only the position: the size may already be the next one.
            (false, Change::Moved) => {
                self.before_move = last;
                let size = last.map_or(seen.frame, |last| last.frame);
                windowed(Frame {
                    x: seen.frame.x,
                    y: seen.frame.y,
                    ..size
                })
            }
            (false, Change::Resized) => {
                self.before_move = None;
                windowed(seen.frame)
            }
        };
    }
}

impl Placement {
    /// Whether the top edge of the window lies on one of `screens`, enough
    /// to grab it. A screen unplugged since leaves it out of reach.
    pub fn is_reachable(&self, screens: &[Frame]) -> bool {
        let top = Frame {
            height: self.frame.height.min(MIN_VISIBLE_HEIGHT as u32),
            ..self.frame
        };
        screens.iter().any(|screen| {
            let (width, height) = overlap(&top, screen);
            width >= MIN_VISIBLE_WIDTH.min(i64::from(top.width))
                && height >= MIN_VISIBLE_HEIGHT.min(i64::from(top.height))
        })
    }

    /// Reads the file at `path`; `None` if it is missing, unreadable or of
    /// a newer version.
    pub fn load(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        let value = saved::upgrade(serde_json::from_str(&text).ok()?, STEPS).ok()?;
        let placement: Self = serde_json::from_value(value).ok()?;
        (placement.frame.width > 0 && placement.frame.height > 0).then_some(placement)
    }

    /// Writes the file at `path`, safely: see [`crate::storage::write_safely`].
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut value = serde_json::to_value(self).map_err(std::io::Error::other)?;
        if let Value::Object(fields) = &mut value {
            fields.insert(VERSION_KEY.to_owned(), saved::current(STEPS).into());
        }
        crate::storage::write_safely(path, &value.to_string())
    }
}

/// The width and height shared by two frames, 0 when apart.
fn overlap(a: &Frame, b: &Frame) -> (i64, i64) {
    let span = |start_a: i32, len_a: u32, start_b: i32, len_b: u32| {
        let start = i64::from(start_a).max(i64::from(start_b));
        let end =
            (i64::from(start_a) + i64::from(len_a)).min(i64::from(start_b) + i64::from(len_b));
        (end - start).max(0)
    };
    (
        span(a.x, a.width, b.x, b.width),
        span(a.y, a.height, b.y, b.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWED: Frame = Frame {
        x: 100,
        y: 80,
        width: 1200,
        height: 800,
    };
    const SCREEN: Frame = Frame {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn seen(frame: Frame) -> Seen {
        Seen {
            frame,
            maximized: false,
            minimized: false,
            fullscreen: false,
        }
    }

    fn windowed() -> Option<Placement> {
        Some(Placement {
            frame: WINDOWED,
            maximized: false,
        })
    }

    fn maximized(frame: Frame) -> Seen {
        Seen {
            maximized: true,
            ..seen(frame)
        }
    }

    const MAXIMIZED_FRAME: Frame = Frame {
        x: -9,
        y: -9,
        width: 1938,
        height: 1047,
    };

    #[test]
    fn a_window_never_seen_has_no_placement() {
        assert_eq!(Tracker::default().placement(), None);
    }

    #[test]
    fn a_resized_window_is_kept_as_it_is_seen() {
        let mut tracker = Tracker::default();
        tracker.observe(Change::Resized, seen(WINDOWED));
        assert_eq!(tracker.placement(), windowed());
    }

    #[test]
    fn a_moved_window_keeps_its_size() {
        let mut tracker = Tracker::new(windowed());
        tracker.observe(
            Change::Moved,
            seen(Frame {
                x: 300,
                y: 10,
                ..SCREEN
            }),
        );
        assert_eq!(
            tracker.placement(),
            Some(Placement {
                frame: Frame {
                    x: 300,
                    y: 10,
                    ..WINDOWED
                },
                maximized: false
            })
        );
    }

    #[test]
    fn a_window_first_seen_moved_takes_its_whole_frame() {
        let mut tracker = Tracker::default();
        tracker.observe(Change::Moved, seen(WINDOWED));
        assert_eq!(tracker.placement(), windowed());
    }

    #[test]
    fn maximizing_keeps_the_windowed_frame_despite_its_move() {
        let mut tracker = Tracker::new(windowed());
        // The window system moves first, telling maximized only on resize.
        tracker.observe(Change::Moved, seen(MAXIMIZED_FRAME));
        tracker.observe(Change::Resized, maximized(MAXIMIZED_FRAME));
        assert_eq!(
            tracker.placement(),
            Some(Placement {
                frame: WINDOWED,
                maximized: true
            })
        );
    }

    #[test]
    fn a_maximized_window_moved_keeps_its_windowed_frame() {
        let mut tracker = Tracker::new(windowed());
        tracker.observe(Change::Resized, maximized(MAXIMIZED_FRAME));
        tracker.observe(Change::Moved, maximized(MAXIMIZED_FRAME));
        assert_eq!(
            tracker.placement(),
            Some(Placement {
                frame: WINDOWED,
                maximized: true
            })
        );
    }

    #[test]
    fn unmaximizing_takes_the_windowed_frame_again() {
        let mut tracker = Tracker::new(Some(Placement {
            frame: WINDOWED,
            maximized: true,
        }));
        tracker.observe(Change::Moved, maximized(WINDOWED));
        tracker.observe(Change::Resized, seen(WINDOWED));
        assert_eq!(tracker.placement(), windowed());
    }

    #[test]
    fn a_resize_forgets_the_move_before_it() {
        let mut tracker = Tracker::new(windowed());
        tracker.observe(Change::Moved, seen(Frame { x: 300, ..WINDOWED }));
        let bigger = Frame {
            width: 1400,
            x: 300,
            ..WINDOWED
        };
        tracker.observe(Change::Resized, seen(bigger));
        tracker.observe(Change::Resized, maximized(MAXIMIZED_FRAME));
        assert_eq!(
            tracker.placement(),
            Some(Placement {
                frame: bigger,
                maximized: true
            })
        );
    }

    #[test]
    fn a_window_first_seen_maximized_keeps_that_frame() {
        let mut tracker = Tracker::default();
        tracker.observe(Change::Resized, maximized(SCREEN));
        assert_eq!(
            tracker.placement(),
            Some(Placement {
                frame: SCREEN,
                maximized: true
            })
        );
    }

    #[test]
    fn full_screen_changes_nothing() {
        let full = Seen {
            fullscreen: true,
            ..seen(SCREEN)
        };
        let mut tracker = Tracker::new(windowed());
        tracker.observe(Change::Moved, full);
        tracker.observe(Change::Resized, full);
        assert_eq!(tracker.placement(), windowed());
        let mut never_seen = Tracker::default();
        never_seen.observe(Change::Resized, full);
        assert_eq!(never_seen.placement(), None);
    }

    #[test]
    fn a_minimized_window_changes_nothing() {
        let minimized = Seen {
            minimized: true,
            ..seen(Frame {
                x: -32000,
                y: -32000,
                width: 160,
                height: 28,
            })
        };
        let mut tracker = Tracker::new(windowed());
        tracker.observe(Change::Moved, minimized);
        tracker.observe(Change::Resized, minimized);
        assert_eq!(tracker.placement(), windowed());
    }

    #[test]
    fn a_window_on_a_screen_is_reachable() {
        assert!(windowed().unwrap().is_reachable(&[SCREEN]));
    }

    #[test]
    fn a_window_partly_off_screen_with_its_top_edge_on_it_is_reachable() {
        let placement = Placement {
            frame: Frame {
                x: 1800,
                y: 900,
                ..WINDOWED
            },
            maximized: false,
        };
        assert!(placement.is_reachable(&[SCREEN]));
    }

    #[test]
    fn a_window_on_an_unplugged_screen_is_out_of_reach() {
        let placement = Placement {
            frame: Frame {
                x: 2000,
                ..WINDOWED
            },
            maximized: false,
        };
        assert!(!placement.is_reachable(&[SCREEN]));
        assert!(!placement.is_reachable(&[]));
    }

    #[test]
    fn a_window_whose_title_bar_is_above_the_screens_is_out_of_reach() {
        let placement = Placement {
            frame: Frame {
                y: -200,
                ..WINDOWED
            },
            maximized: false,
        };
        assert!(!placement.is_reachable(&[SCREEN]));
    }

    #[test]
    fn a_window_with_only_a_corner_on_screen_is_out_of_reach() {
        let placement = Placement {
            frame: Frame {
                x: 1880,
                ..WINDOWED
            },
            maximized: false,
        };
        assert!(!placement.is_reachable(&[SCREEN]));
    }

    #[test]
    fn a_window_across_two_screens_is_reachable() {
        let right = Frame { x: 1920, ..SCREEN };
        let placement = Placement {
            frame: Frame {
                x: 1880,
                ..WINDOWED
            },
            maximized: false,
        };
        assert!(placement.is_reachable(&[SCREEN, right]));
    }

    fn temp_path(test: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("myguitar-window-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder.join("nested").join("window.json")
    }

    #[test]
    fn a_saved_placement_loads_back() {
        let path = temp_path("round-trip");
        let placement = Placement {
            frame: WINDOWED,
            maximized: true,
        };
        placement.save(&path).unwrap();
        assert_eq!(Placement::load(&path), Some(placement));
    }

    #[test]
    fn the_file_carries_its_version() {
        let path = temp_path("version");
        windowed().unwrap().save(&path).unwrap();
        let value: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value[VERSION_KEY], 1);
    }

    #[test]
    fn a_file_without_version_is_read_as_version_one() {
        let path = temp_path("unversioned");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let frame = r#""frame":{"x":100,"y":80,"width":1200,"height":800},"maximized":false"#;
        fs::write(&path, format!("{{{frame}}}")).unwrap();
        assert_eq!(Placement::load(&path), windowed());
        fs::write(&path, format!(r#"{{"version":2,{frame}}}"#)).unwrap();
        assert_eq!(Placement::load(&path), None, "newer");
    }

    #[test]
    fn a_missing_or_corrupt_file_loads_nothing() {
        let path = temp_path("corrupt");
        assert_eq!(Placement::load(&path), None);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{not json").unwrap();
        assert_eq!(Placement::load(&path), None);
    }

    #[test]
    fn an_empty_frame_loads_nothing() {
        let path = temp_path("empty");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            r#"{"frame":{"x":0,"y":0,"width":0,"height":600},"maximized":false}"#,
        )
        .unwrap();
        assert_eq!(Placement::load(&path), None);
    }
}
