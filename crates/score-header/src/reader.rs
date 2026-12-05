//! The rules that read a Score header from the segments of a page.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use fancy_regex::Regex;

use crate::layout::{Segment, segments};
use crate::markers::{
    BY, CAPO, COPYRIGHT, DEDICATION, FROM_IN_TITLE, LIFE, MARKER_PATTERNS, NOISE, QUOTED_FROM,
    RETUNE, TEMPO_INSIDE, TUNINGS, Tuning, WORK_PREFIX, WORK_PREFIX_ALONE, WORK_SUFFIX, pattern,
};
use crate::music::{Font, notation_fonts};
use crate::text::{
    Search, has_letter, is_direction, name_like, person_like, split_people, strip_marks,
    title_case, word_count, wordy,
};
use crate::{Category, Char, Header, PageChars, Title, Unit, holds_music};

/// The top share of a page with music where tunings and the capo are
/// looked for, and credits too when its first system starts lower.
const TOP: f32 = 0.4;
/// The top share of a page always read for credits.
const VERY_TOP: f32 = 0.12;

/// Reads the Score header of a page: its title, and the units of
/// information above its first system of music (the whole page when it
/// holds no music).
pub fn read(page: &PageChars) -> Header {
    let all = segments(&page.chars);
    let music = holds_music(&page.chars);
    let from_top = |s: &Segment| 1.0 - s.top / page.height;
    let top: Vec<&Segment> = all
        .iter()
        .filter(|s| !music || from_top(s) <= TOP)
        .collect();
    let region: Vec<&Segment> = if music {
        let mut limit = (1.0 - TOP) * page.height;
        if let Some(system) = first_system_top(&page.chars) {
            limit = limit.max(system - 4.0);
        }
        all.iter()
            .filter(|s| s.top >= limit || from_top(s) <= VERY_TOP)
            .collect()
    } else {
        all.iter().collect()
    };

    let mut units = Units::default();
    read_tunings(&top, &mut units);
    let (title, used) = read_title(&region, &mut units);
    let credits: Vec<&Segment> = region
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, s)| *s)
        .collect();
    Credits::default().read(&credits, page.width, &mut units);
    Header {
        title,
        units: units.best(),
    }
}

/// The units read so far, the title's among them.
#[derive(Default)]
struct Units(Vec<(Unit, bool)>);

impl Units {
    /// Adds `text`, cleaned, unless it is too short to be a name, or noise.
    fn add(&mut self, text: &str, category: Option<Category>, confidence: f32) {
        let raw = strip_marks(text);
        let text = title_case(&raw);
        if text.chars().count() >= 2 && wordy(&raw) && !NOISE.found(&raw) {
            let unit = Unit {
                text,
                category,
                confidence,
            };
            self.0.push((unit, false));
        }
    }

    /// The title competes with the other units, a little sure: a unit
    /// less sure with its text is the title, not a unit.
    fn add_title(&mut self, title: &str) {
        let unit = Unit {
            text: title.to_owned(),
            category: None,
            confidence: 0.4,
        };
        self.0.push((unit, true));
    }

    /// One unit per text, whatever its case, the most confident; the
    /// title left out.
    fn best(self) -> Vec<Unit> {
        let mut best: Vec<(Unit, bool)> = Vec::new();
        for (unit, is_title) in self.0 {
            let key = unit.text.to_lowercase();
            match best.iter_mut().find(|(b, _)| b.text.to_lowercase() == key) {
                Some(kept) if unit.confidence > kept.0.confidence => *kept = (unit, is_title),
                Some(_) => {}
                None => best.push((unit, is_title)),
            }
        }
        best.into_iter()
            .filter(|(_, is_title)| !is_title)
            .map(|(unit, _)| unit)
            .collect()
    }
}

