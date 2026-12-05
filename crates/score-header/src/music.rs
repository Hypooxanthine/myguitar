//! Telling music from words: fonts that write notation glyphs.

use std::collections::{HashMap, HashSet};

use crate::Char;
use crate::layout::WORD_GAP;

/// A font, by name: `None` when the reader does not know it.
pub(crate) type Font<'a> = Option<&'a str>;

/// Whether these characters hold music: some font writes notation glyphs
/// rather than words, or tablature digits abound.
pub fn holds_music(chars: &[Char]) -> bool {
    let digits = chars.iter().filter(|c| c.text.is_numeric()).count();
    !notation_fonts(chars).is_empty() || digits >= 40
}

/// Whether `c` is a glyph of music notation, never of words: private use
/// code points (where music fonts put their glyphs), control codes, and
/// the characters that classic music fonts map their notes and rests to.
pub(crate) fn is_notation_glyph(c: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&c) || c < ' ' || "œŒ˙‰∑Ó™°¢⁄∏¿".contains(c)
}

/// Whether `c` follows `previous` in a word: on its line, just after it,
/// no space between them (an inferred one, as for words).
fn follows(previous: &Char, c: &Char) -> bool {
    let size = previous.size.max(c.size);
    let mid = |c: &Char| (c.bottom + c.top) / 2.0;
    let gap = c.left - previous.right;
    (mid(c) - mid(previous)).abs() <= 0.35 * size
        && c.left >= previous.left
        && gap <= WORD_GAP * size
}

/// The fonts that write music rather than words: at least 15 % of their
/// characters are notation glyphs, or few of their letters follow a
/// letter of the same font and it is not a font of (tablature) digits.
pub(crate) fn notation_fonts(chars: &[Char]) -> HashSet<Font<'_>> {
    #[derive(Default)]
    struct Count {
        all: usize,
        glyphs: usize,
        in_words: usize,
        digits: usize,
    }
    let mut counts: HashMap<Font, Count> = HashMap::new();
    let mut previous: Option<&Char> = None;
    for c in chars {
        if c.text.is_whitespace() {
            previous = None;
            continue;
        }
        let font = c.font.as_deref();
        let count = counts.entry(font).or_default();
        count.all += 1;
        count.glyphs += usize::from(is_notation_glyph(c.text));
        count.in_words += usize::from(
            c.text.is_alphabetic()
                && previous.is_some_and(|p| {
                    p.text.is_alphabetic() && p.font.as_deref() == font && follows(p, c)
                }),
        );
        count.digits += usize::from(c.text.is_numeric());
        previous = Some(c);
    }
    counts
        .into_iter()
        .filter(|(_, n)| {
            let share = |part: usize| part as f32 / n.all as f32;
            share(n.glyphs) >= 0.15
                || (n.all >= 5 && share(n.in_words) < 0.1 && share(n.digits) < 0.5)
        })
        .map(|(font, _)| font)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::write;

    #[test]
    fn words_alone_are_not_music() {
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(write("Arranged by Some One", 300.0, 740.0, 10.0, "Sans"));
        chars.extend(write("1. 2. 3.", 300.0, 700.0, 10.0, "Sans"));
        assert!(!holds_music(&chars));
        assert!(!holds_music(&[]));
    }

    #[test]
    fn a_font_of_isolated_glyphs_is_music() {
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(write("q e q h w", 100.0, 600.0, 20.0, "Notes"));
        assert!(holds_music(&chars));
    }

    #[test]
    fn a_font_of_notation_glyphs_is_music_even_among_words() {
        let mut chars = write("Made Up Title", 100.0, 780.0, 24.0, "Mixed");
        // Few, but notation glyphs: a quarter of the font's characters.
        chars.extend(write("œ˙‰\u{E050}", 100.0, 600.0, 20.0, "Mixed"));
        assert!(holds_music(&chars));
    }

    #[test]
    fn few_glyphs_are_not_enough_to_tell() {
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(write("q e", 100.0, 600.0, 20.0, "Notes"));
        assert!(!holds_music(&chars));
    }

    #[test]
    fn tablature_digits_are_not_a_notation_font_but_their_number_is_music() {
        let digits = |count: usize| write(&"0 2 3 ".repeat(count), 100.0, 600.0, 8.0, "Tab");
        assert!(!holds_music(&digits(13)), "39 digits");
        assert!(holds_music(&digits(14)), "42 digits");
    }

    /// Letters of one font written one by one, these gaps (in em) apart,
    /// without spaces.
    fn letters(text: &str, gap: f32) -> Vec<Char> {
        let mut x = 100.0;
        text.chars()
            .map(|letter| {
                let char = write(&letter.to_string(), x, 600.0, 20.0, "Notes").remove(0);
                x = char.right + gap * 20.0;
                char
            })
            .collect()
    }

    #[test]
    fn letters_apart_are_not_words() {
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(letters("ÏÏúÏÏ", 0.5));
        assert!(holds_music(&chars));
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(letters("Words", 0.05));
        assert!(!holds_music(&chars));
    }

    #[test]
    fn letters_on_other_lines_or_backwards_are_not_words() {
        let mut lines = letters("ÏÏúÏÏ", 0.0);
        for (index, char) in lines.iter_mut().enumerate() {
            char.bottom -= 30.0 * index as f32;
            char.top -= 30.0 * index as f32;
        }
        assert!(holds_music(&lines));
        let mut backwards = letters("ÏÏúÏÏ", 0.0);
        backwards.reverse();
        assert!(holds_music(&backwards));
    }

    #[test]
    fn a_font_of_spaces_alone_is_not_music() {
        let mut chars = write("A Made Up Title", 100.0, 780.0, 24.0, "Serif");
        chars.extend(write("      ", 100.0, 600.0, 20.0, "Blank"));
        assert!(!holds_music(&chars));
    }
}
