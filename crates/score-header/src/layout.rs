//! From characters to segments: runs of text on one line, apart from the
//! next by a wide gap.

use unicode_normalization::UnicodeNormalization;

use crate::Char;
use crate::music::{is_notation_glyph, notation_fonts};

/// A run of text on one line, in points from the bottom left of the page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    pub text: String,
    /// The median size of its characters.
    pub size: f32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    /// The middle of its line.
    pub mid: f32,
}

/// A space is inferred between two characters further apart than this,
/// in em: letters inside words stay within 0.06 em, missing spaces are
/// 0.10 em wide or more.
pub(crate) const WORD_GAP: f32 = 0.09;
/// Two characters further apart than this, in em, are in two segments.
const SEGMENT_GAP: f32 = 1.6;

/// The segments of these characters holding letters, from the top of the
/// page down, then from left to right. Music fonts, notation glyphs and
/// invisible characters are left out; the text is in NFKC (ligatures
/// split, odd spaces made plain).
pub(crate) fn segments(chars: &[Char]) -> Vec<Segment> {
    let music = notation_fonts(chars);
    let mut kept: Vec<Glyph> = chars
        .iter()
        .filter(|c| !music.contains(&c.font.as_deref()))
        .filter(|c| c.right > c.left || c.text == ' ')
        .filter(|c| !is_invisible(c.text) && !is_notation_glyph(c.text))
        .map(|char| Glyph {
            char,
            text: char.text.nfkc().collect(),
        })
        .collect();
    kept.sort_by(|a, b| {
        b.mid()
            .total_cmp(&a.mid())
            .then(a.char.left.total_cmp(&b.char.left))
    });

    let mut rows: Vec<Row> = Vec::new();
    for glyph in kept {
        let (mid, size) = (glyph.mid(), glyph.char.size);
        match rows
            .iter_mut()
            .find(|row| (row.mid - mid).abs() <= 0.35 * size.max(row.size))
        {
            Some(row) => row.glyphs.push(glyph),
            None => rows.push(Row {
                mid,
                size,
                glyphs: vec![glyph],
            }),
        }
    }

    let mut segments: Vec<Segment> = rows.into_iter().flat_map(Row::segments).collect();
    segments.sort_by(|a, b| b.mid.total_cmp(&a.mid).then(a.left.total_cmp(&b.left)));
    segments
}

/// A character kept, and its text normalized.
struct Glyph<'a> {
    char: &'a Char,
    text: String,
}

impl Glyph<'_> {
    fn mid(&self) -> f32 {
        (self.char.bottom + self.char.top) / 2.0
    }

    fn is_space(&self) -> bool {
        self.text == " "
    }
}

/// Characters around the height of the first one.
struct Row<'a> {
    mid: f32,
    size: f32,
    glyphs: Vec<Glyph<'a>>,
}

impl Row<'_> {
    fn segments(mut self) -> Vec<Segment> {
        self.glyphs
            .sort_by(|a, b| a.char.left.total_cmp(&b.char.left));
        let mut runs: Vec<(Vec<&Glyph>, String)> = Vec::new();
        let (mut run, mut text): (Vec<&Glyph>, String) = (Vec::new(), String::new());
        for glyph in &self.glyphs {
            if let Some(last) = run.last() {
                let gap = glyph.char.left - last.char.right;
                let size = glyph.char.size.max(last.char.size);
                let resized = (glyph.char.size - last.char.size).abs() > 0.25 * size;
                if gap > SEGMENT_GAP * size || (resized && gap > 0.5 * size) {
                    runs.push((std::mem::take(&mut run), std::mem::take(&mut text)));
                } else if gap > WORD_GAP * size && !last.is_space() && !glyph.is_space() {
                    text.push(' ');
                }
            }
            run.push(glyph);
            text.push_str(&glyph.text);
        }
        runs.push((run, text));
        runs.into_iter()
            .filter_map(|(run, text)| self.segment(&run, &text))
            .collect()
    }

    fn segment(&self, run: &[&Glyph], text: &str) -> Option<Segment> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.chars().any(char::is_alphabetic) {
            return None;
        }
        let sizes = run
            .iter()
            .filter(|g| !g.text.chars().all(char::is_whitespace))
            .map(|g| g.char.size)
            .collect();
        let chars = || run.iter().map(|g| g.char);
        Some(Segment {
            text,
            size: median(sizes),
            left: chars().map(|c| c.left).fold(f32::INFINITY, f32::min),
            right: chars().map(|c| c.right).fold(f32::NEG_INFINITY, f32::max),
            top: chars().map(|c| c.top).fold(f32::NEG_INFINITY, f32::max),
            mid: self.mid,
        })
    }
}