/// The top of the first system of music: the highest band 30 points high
/// holding at least 8 notation glyphs or tablature digits.
fn first_system_top(chars: &[Char]) -> Option<f32> {
    let music = notation_fonts(chars);
    let mut counts: HashMap<Font, (usize, usize)> = HashMap::new();
    for c in chars.iter().filter(|c| !c.text.is_whitespace()) {
        let (all, digits) = counts.entry(c.font.as_deref()).or_default();
        *all += 1;
        *digits += usize::from(c.text.is_numeric());
    }
    let tablature: HashSet<Font> = counts
        .into_iter()
        .filter(|(_, (all, digits))| 2 * digits >= *all)
        .map(|(font, _)| font)
        .collect();
    let mut heights: Vec<f32> = chars
        .iter()
        .filter(|c| !c.text.is_whitespace())
        .filter(|c| {
            let font = c.font.as_deref();
            music.contains(&font) || (c.text.is_numeric() && tablature.contains(&font))
        })
        .map(|c| (c.bottom + c.top) / 2.0)
        .collect();
    heights.sort_by(|a, b| b.total_cmp(a));
    heights.iter().enumerate().find_map(|(index, &y)| {
        let band = heights[index..]
            .iter()
            .take_while(|&&other| y - other <= 30.0)
            .count();
        (band >= 8).then_some(y)
    })
}

/// Tunings and the capo, by pattern.
fn read_tunings(segments: &[&Segment], units: &mut Units) {
    let mut retuned = Vec::new();
    for s in segments {
        for (tuning, pattern) in TUNINGS.iter() {
            for found in pattern.captures_iter(&s.text).filter_map(Result::ok) {
                let note = found.get(1).map_or("", |m| m.as_str());
                let name = match tuning {
                    Tuning::Drop => format!("Drop {}", capitalised(note)),
                    Tuning::Open => format!("Open {}", capitalised(note)),
                    Tuning::HalfStepDown => "Half Step Down".to_owned(),
                    Tuning::WholeStepDown => "Whole Step Down".to_owned(),
                    Tuning::Notes if note == "EADGBE" => continue,
                    Tuning::Notes if note == "DADGBE" => "Drop D".to_owned(),
                    Tuning::Notes => note.to_owned(),
                };
                units.add(&name, Some(Category::Tuning), 0.95);
            }
        }
        for found in CAPO.captures_iter(&s.text).filter_map(Result::ok) {
            let fret = found.get(1).map_or("", |m| m.as_str());
            if let Some(fret) = fret_number(fret) {
                units.add(&format!("Capo {fret}"), Some(Category::Capo), 0.95);
            }
        }
        for found in RETUNE.captures_iter(&s.text).filter_map(Result::ok) {
            let group = |index| found.get(index).map(|m| m.as_str().to_owned());
            retuned.push((group(1), group(2)));
        }
    }
    let lone_low_d = (Some("6".to_owned()), Some("D".to_owned()));
    if retuned == [lone_low_d] {
        units.add("Drop D", Some(Category::Tuning), 0.8);
    }
}

/// A note with its first letter in upper case.
fn capitalised(note: &str) -> String {
    let mut chars = note.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A fret, in digits or Roman numerals up to X.
fn fret_number(fret: &str) -> Option<u8> {
    const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    fret.parse().ok().or_else(|| {
        let upper = fret.to_uppercase();
        let index = ROMAN.iter().position(|&roman| roman == upper)?;
        u8::try_from(index + 1).ok()
    })
}

/// The title: the largest text, consecutive lines of its size joined. A
/// work it names is a unit. Returns the indices of the segments it took.
fn read_title(region: &[&Segment], units: &mut Units) -> (Option<Title>, Vec<usize>) {
    let candidates: Vec<(usize, &Segment)> = region
        .iter()
        .enumerate()
        .filter(|(_, s)| may_be_title(&s.text))
        .map(|(index, s)| (index, *s))
        .collect();
    let Some(big) = candidates.iter().map(|(_, s)| s.size).reduce(f32::max) else {
        return (None, Vec::new());
    };
    let mut largest = candidates.iter().filter(|(_, s)| s.size >= big - 0.5);
    let first = largest.next().expect("the largest is among them");
    let mut parts = vec![*first];
    for &(index, s) in largest {
        let last = parts.last().expect("the first part").1;
        if (s.size - first.1.size).abs() < 0.5 && last.mid - s.mid < 2.2 * s.size {
            parts.push((index, s));
        } else {
            break;
        }
    }
    let used: Vec<usize> = parts.iter().map(|(index, _)| *index).collect();
    let others = candidates
        .iter()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, s)| s.size)
        .reduce(f32::max);
    let confidence = match others {
        Some(other) if big < 1.2 * other => 0.5,
        _ => 0.9,
    };
    let mut text = parts
        .iter()
        .map(|(_, s)| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['“', '”'], "\"");
    let from = FROM_IN_TITLE
        .captures_in(&text)
        .or_else(|| QUOTED_FROM.captures_in(&text))
        .and_then(|found| {
            Some((
                found.get(1)?.as_str().to_owned(),
                found.get(2)?.as_str().to_owned(),
            ))
        });
    if let Some((title, work)) = from {
        units.add(&work, Some(Category::Work), 0.9);
        text = title;
    }
    let title = title_case(&strip_marks(&text));
    units.add_title(&title);
    let title = Title {
        text: title,
        confidence,
    };
    (Some(title), used)
}

