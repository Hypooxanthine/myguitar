//! Invented pages for the tests, available with the `test-support`
//! feature: never a real person's or work's name.

use crate::Char;

/// The characters of `text` written from (`left`, `bottom`) at `size`
/// points in `font`: each half as wide as `size`, spaces a quarter.
pub fn write(text: &str, left: f32, bottom: f32, size: f32, font: &str) -> Vec<Char> {
    let mut x = left;
    text.chars()
        .map(|text| {
            let width = if text == ' ' { 0.25 } else { 0.5 } * size;
            let char = Char {
                text,
                left: x,
                bottom,
                right: x + width,
                top: bottom + size,
                size,
                font: Some(font.to_owned()),
            };
            x += width;
            char
        })
        .collect()
}