/// The median of `values`, not empty.
fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    let half = values.len() / 2;
    if values.len() % 2 == 1 {
        values[half]
    } else {
        (values[half - 1] + values[half]) / 2.0
    }
}

/// Control and format characters, such as soft hyphens and zero width
/// spaces: never seen, never part of a word.
fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{AD}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{FEFF}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::write;

    fn texts(chars: &[Char]) -> Vec<String> {
        segments(chars).into_iter().map(|s| s.text).collect()
    }

    /// The letters of `word` written at 10 points, this gap (in em)
    /// between them.
    fn spaced(word: &str, gap: f32) -> Vec<Char> {
        let mut x = 100.0;
        word.chars()
            .map(|letter| {
                let char = write(&letter.to_string(), x, 700.0, 10.0, "Text").remove(0);
                x = char.right + gap * 10.0;
                char
            })
            .collect()
    }

    #[test]
    fn a_line_is_read_from_left_to_right_whatever_the_order_of_its_characters() {
        let mut chars = write("Verdel", 122.5, 700.0, 10.0, "Text");
        chars.extend(write("Alma ", 100.0, 700.0, 10.0, "Text"));
        let segments = segments(&chars);
        assert_eq!(segments.len(), 1);
        let line = &segments[0];
        assert_eq!(line.text, "Alma Verdel");
        assert_eq!((line.left, line.right, line.top), (100.0, 152.5, 710.0));
        assert_eq!((line.size, line.mid), (10.0, 705.0));
    }

    #[test]
    fn spaces_are_inferred_from_gaps_wider_than_a_tenth_of_an_em() {
        let with_words = |mut chars: Vec<Char>| {
            chars.extend(write("Alma Verdel", 100.0, 600.0, 10.0, "Text"));
            texts(&chars)
        };
        assert_eq!(with_words(spaced("Corin", 0.06)), ["Corin", "Alma Verdel"]);
        assert_eq!(
            with_words(spaced("Corin", 0.12)),
            ["C o r i n", "Alma Verdel"]
        );
    }

    #[test]
    fn wide_gaps_and_changes_of_size_split_a_line() {
        let mut chars = write("Alma Verdel", 100.0, 700.0, 10.0, "Text");
        chars.extend(write("Corin Ashby", 170.0, 700.0, 10.0, "Text"));
        chars.extend(write("Tessa", 300.0, 701.0, 14.0, "Text"));
        chars.extend(write("Nyquist", 343.0, 701.0, 10.0, "Text"));
        assert_eq!(
            texts(&chars),
            ["Alma Verdel", "Corin Ashby", "Tessa", "Nyquist"]
        );
        let mut close = write("Tessa", 300.0, 701.0, 14.0, "Text");
        close.extend(write("Nyquist", 336.0, 701.0, 12.0, "Text"));
        assert_eq!(texts(&close), ["TessaNyquist"]);
    }

    #[test]
    fn lines_are_read_from_the_top_down() {
        let mut chars = write("Lower", 100.0, 600.0, 10.0, "Text");
        chars.extend(write("Upper", 300.0, 700.0, 10.0, "Text"));
        chars.extend(write("Left", 50.0, 702.0, 10.0, "Text"));
        assert_eq!(texts(&chars), ["Left", "Upper", "Lower"]);
    }

    #[test]
    fn music_and_marks_without_letters_are_left_out() {
        let mut chars = write("Alma", 100.0, 700.0, 10.0, "Text");
        chars.extend(write("q e q h w", 100.0, 650.0, 10.0, "Notes"));
        chars.extend(write("œ\u{E050}\u{1}\u{AD}", 122.0, 700.0, 10.0, "Text"));
        chars.extend(write("12 - 3", 100.0, 600.0, 10.0, "Text"));
        let mut flat = write("Verdel", 125.0, 700.0, 10.0, "Text");
        flat[0].right = flat[0].left;
        chars.extend(flat);
        chars.extend(write("Corin Ashby", 100.0, 500.0, 10.0, "Text"));
        assert_eq!(texts(&chars), ["Alma erdel", "Corin Ashby"]);
    }

    #[test]
    fn text_is_normalized() {
        let chars = write("Raﬃne  Café\u{2006}", 100.0, 700.0, 10.0, "Text");
        assert_eq!(texts(&chars), ["Raffine Café"]);
    }

    #[test]
    fn the_size_of_a_segment_is_the_median_of_its_characters() {
        let mut chars = write("Al", 100.0, 700.0, 10.0, "Text");
        chars.extend(write("ma", 110.0, 700.0, 12.0, "Text"));
        assert_eq!(segments(&chars)[0].size, 11.0);
    }
}