/// Whether `text` may be a title: not a copyright, a direction, a credit
/// nor a life, and not a lone letter or mark.
fn may_be_title(text: &str) -> bool {
    let trimmed = text.trim();
    let length = trimmed.chars().count();
    !COPYRIGHT.found(text)
        && !is_direction(text)
        && has_letter(text)
        && length >= 2
        && (length > 2 || trimmed.chars().all(char::is_alphanumeric))
        && !LIFE.found(trimmed)
        && !MARKER_PATTERNS.iter().any(|(_, marker)| marker.found(text))
}

static BY_ALONE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^{BY}\s*:?$")));
static BY_NAMES: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^{BY}\s+(.+)$")));
static LEADING_BY: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?i:de|by|par|por|von|di)\s+"));
/// What ends the names after a marker: " - ", " | ".
static DASH: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s+[-–—|]\s+"));
/// A label of up to three words before names: "Main Theme: ".
static ANY_LABEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\S+\s+){0,2}\S+:\s*(.+)$"));
/// A one word label before names: "Guitar: ".
static LABEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\W\d_][\w.]{1,12}\s*:\s*(.+)$"));

/// A role waiting for the names under the line that ends with its marker.
struct Pending {
    role: Category,
    left: f32,
    right: f32,
    mid: f32,
}

/// Reads the credits: names after markers, then unmarked lines by their
/// place on the page.
#[derive(Default)]
struct Credits(Vec<Pending>);

impl Credits {
    /// The role waiting for `s`: the line just under it, in its column.
    fn take(&mut self, s: &Segment) -> Option<Category> {
        let index = self.0.iter().position(|p| {
            s.left < p.right + s.size
                && s.right > p.left - s.size
                && 0.0 < p.mid - s.mid
                && p.mid - s.mid < 3.0 * s.size
        })?;
        Some(self.0.remove(index).role)
    }

    fn wait(&mut self, role: Category, s: &Segment) {
        self.0.push(Pending {
            role,
            left: s.left,
            right: s.right,
            mid: s.mid,
        });
    }

    fn read(mut self, segments: &[&Segment], width: f32, units: &mut Units) {
        for s in segments {
            if NOISE.found(&s.text) {
                continue;
            }
            let mut text = s.text.clone();
            for (_, tuning) in TUNINGS.iter() {
                text = tuning.replace_all(&text, " ").into_owned();
            }
            text = CAPO.replace_all(&text, " ").into_owned();
            text = TEMPO_INSIDE.replace_all(&text, " ").into_owned();
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if has_letter(&text) {
                self.read_line(s, text, width, units);
            }
        }
    }

    fn read_line(&mut self, s: &Segment, text: String, width: f32, units: &mut Units) {
        let markers = markers_in(&text);
        if !markers.is_empty() {
            self.read_markers(s, &text, &markers, units);
            return;
        }
        if BY_ALONE.found(&text) {
            let role = self.take(s).unwrap_or(Category::Composer);
            self.wait(role, s);
            return;
        }
        if WORK_PREFIX_ALONE.found(&strip_marks(&text)) {
            self.wait(Category::Work, s);
            return;
        }
        let mut role = self.take(s);
        let mut text = text;
        if let Some(names) = BY_NAMES.group(&text, 1) {
            role = role.or(Some(Category::Composer));
            text = names.to_owned();
        }
        if let Some(role) = role {
            if let Some(names) = ANY_LABEL.group(&text, 1) {
                text = names.to_owned();
            }
            if role == Category::Work {
                units.add(&text, Some(role), 0.85);
                return;
            }
            for name in split_people(&text) {
                units.add(&name, Some(role), 0.85);
            }
            if text.trim_end().ends_with([',', '/', '&']) {
                self.wait(role, s);
            }
            return;
        }
        read_unmarked(s, &text, width, units);
    }

