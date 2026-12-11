//! The text of an Annotation.

use serde::{Deserialize, Serialize};

/// The text of an Annotation: trimmed, never empty, at most
/// [`Text::MAX_CHARS`] characters. It may hold several lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Text(String);

/// A text too long to be an Annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("an annotation holds at most {} characters", Text::MAX_CHARS)]
pub struct InvalidText;

impl Text {
    pub const MAX_CHARS: usize = 1000;

    /// The text typed, trimmed: `None` if nothing is left, which removes
    /// an Annotation.
    pub fn new(typed: &str) -> Result<Option<Self>, InvalidText> {
        let text = typed.trim();
        if text.chars().count() > Self::MAX_CHARS {
            return Err(InvalidText);
        }
        Ok((!text.is_empty()).then(|| Self(text.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Saved text, refused when empty or too long.
impl TryFrom<String> for Text {
    type Error = String;

    fn try_from(saved: String) -> Result<Self, String> {
        match Self::new(&saved) {
            Ok(Some(text)) => Ok(text),
            Ok(None) => Err("an annotation's text is empty".to_owned()),
            Err(error) => Err(error.to_string()),
        }
    }
}

impl From<Text> for String {
    fn from(text: Text) -> Self {
        text.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_trimmed_and_may_hold_lines() {
        let text = Text::new("  let\nring \n").unwrap().unwrap();
        assert_eq!(text.as_str(), "let\nring");
        assert_eq!(Text::new(" \n\t").unwrap(), None);
        assert_eq!(Text::new("").unwrap(), None);
    }

    #[test]
    fn a_text_holds_at_most_1000_characters() {
        // Characters, not bytes: "é" is two bytes.
        assert!(Text::new(&"é".repeat(1000)).unwrap().is_some());
        assert_eq!(Text::new(&"é".repeat(1001)), Err(InvalidText));
        assert_eq!(
            InvalidText.to_string(),
            "an annotation holds at most 1000 characters"
        );
    }

    #[test]
    fn saved_text_must_be_a_text() {
        assert_eq!(Text::try_from(" a ".to_owned()).unwrap().as_str(), "a");
        assert!(Text::try_from(" ".to_owned()).is_err());
        assert!(Text::try_from("x".repeat(1001)).is_err());
        assert_eq!(String::from(Text::new("a").unwrap().unwrap()), "a");
    }
}
