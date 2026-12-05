//! Reads a Score header from the characters of a page (ADR 0008): a title,
//! and units of information, each with an optional category and a
//! confidence. Knows nothing of Tags nor of the Library.
//!
//! The rules rely on layout and on language markers kept as data, never on
//! names of people or works.

mod music;

pub use music::holds_music;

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

#[cfg(test)]
mod testing;