    /// A line with markers: each gives its role to the names after it, up
    /// to the next marker; a marker ending the line waits for the names
    /// under it. Names before the first marker take a role waiting for
    /// them.
    fn read_markers(
        &mut self,
        s: &Segment,
        text: &str,
        markers: &[(usize, usize, Category)],
        units: &mut Units,
    ) {
        let before = &text[..markers[0].0];
        if let Some(role) = self.take(s)
            && !before.trim().is_empty()
        {
            for name in split_people(before) {
                units.add(&name, Some(role), 0.85);
            }
        }
        for (index, &(_, end, role)) in markers.iter().enumerate() {
            let next = markers.get(index + 1).map_or(text.len(), |m| m.0);
            let names = &text[end..next];
            let names = DASH
                .every(names)
                .first()
                .map_or(names, |dash| &names[..dash.start()]);
            let names = strip_marks(names);
            let names = LEADING_BY.replace(&names, "");
            if !names.is_empty() {
                for name in split_people(&names) {
                    units.add(&name, Some(role), 0.9);
                }
            } else if index == markers.len() - 1 {
                self.wait(role, s);
            }
        }
    }
}

/// The markers in `text`, as (start, end, role), apart from each other:
/// of two that overlap, the first, or the longest of two that start
/// together.
fn markers_in(text: &str) -> Vec<(usize, usize, Category)> {
    let mut found: Vec<(usize, usize, Category)> = MARKER_PATTERNS
        .iter()
        .flat_map(|(role, marker)| {
            marker
                .every(text)
                .into_iter()
                .map(|m| (m.start(), m.end(), *role))
        })
        .collect();
    found.sort_by_key(|&(start, end, _)| (start, end));
    let mut kept: Vec<(usize, usize, Category)> = Vec::new();
    for marker in found {
        match kept.last_mut() {
            Some(last) if marker.0 < last.1 => {
                if marker.0 == last.0 && marker.1 - marker.0 > last.1 - last.0 {
                    *last = marker;
                }
            }
            _ => kept.push(marker),
        }
    }
    kept
}

