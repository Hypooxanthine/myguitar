//! Annotations: marks the user places on the pages of a Score, kept apart
//! from its PDF (ADR 0010).
//!
//! Each [`Annotation`] sits at a [`Place`] of a page, in shares of the
//! page, so that it follows the page at any size. Every change of the
//! [`Annotations`] of a Score is a [`Step`], which can be taken back.

mod edits;
mod stroke;
mod text;

pub use edits::Edits;
pub use stroke::{Color, InvalidStroke, Points, Thickness};
pub use text::{InvalidText, Text};

use serde::{Deserialize, Serialize};

use crate::viewer::{Page, Place};

/// Names an Annotation among those of its Score, for as long as it lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AnnotationId(pub u64);

/// What an Annotation shows. Shapes will be other kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    /// A text, its top left corner at the Annotation's place.
    Text { text: Text },
    /// A Stroke, from the Annotation's place through its points, in the
    /// Color and Thickness it was drawn with. Those saved before either
    /// existed are blue and medium, as they were drawn.
    Stroke {
        points: Points,
        #[serde(default)]
        color: Color,
        #[serde(default)]
        thickness: Thickness,
    },
}

/// A mark placed on a page of a Score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub page: Page,
    /// Where it sits on its page, in shares of the page.
    pub place: Place,
    pub mark: Mark,
}

/// The change of one Annotation: `id` as it was before and as it is
/// after, `None` where it does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: AnnotationId,
    pub before: Option<Annotation>,
    pub after: Option<Annotation>,
}

/// One change of the Annotations, as Undo takes it back: most often of a
/// single Annotation, of all it removed for a pass of the Eraser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub changes: Vec<Change>,
}

impl From<Change> for Step {
    fn from(change: Change) -> Self {
        Self {
            changes: vec![change],
        }
    }
}

/// The Annotations of a Score, in the order they were placed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Annotations {
    items: Vec<(AnnotationId, Annotation)>,
    /// The id the next Annotation gets: ids are never given twice.
    next: u64,
}

/// Why a file of Annotations cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableAnnotations {
    #[error("they were saved by a newer myguitar (version {0})")]
    Newer(u64),
    #[error("they are damaged ({0})")]
    Damaged(String),
}

/// The version of the file of Annotations this myguitar writes.
pub const VERSION: u64 = 1;

/// The file of Annotations, as saved.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u64,
    annotations: Vec<Saved>,
}

/// An Annotation as saved. Unknown fields are ignored: `flatten` cannot
/// refuse them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: AnnotationId,
    page: Page,
    place: Place,
    #[serde(flatten)]
    mark: Mark,
}

impl Annotations {
    /// Reads a saved file. Anything off, even one Annotation, refuses the
    /// whole file, so that it is never written over with less.
    pub fn read(text: &str) -> Result<Self, UnreadableAnnotations> {
        let damaged = |error: serde_json::Error| UnreadableAnnotations::Damaged(error.to_string());
        let value: serde_json::Value = serde_json::from_str(text).map_err(damaged)?;
        match value.get("version").and_then(serde_json::Value::as_u64) {
            Some(version) if version > VERSION => {
                return Err(UnreadableAnnotations::Newer(version));
            }
            _ => {}
        }
        let file: File = serde_json::from_value(value).map_err(damaged)?;
        if file.version != VERSION {
            return Err(UnreadableAnnotations::Damaged(format!(
                "unknown version {}",
                file.version
            )));
        }
        let mut annotations = Self::default();
        for saved in file.annotations {
            if annotations.get(saved.id).is_some() {
                return Err(UnreadableAnnotations::Damaged(format!(
                    "two annotations have the id {}",
                    saved.id.0
                )));
            }
            annotations.next = annotations.next.max(saved.id.0 + 1);
            let annotation = Annotation {
                page: saved.page,
                place: saved.place,
                mark: saved.mark,
            };
            annotations.items.push((saved.id, annotation));
        }
        Ok(annotations)
    }

