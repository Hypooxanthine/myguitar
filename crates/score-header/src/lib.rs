//! Reads a Score header from the characters of a page (ADR 0008): a title,
//! and units of information, each with an optional category and a
//! confidence. Knows nothing of Tags nor of the Library.
//!
//! The rules rely on layout and on language markers kept as data, never on
//! names of people or works.

mod layout;
mod markers;
mod music;
mod reader;
mod text;

pub use music::holds_music;
pub use reader::read;

/// What a Score header says: its title, if it has one, and its other
/// units of information, the title left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Header {
    pub title: Option<Title>,
    pub units: Vec<Unit>,
}

/// The title printed in a Score header.
#[derive(Debug, Clone, PartialEq)]
pub struct Title {
    pub text: String,
    /// From 0 to 1: how sure the reader is.
    pub confidence: f32,
}

/// A unit of information of a Score header: a name, a work, a tuning…
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub text: String,
    /// What it is, when the reader can tell.
    pub category: Option<Category>,
    /// From 0 to 1: how sure the reader is that it is a unit, of this
    /// category.
    pub confidence: f32,
}

/// What a unit of information is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Work,
    Composer,
    Arranger,
    Lyricist,
    Transcriber,
    Tuning,
    Capo,
}

/// A character of a page, as a PDF reader (or, one day, OCR) gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Char {
    /// The character as written, not normalized: telling notation glyphs
    /// from letters needs it as it is.
    pub text: char,
    /// Its box, in points from the bottom left corner of the page.
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
    /// Its font size, in points.
    pub size: f32,
    /// The name of its font, when known.
    pub font: Option<String>,
}

/// The characters of a page, and its size in points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageChars {
    pub width: f32,
    pub height: f32,
    pub chars: Vec<Char>,
}

#[cfg(any(test, feature = "test-support"))]
pub mod testing;