/// A line without markers nor a role waiting for it: a label, a life, a
/// work, or a name read by its place.
fn read_unmarked(s: &Segment, text: &str, width: f32, units: &mut Units) {
    let clean = strip_marks(text);
    if let Some(names) = LABEL.group(&clean, 1)
        && person_like(names)
        && word_count(names) >= 2
    {
        for name in split_people(names) {
            units.add(&name, None, 0.5);
        }
        return;
    }
    if DEDICATION.group(&clean, 1).is_some_and(name_like) {
        return;
    }
    if let Some(name) = LIFE.group(&clean, 1) {
        units.add(name, Some(Category::Composer), 0.85);
        return;
    }
    if let Some(work) = WORK_PREFIX.group(&clean, 1) {
        units.add(work, Some(Category::Work), 0.9);
        return;
    }
    if let Some(work) = WORK_SUFFIX.group(&clean, 1) {
        units.add(work, Some(Category::Work), 0.8);
        return;
    }
    if is_direction(text) || word_count(&clean) > 10 || clean.chars().count() < 3 {
        return;
    }
    let centre = (s.left + s.right) / 2.0;
    if s.left > 0.5 * width && person_like(&clean) {
        for name in split_people(&clean) {
            if word_count(&name) >= 2 {
                units.add(&name, Some(Category::Composer), 0.6);
            } else {
                units.add(&name, None, 0.35);
            }
        }
    } else if (centre - width / 2.0).abs() < 0.12 * width {
        let category = (!name_like(&clean)).then_some(Category::Work);
        units.add(&clean, category, 0.5);
    } else if person_like(&clean) && word_count(&clean) >= 2 {
        for name in split_people(&clean) {
            units.add(&name, None, 0.35);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Category::{self, *};
    use crate::testing::write;

    const WIDTH: f32 = 595.0;
    const HEIGHT: f32 = 842.0;

    /// An A4 page being written, in points from its top.
    struct Sheet(PageChars);

    fn sheet() -> Sheet {
        Sheet(PageChars {
            width: WIDTH,
            height: HEIGHT,
            chars: Vec::new(),
        })
    }

    fn width_of(text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| if c == ' ' { 0.25 } else { 0.5 } * size)
            .sum()
    }

    impl Sheet {
        /// `text` at `size` points, its top `down` points below the top
        /// of the page.
        fn at(mut self, text: &str, left: f32, down: f32, size: f32) -> Self {
            let bottom = HEIGHT - down - size;
            self.0.chars.extend(write(text, left, bottom, size, "Text"));
            self
        }

        /// `text` on the left of the page.
        fn left(self, text: &str, down: f32, size: f32) -> Self {
            self.at(text, 60.0, down, size)
        }

        /// `text` in the right half of the page.
        fn right(self, text: &str, down: f32, size: f32) -> Self {
            self.at(text, 330.0, down, size)
        }

        /// `text` in the middle of the page.
        fn centred(self, text: &str, down: f32, size: f32) -> Self {
            let left = (WIDTH - width_of(text, size)) / 2.0;
            self.at(text, left, down, size)
        }

        /// A big title, at the top of the page.
        fn title(self) -> Self {
            self.centred("Lanterns of Avel", 50.0, 24.0)
        }

        /// The first system of music, its top `down` points below the top
        /// of the page.
        fn music(mut self, down: f32) -> Self {
            let bottom = HEIGHT - down - 20.0;
            let notes = "q e q h w q e q h w";
            self.0
                .chars
                .extend(write(notes, 60.0, bottom, 20.0, "Notes"));
            self
        }

        fn read(&self) -> Header {
            read(&self.0)
        }

        /// The units read, as (text, category).
        fn units(&self) -> Vec<(String, Option<Category>)> {
            units(&self.read())
        }

        /// The confidence of the unit `text`.
        fn confidence(&self, text: &str) -> f32 {
            let header = self.read();
            let unit = header.units.iter().find(|u| u.text == text);
            unit.unwrap_or_else(|| panic!("no {text} in {header:?}"))
                .confidence
        }
    }

    fn units(header: &Header) -> Vec<(String, Option<Category>)> {
        header
            .units
            .iter()
            .map(|u| (u.text.clone(), u.category))
            .collect()
    }

    fn unit(text: &str, category: impl Into<Option<Category>>) -> (String, Option<Category>) {
        (text.to_owned(), category.into())
    }

    /// The units read from a page with a title, this line under it and
    /// music below.
    fn read_line(line: &str) -> Vec<(String, Option<Category>)> {
        sheet().title().left(line, 100.0, 10.0).music(250.0).units()
    }

    #[test]
    fn a_page_without_text_says_nothing() {
        assert_eq!(read(&PageChars::default()), Header::default());
        assert_eq!(sheet().music(100.0).read(), Header::default());
    }

    #[test]
    fn the_title_is_the_largest_text_and_is_not_a_unit() {
        let page = sheet()
            .left("Lanterns of the Sea", 20.0, 9.0)
            .title()
            .right("Corin Ashby", 90.0, 11.0)
            .music(200.0);
        let header = page.read();
        let title = header.title.unwrap();
        assert_eq!(
            (title.text.as_str(), title.confidence),
            ("Lanterns of Avel", 0.9)
        );
        assert_eq!(units(&page.read()), [unit("Corin Ashby", Composer)]);
    }

    #[test]
    fn a_title_hardly_larger_than_other_text_is_less_sure() {
        let page = sheet().title().centred("Nocturne in Grey", 90.0, 21.0);
        let title = page.read().title.unwrap();
        assert_eq!(
            (title.text.as_str(), title.confidence),
            ("Lanterns of Avel", 0.5)
        );
        assert_eq!(page.units(), [unit("Nocturne in Grey", Work)]);
    }

    #[test]
    fn a_title_on_consecutive_lines_of_its_size_is_joined() {
        let page = sheet()
            .centred("Lanterns of", 50.0, 24.0)
            .centred("Avel", 80.0, 24.0)
            .centred("Far Below", 200.0, 24.0);
        assert_eq!(page.read().title.unwrap().text, "Lanterns of Avel");
    }

    #[test]
    fn a_title_may_name_the_work_it_comes_from() {
        for title in [
            "Breeze Song (from Lanterns of Avel)",
            "“Breeze Song” From Lanterns of Avel",
            "Breeze Song [de Lanterns of Avel]",
        ] {
            let page = sheet().centred(title, 50.0, 24.0).music(200.0);
            let header = page.read();
            assert_eq!(
                header.title.as_ref().unwrap().text,
                "Breeze Song",
                "{title}"
            );
            assert_eq!(units(&header), [unit("Lanterns of Avel", Work)], "{title}");
        }
    }

    #[test]
    fn the_title_is_never_a_copyright_a_direction_a_credit_or_a_life() {
        let page = sheet()
            .title()
            .left("© 2020 Corin Ashby", 100.0, 30.0)
            .left("Music by Alma Verdel", 140.0, 30.0)
            .left("Alma Verdel (1885-1944)", 180.0, 30.0)
            .left("Moderato", 220.0, 30.0)
            .left("with feeling", 260.0, 30.0)
            .left("A", 270.0, 30.0)
            .left("I.", 300.0, 30.0)
            .music(340.0);
        assert_eq!(page.read().title.unwrap().text, "Lanterns of Avel");
    }

    #[test]
    fn tunings_are_named_the_usual_way() {
        for (line, tuning) in [
            ("Drop D tuning", "Drop D"),
            ("Dropped C# tuning", "Drop C#"),
            ("drop db", "Drop Db"),
            ("Open G", "Open G"),
            ("Tune down 1/2 step", "Half Step Down"),
            ("Half-step down", "Half Step Down"),
            ("Tuning: down a whole step", "Whole Step Down"),
            ("Whole step down", "Whole Step Down"),
            ("Tuning: DADGAD", "DADGAD"),
            ("DADGBE", "Drop D"),
            ("6 = D", "Drop D"),
        ] {
            assert_eq!(read_line(line), [unit(tuning, Tuning)], "{line}");
        }
    }

    #[test]
    fn standard_tuning_and_several_retuned_strings_are_no_tuning() {
        for line in ["EADGBE", "Standard tuning", "6 = D 5 = G"] {
            assert_eq!(read_line(line), [], "{line}");
        }
    }

    #[test]
    fn the_capo_keeps_its_fret() {
        for (line, capo) in [
            ("Capo 3", "Capo 3"),
            ("Capo fret 02", "Capo 2"),
            ("capo. III", "Capo 3"),
            ("Cejilla en 5", "Capo 5"),
            ("Capodastre case X", "Capo 10"),
        ] {
            assert_eq!(read_line(line), [unit(capo, Capo)], "{line}");
        }
        assert_eq!(read_line("Capo XX"), []);
    }

    #[test]
    fn tunings_and_capo_are_read_in_the_top_two_fifths_of_a_page_with_music() {
        let page = sheet().title().music(100.0).left("Capo 3", 300.0, 10.0);
        assert_eq!(page.units(), [unit("Capo 3", Capo)]);
        let page = sheet().title().music(100.0).left("Capo 3", 360.0, 10.0);
        assert_eq!(page.units(), []);
        let cover = sheet().title().left("Capo 3", 700.0, 10.0);
        assert_eq!(cover.units(), [unit("Capo 3", Capo)]);
    }

    #[test]
    fn markers_give_the_role_of_the_names_after_them() {
        for (line, category) in [
            ("Music by Alma Verdel", Composer),
            ("Composed by Alma Verdel", Composer),
            ("Arranged for classical guitar by Alma Verdel", Arranger),
            ("arr. Alma Verdel", Arranger),
            ("Lyrics by Alma Verdel", Lyricist),
            ("Tabbed by Alma Verdel", Transcriber),
            ("Arrangé par Alma Verdel", Arranger),
            ("Musique de Alma Verdel", Composer),
            ("Paroles : Alma Verdel", Lyricist),
            ("Arreglo de Alma Verdel", Arranger),
            ("Compositor: Alma Verdel", Composer),
            ("Transcrito por Alma Verdel", Transcriber),
            ("Musik von Alma Verdel", Composer),
            ("Bearbeitung: Alma Verdel", Arranger),
            ("Musica di Alma Verdel", Composer),
            ("Arrangiamento di Alma Verdel", Arranger),
            ("Arranjo de Alma Verdel", Arranger),
        ] {
            assert_eq!(read_line(line), [unit("Alma Verdel", category)], "{line}");
        }
        let line = sheet().title().left("Music by Alma Verdel", 100.0, 10.0);
        assert_eq!(line.confidence("Alma Verdel"), 0.9);
    }

    #[test]
    fn a_line_may_hold_several_markers() {
        assert_eq!(
            read_line("Music by Alma Verdel - arr. by Corin Ashby"),
            [unit("Alma Verdel", Composer), unit("Corin Ashby", Arranger)]
        );
        assert_eq!(
            read_line("Words and music by Alma Verdel"),
            [unit("Alma Verdel", Composer)]
        );
    }

    #[test]
    fn lists_of_names_are_split() {
        assert_eq!(
            read_line("Music by Alma Verdel & Corin Ashby / Tessa Nyquist"),
            [
                unit("Alma Verdel", Composer),
                unit("Corin Ashby", Composer),
                unit("Tessa Nyquist", Composer)
            ]
        );
        for line in [
            "Musique de Alma Verdel et Corin Ashby",
            "Música: Alma Verdel y Corin Ashby",
            "Musik von Alma Verdel und Corin Ashby",
            "Arranged by Alma Verdel, Corin Ashby",
            "Arranged by Alma Verdel and Corin Ashby",
        ] {
            let names: Vec<_> = read_line(line).into_iter().map(|u| u.0).collect();
            assert_eq!(names, ["Alma Verdel", "Corin Ashby"], "{line}");
        }
    }

    #[test]
    fn a_marker_ending_a_line_applies_to_the_lines_under_it_in_its_column() {
        let page = sheet()
            .title()
            .left("Arranged for guitar by", 100.0, 10.0)
            .left("Alma Verdel", 113.0, 10.0)
            .right("Tessa Nyquist", 113.0, 10.0)
            .left("Odile Marsh", 160.0, 10.0)
            .music(250.0);
        assert_eq!(
            page.units(),
            [
                unit("Alma Verdel", Arranger),
                unit("Tessa Nyquist", Composer),
                unit("Odile Marsh", None)
            ]
        );
        assert_eq!(page.confidence("Alma Verdel"), 0.85);
    }

    #[test]
    fn names_waiting_for_a_marker_may_come_before_another_marker() {
        let page = sheet()
            .title()
            .left("Music by", 100.0, 10.0)
            .left("Alma Verdel, arr. Corin Ashby", 113.0, 10.0)
            .music(250.0);
        assert_eq!(
            page.units(),
            [unit("Alma Verdel", Composer), unit("Corin Ashby", Arranger)]
        );
    }

    #[test]
    fn a_list_of_names_may_go_on_under_its_marker() {
        let page = sheet()
            .title()
            .left("Music by", 87.0, 10.0)
            .left("Alma Verdel,", 100.0, 10.0)
            .left("Corin Ashby &", 113.0, 10.0)
            .left("Main Theme: Tessa Nyquist", 126.0, 10.0)
            .music(250.0);
        assert_eq!(
            page.units(),
            [
                unit("Alma Verdel", Composer),
                unit("Corin Ashby", Composer),
                unit("Tessa Nyquist", Composer)
            ]
        );
    }

    #[test]
    fn by_alone_names_a_composer() {
        assert_eq!(read_line("by Alma Verdel"), [unit("Alma Verdel", Composer)]);
        let page = sheet()
            .title()
            .left("by", 100.0, 10.0)
            .left("Alma Verdel", 113.0, 10.0);
        assert_eq!(page.units(), [unit("Alma Verdel", Composer)]);
    }

    #[test]
    fn a_name_with_the_years_of_a_life_is_a_composer() {
        assert_eq!(
            read_line("Alma Verdel (1885-1944)"),
            [unit("Alma Verdel", Composer)]
        );
        assert_eq!(
            read_line("Alma Verdel (c. 1885–)"),
            [unit("Alma Verdel", Composer)]
        );
    }

    #[test]
    fn works_are_told_by_from_and_ost() {
        assert_eq!(
            read_line("From Lanterns of Avel"),
            [unit("Lanterns of Avel", Work)]
        );
        assert_eq!(
            read_line("Lanterns of Avel OST"),
            [unit("Lanterns of Avel", Work)]
        );
        let page =
            sheet()
                .title()
                .left("From the game", 100.0, 10.0)
                .left("Echoes of Avel", 113.0, 10.0);
        assert_eq!(page.units(), [unit("Echoes of Avel", Work)]);
        assert_eq!(page.confidence("Echoes of Avel"), 0.85);
    }

    #[test]
    fn unmarked_lines_are_read_by_their_place() {
        let page = sheet()
            .title()
            .right("Alma Verdel", 90.0, 10.0)
            .right("Verdel", 105.0, 10.0)
            .centred("Nocturne in Grey", 120.0, 10.0)
            .centred("Corin Ashby", 135.0, 10.0)
            .left("Tessa Nyquist", 150.0, 10.0)
            .left("Lanterns of the Sea", 165.0, 10.0)
            .music(250.0);
        assert_eq!(
            page.units(),
            [
                unit("Alma Verdel", Composer),
                unit("Verdel", None),
                unit("Nocturne in Grey", Work),
                unit("Corin Ashby", None),
                unit("Tessa Nyquist", None)
            ]
        );
        let confidences = ["Alma Verdel", "Verdel", "Nocturne in Grey", "Corin Ashby"]
            .map(|text| page.confidence(text));
        assert_eq!(confidences, [0.6, 0.35, 0.5, 0.5]);
        assert_eq!(page.confidence("Tessa Nyquist"), 0.35);
    }

    #[test]
    fn a_labelled_name_has_no_category() {
        assert_eq!(
            read_line("Guitar: Alma Verdel"),
            [unit("Alma Verdel", None)]
        );
    }

    #[test]
    fn credits_are_read_above_the_first_system_of_music() {
        let page = sheet()
            .title()
            .music(150.0)
            .right("Alma Verdel", 180.0, 10.0);
        assert_eq!(page.units(), []);
        let page = sheet()
            .title()
            .right("Alma Verdel", 300.0, 10.0)
            .right("Corin Ashby", 400.0, 10.0)
            .music(500.0);
        assert_eq!(page.units(), [unit("Alma Verdel", Composer)]);
        let cover = sheet().title().right("Alma Verdel", 700.0, 10.0);
        assert_eq!(cover.units(), [unit("Alma Verdel", Composer)]);
    }

    #[test]
    fn the_very_top_of_the_page_is_always_read() {
        let page = sheet().music(20.0).right("Alma Verdel", 80.0, 10.0).title();
        assert_eq!(page.units(), [unit("Alma Verdel", Composer)]);
    }

    #[test]
    fn noise_is_never_a_unit() {
        for line in [
            "© 2021 Alma Verdel",
            "Copyright Alma Verdel",
            "All Rights Reserved",
            "www.example.org",
            "Published by Avel Music Inc.",
            "Op. 12",
            "Am7 G/B",
            "C IV",
            "q = 120",
            "120 bpm",
            "Moderato",
            "Let ring",
            "let ring",
            "Classical Guitar",
            "Guitar 1",
            "Dedicated to Alma Verdel",
            "For Alma Verdel",
            "Arranged for Guitar Duo",
            "Page 2",
            "(Track 1)",
            "Sheet Music",
            "Ab",
            "One Two Three Four Five Six Seven Eight Nine Ten Eleven",
        ] {
            let page = sheet().title().right(line, 100.0, 10.0).music(250.0);
            assert_eq!(page.units(), [], "{line}");
        }
    }

    #[test]
    fn text_is_cleaned() {
        assert_eq!(
            read_line("Music by ALMA VAN DER VERDEL-ASHBY"),
            [unit("Alma van der Verdel-Ashby", Composer)]
        );
        assert_eq!(read_line("Music by VELDT"), [unit("VELDT", Composer)]);
        assert_eq!(
            read_line("Music by Alma D’Verdel"),
            [unit("Alma D'Verdel", Composer)]
        );
        assert_eq!(
            sheet()
                .title()
                .centred("~ “Echoes of Avel” ~", 100.0, 10.0)
                .units(),
            [unit("Echoes of Avel", Work)]
        );
        assert_eq!(
            sheet()
                .title()
                .centred("(Echoes of Avel)", 100.0, 10.0)
                .units(),
            [unit("Echoes of Avel", Work)]
        );
        let shouted = sheet().centred("LANTERNS OF THE AVEL", 50.0, 24.0);
        assert_eq!(shouted.read().title.unwrap().text, "Lanterns of the Avel");
    }

    #[test]
    fn a_unit_read_twice_is_kept_once_at_its_highest_confidence() {
        let page = sheet().title().right("Alma Verdel", 90.0, 10.0).left(
            "Music by Alma Verdel",
            120.0,
            10.0,
        );
        assert_eq!(page.units(), [unit("Alma Verdel", Composer)]);
        assert_eq!(page.confidence("Alma Verdel"), 0.9);
    }

    #[test]
    fn a_unit_less_sure_than_the_title_with_its_text_is_left_out() {
        let page = sheet()
            .title()
            .left("Lanterns of Avel", 100.0, 10.0)
            .left("Tessa Nyquist", 130.0, 10.0)
            .left("Lanterns Of Avel", 160.0, 10.0);
        assert_eq!(page.units(), [unit("Tessa Nyquist", None)]);
    }
}