    /// The file to save.
    pub fn write(&self) -> String {
        let file = File {
            version: VERSION,
            annotations: self
                .items
                .iter()
                .map(|(id, annotation)| Saved {
                    id: *id,
                    page: annotation.page,
                    place: annotation.place,
                    mark: annotation.mark.clone(),
                })
                .collect(),
        };
        // Plain data: serializing it cannot fail.
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    pub fn all(&self) -> impl Iterator<Item = (AnnotationId, &Annotation)> {
        self.items.iter().map(|(id, annotation)| (*id, annotation))
    }

    pub fn get(&self, id: AnnotationId) -> Option<&Annotation> {
        self.items
            .iter()
            .find(|(each, _)| *each == id)
            .map(|(_, annotation)| annotation)
    }

    /// Places a new Annotation.
    pub fn add(&mut self, annotation: Annotation) -> Step {
        let id = AnnotationId(self.next);
        let step = Step::from(Change {
            id,
            before: None,
            after: Some(annotation),
        });
        self.apply(&step, true);
        step
    }

    /// Changes the text of an Annotation; an empty text removes it. `None`
    /// if it changes nothing, or there is no such text Annotation.
    pub fn set_text(&mut self, id: AnnotationId, text: Option<Text>) -> Option<Step> {
        let before = self.get(id)?.clone();
        let Mark::Text { text: old } = &before.mark else {
            return None;
        };
        let Some(text) = text else {
            return self.remove(id);
        };
        if *old == text {
            return None;
        }
        let after = Annotation {
            mark: Mark::Text { text },
            ..before.clone()
        };
        Some(self.change(id, before, Some(after)))
    }

    /// Moves a text Annotation within its page. `None` if it changes
    /// nothing, or there is no such text Annotation: a Stroke never moves.
    pub fn move_to(&mut self, id: AnnotationId, place: Place) -> Option<Step> {
        let before = self.get(id)?.clone();
        if before.place == place || !matches!(before.mark, Mark::Text { .. }) {
            return None;
        }
        let after = Annotation {
            place,
            ..before.clone()
        };
        Some(self.change(id, before, Some(after)))
    }

    /// Removes an Annotation, if there is one.
    pub fn remove(&mut self, id: AnnotationId) -> Option<Step> {
        let before = self.get(id)?.clone();
        Some(self.change(id, before, None))
    }

    /// Removes, as one step, those of the Annotations `ids` there are.
    /// `None` if there is none of them.
    pub fn erase(&mut self, ids: &[AnnotationId]) -> Option<Step> {
        let mut changes: Vec<Change> = Vec::new();
        for &id in ids {
            if changes.iter().any(|change| change.id == id) {
                continue;
            }
            if let Some(before) = self.get(id) {
                changes.push(Change {
                    id,
                    before: Some(before.clone()),
                    after: None,
                });
            }
        }
        if changes.is_empty() {
            return None;
        }
        let step = Step { changes };
        self.apply(&step, true);
        Some(step)
    }

    fn change(&mut self, id: AnnotationId, before: Annotation, after: Option<Annotation>) -> Step {
        let step = Step::from(Change {
            id,
            before: Some(before),
            after,
        });
        self.apply(&step, true);
        step
    }

    /// Makes the Annotations of `step` as they are after it (`forward`) or
    /// as they were before, its changes taken back last first. A removed
    /// Annotation that comes back keeps its id and its rank among the
    /// others.
    pub fn apply(&mut self, step: &Step, forward: bool) {
        if forward {
            for change in &step.changes {
                self.apply_change(change, true);
            }
        } else {
            for change in step.changes.iter().rev() {
                self.apply_change(change, false);
            }
        }
    }

    fn apply_change(&mut self, change: &Change, forward: bool) {
        let state = if forward {
            &change.after
        } else {
            &change.before
        };
        let at = self.items.iter().position(|(id, _)| *id == change.id);
        match (at, state) {
            (Some(at), Some(annotation)) => self.items[at].1 = annotation.clone(),
            (Some(at), None) => {
                self.items.remove(at);
            }
            (None, Some(annotation)) => {
                let at = self.items.partition_point(|(id, _)| *id < change.id);
                self.items.insert(at, (change.id, annotation.clone()));
                self.next = self.next.max(change.id.0 + 1);
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn text(words: &str) -> Text {
        Text::new(words).unwrap().unwrap()
    }

    fn note(page: u16, x: f64, words: &str) -> Annotation {
        Annotation {
            page: Page::new(page).unwrap(),
            place: Place::new(x, 0.5).unwrap(),
            mark: Mark::Text { text: text(words) },
        }
    }

    fn words(annotations: &Annotations) -> Vec<(u64, String)> {
        annotations
            .all()
            .map(|(id, annotation)| match &annotation.mark {
                Mark::Text { text } => (id.0, text.as_str().to_owned()),
                Mark::Stroke { points, .. } => {
                    (id.0, format!("{} points", points.as_slice().len()))
                }
            })
            .collect()
    }

    #[test]
    fn each_new_annotation_gets_a_new_id() {
        let mut annotations = Annotations::default();
        let first = annotations.add(note(1, 0.1, "palm mute"));
        let second = annotations.add(note(2, 0.2, "let ring"));
        let ids = |step: &Step| {
            step.changes
                .iter()
                .map(|change| change.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (ids(&first), ids(&second)),
            (vec![AnnotationId(0)], vec![AnnotationId(1)])
        );
        assert_eq!(first.changes[0].before, None);
        annotations.apply(&second, false);
        let third = annotations.add(note(1, 0.3, "slide"));
        assert_eq!(ids(&third), [AnnotationId(2)]);
        assert_eq!(
            words(&annotations),
            [(0, "palm mute".into()), (2, "slide".into())]
        );
    }

    #[test]
    fn a_text_changes_and_an_empty_one_removes_the_annotation() {
        let mut annotations = Annotations::default();
        let id = annotations.add(note(1, 0.1, "palm mute")).changes[0].id;
        assert_eq!(annotations.set_text(id, Some(text("palm mute"))), None);
        let step = annotations.set_text(id, Some(text("let ring"))).unwrap();
        assert_eq!(step.changes[0].before, Some(note(1, 0.1, "palm mute")));
        assert_eq!(step.changes[0].after, Some(note(1, 0.1, "let ring")));
        let step = annotations.set_text(id, None).unwrap();
        assert_eq!(step.changes[0].after, None);
        assert_eq!(annotations.get(id), None);
        assert_eq!(annotations.set_text(id, Some(text("again"))), None);
        assert_eq!(annotations.set_text(id, None), None);
    }

    #[test]
    fn an_annotation_moves_within_its_page() {
        let mut annotations = Annotations::default();
        let id = annotations.add(note(3, 0.1, "slide")).changes[0].id;
        let place = Place::new(0.1, 0.5).unwrap();
        assert_eq!(annotations.move_to(id, place), None);
        let place = Place::new(0.9, 0.0).unwrap();
        let step = annotations.move_to(id, place).unwrap();
        let after = step.changes[0].after.clone().unwrap();
        assert_eq!(after.page, Page::new(3).unwrap());
        assert_eq!(annotations.get(id).unwrap().place, place);
        assert_eq!(annotations.move_to(AnnotationId(9), place), None);
    }

    #[test]
    fn an_annotation_is_removed_then_comes_back_at_its_rank() {
        let mut annotations = Annotations::default();
        for (x, words) in [(0.1, "a"), (0.2, "b"), (0.3, "c")] {
            annotations.add(note(1, x, words));
        }
        let step = annotations.remove(AnnotationId(1)).unwrap();
        assert_eq!(annotations.remove(AnnotationId(1)), None);
        assert_eq!(words(&annotations), [(0, "a".into()), (2, "c".into())]);
        annotations.apply(&step, false);
        assert_eq!(
            words(&annotations),
            [(0, "a".into()), (1, "b".into()), (2, "c".into())]
        );
        // Applying again what is already there changes nothing.
        annotations.apply(&step, false);
        annotations.apply(&step, true);
        annotations.apply(&step, true);
        assert_eq!(words(&annotations), [(0, "a".into()), (2, "c".into())]);
    }

    fn stroke(page: u16, x: f64) -> Annotation {
        let start = Place::new(x, 0.5).unwrap();
        let through = [Place::new(x, 0.9).unwrap(), Place::new(0.0, 0.9).unwrap()];
        Annotation {
            page: Page::new(page).unwrap(),
            place: start,
            mark: Mark::Stroke {
                points: Points::drawn(start, &through).unwrap(),
                color: Color::Red,
                thickness: Thickness::Thick,
            },
        }
    }

    #[test]
    fn a_stroke_has_no_text_and_never_moves() {
        let mut annotations = Annotations::default();
        let id = annotations.add(stroke(1, 0.5)).changes[0].id;
        assert_eq!(annotations.set_text(id, Some(text("x"))), None);
        assert_eq!(annotations.set_text(id, None), None);
        assert_eq!(annotations.move_to(id, Place::new(0.1, 0.1).unwrap()), None);
        assert_eq!(words(&annotations), [(0, "2 points".into())]);
        assert!(annotations.remove(id).is_some());
    }

    #[test]
    fn an_erasing_removes_several_as_one_step() {
        let mut annotations = Annotations::default();
        annotations.add(stroke(1, 0.1));
        annotations.add(note(1, 0.2, "b"));
        annotations.add(stroke(2, 0.3));
        let ids = [
            AnnotationId(2),
            AnnotationId(9),
            AnnotationId(0),
            AnnotationId(2),
        ];
        let step = annotations.erase(&ids).unwrap();
        assert_eq!(
            step.changes.len(),
            2,
            "the missing one and the repeat left out"
        );
        assert_eq!(words(&annotations), [(1, "b".into())]);
        annotations.apply(&step, false);
        assert_eq!(
            words(&annotations),
            [
                (0, "2 points".into()),
                (1, "b".into()),
                (2, "2 points".into())
            ]
        );
        annotations.apply(&step, true);
        assert_eq!(words(&annotations), [(1, "b".into())]);
        assert_eq!(annotations.erase(&[AnnotationId(0)]), None);
        assert_eq!(annotations.erase(&[]), None);
    }

    #[test]
    fn they_are_saved_and_read_back() {
        let mut annotations = Annotations::default();
        annotations.add(note(1, 0.25, "palm mute"));
        annotations.add(note(4, 0.5, "let\nring"));
        annotations.add(stroke(2, 0.5));
        annotations.remove(AnnotationId(0));
        let file = annotations.write();
        let value: serde_json::Value = serde_json::from_str(&file).unwrap();
        assert_eq!(
            value,
            json!({ "version": 1, "annotations": [{
                "id": 1, "page": 4, "place": { "x": 0.5, "y": 0.5 },
                "kind": "text", "text": "let\nring"
            }, {
                "id": 2, "page": 2, "place": { "x": 0.5, "y": 0.5 },
                "kind": "stroke", "points": [{ "x": 0.5, "y": 0.9 }, { "x": 0.0, "y": 0.9 }],
                "color": "red", "thickness": "thick"
            }] })
        );
        let read = Annotations::read(&file).unwrap();
        assert_eq!(read.get(AnnotationId(2)), Some(&stroke(2, 0.5)));
        assert_eq!(
            words(&read),
            [(1, "let\nring".into()), (2, "2 points".into())]
        );
        // Ids go on from the highest saved.
        let mut read = read;
        assert_eq!(read.add(note(1, 0.1, "x")).changes[0].id, AnnotationId(3));
        assert_eq!(
            Annotations::read(&Annotations::default().write()).unwrap(),
            Annotations::default()
        );
    }

    #[test]
    fn a_stroke_saved_before_colors_is_blue_and_medium() {
        let file = json!({ "version": 1, "annotations": [{
            "id": 0, "page": 1, "place": { "x": 0.5, "y": 0.5 },
            "kind": "stroke", "points": []
        }] });
        let read = Annotations::read(&file.to_string()).unwrap();
        assert_eq!(
            read.get(AnnotationId(0)).unwrap().mark,
            Mark::Stroke {
                points: Points::default(),
                color: Color::Blue,
                thickness: Thickness::Medium,
            }
        );
    }

    #[test]
    fn a_file_off_in_any_way_is_refused_whole() {
        let good = json!({ "id": 1, "page": 1, "place": { "x": 0.5, "y": 0.5 },
            "kind": "text", "text": "ok" });
        let mut bad = Vec::new();
        for (field, value) in [
            ("id", json!(-1)),
            ("page", json!(0)),
            ("place", json!({ "x": 2, "y": 0 })),
            ("kind", json!("ink")),
            ("text", json!("  ")),
            ("text", json!("x".repeat(1001))),
            ("kind", json!("stroke")),
        ] {
            let mut annotation = good.clone();
            annotation[field] = value;
            bad.push(json!({ "version": 1, "annotations": [good.clone(), annotation] }));
        }
        bad.push(json!({ "version": 1, "annotations": [good.clone(), good.clone()] }));
        let points = vec![json!({ "x": 0.5, "y": 0.5 }); Points::MAX + 1];
        for points in [json!(points), json!([{ "x": 2, "y": 0 }]), json!("none")] {
            let stroke = json!({ "id": 2, "page": 1, "place": { "x": 0.5, "y": 0.5 },
                "kind": "stroke", "points": points });
            bad.push(json!({ "version": 1, "annotations": [good.clone(), stroke] }));
        }
        for (field, value) in [("color", "pink"), ("thickness", "huge")] {
            let mut stroke = json!({ "id": 2, "page": 1, "place": { "x": 0.5, "y": 0.5 },
                "kind": "stroke", "points": [] });
            stroke[field] = json!(value);
            bad.push(json!({ "version": 1, "annotations": [good.clone(), stroke] }));
        }
        bad.push(json!({ "version": 0, "annotations": [] }));
        bad.push(json!({ "annotations": [] }));
        bad.push(json!([]));
        for file in bad {
            assert!(
                matches!(
                    Annotations::read(&file.to_string()),
                    Err(UnreadableAnnotations::Damaged(_))
                ),
                "{file}"
            );
        }
        assert!(matches!(
            Annotations::read("{ not json"),
            Err(UnreadableAnnotations::Damaged(_))
        ));
        let newer = json!({ "version": 2, "strokes": [] }).to_string();
        assert_eq!(
            Annotations::read(&newer),
            Err(UnreadableAnnotations::Newer(2))
        );
        assert_eq!(
            UnreadableAnnotations::Newer(2).to_string(),
            "they were saved by a newer myguitar (version 2)"
        );
    }
}
