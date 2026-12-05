//! Language markers and noise, as data: words, never names of people or
//! works. English, French, Spanish, German, Italian and Portuguese.

use std::sync::LazyLock;

use fancy_regex::Regex;

use crate::Category;

/// Compiles a pattern of this module.
pub(crate) fn pattern(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// The markers that introduce the role of the names after them.
const MARKERS: [(Category, &[&str]); 4] = [
    (
        Category::Arranger,
        &[
            r"arranged\s+(?:for\s+(?:solo\s+)?(?:classical\s+)?guitar\s+)?by",
            r"(?:guitar\s+)?(?:tab\s+)?arrangement\s*(?:by|:)?",
            r"arr(?:\.|:)\s*(?:by)?",
            r"arr\s+by",
            r"arranger\s*:",
            r"adapted\s+by",
            r"adaptation\s*(?:by|:)",
            r"rev\.",
            r"arreglo(?:\s+(?:para\s+)?guitarra)?\s*(?:de|por|:)?",
            r"versi[oó]n(?:\s+para\s+guitarra)?\s*(?:de|por|:)",
            r"arrang[ée]e?\s+par",
            r"arrangement\s*:",
            r"bearbeitung\s*(?:von|:)?",
            r"arrangiamento\s*(?:di|:)?",
            r"arranjo\s*(?:de|:)?",
            r"guitar\s+arrangement\s*(?:by|:)?",
        ],
    ),
    (
        Category::Composer,
        &[
            r"music\s*(?:by|:)",
            r"composed\s+by",
            r"composer\s*:",
            r"compositor\s*:?",
            r"comp\.",
            r"musique\s*(?:de|:)",
            r"compos[ée]e?\s+par",
            r"musik\s*(?:von|:)",
            r"komponist\s*:",
            r"musica\s*(?:di|de|:)",
            r"m[uú]sica\s*(?:de|:)",
            r"original\s*:",
            r"written\s+by",
        ],
    ),
    (
        Category::Lyricist,
        &[
            r"lyrics\s*(?:by|:)",
            r"words\s*(?:by|:)",
            r"lyricist\s*:",
            r"letra\s*(?:de|:)",
            r"paroles\s*(?:de|:)",
            r"text\s*(?:von|:)",
            r"testo\s*(?:di|:)",
        ],
    ),
    (
        Category::Transcriber,
        &[
            r"tabbed\s+by",
            r"tab\s+by",
            r"transcribed\s+by",
            r"transcription\s*(?:by|:)",
            r"transcrit\s+par",
            r"transcrito\s+por",
            r"transcripci[oó]n\s*(?:de|:)",
        ],
    ),
];

/// Each role with the pattern of its markers: a marker stands alone, and
/// is followed by a space, the end, a letter, a quote or a colon.
pub(crate) static MARKER_PATTERNS: LazyLock<Vec<(Category, Regex)>> = LazyLock::new(|| {
    MARKERS
        .iter()
        .map(|(role, markers)| {
            let any = markers.join("|");
            (
                *role,
                pattern(&format!(r#"(?i)(?<!\w)(?:{any})(?=\s|$|[A-Z"':])"#)),
            )
        })
        .collect()
});

/// "by" in each language, alone or before names.
pub(crate) const BY: &str = r"(?i:by|par|por|von|di)";

/// What introduces the work a Score comes from: "From X".
pub(crate) static WORK_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"^(?i:from|de\s+la\s+pel[ií]cula|from\s+the\s+(?:game|film|movie|anime|series)|aus|tir[ée]\s+de|de)\s*:?\s+(["'(~]?[A-Z0-9].+)$"#,
    )
});

/// The same, alone on its line: the work is on the next one.
pub(crate) static WORK_PREFIX_ALONE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(?i:from|de la pel[ií]cula|from the (?:game|film|movie|anime|series))\s*:?$")
});

/// What follows the work a Score comes from: "X OST".
pub(crate) static WORK_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(.+?)\s+(?:OST|O\.S\.T\.|soundtrack)$"));

/// A title naming its work: "T (from X)".
pub(crate) static FROM_IN_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)^(.+?)\s*[(\[]\s*(?:from|de|aus|tir[ée] de)\s+(.+?)\s*[)\]]\s*$")
});

/// A title naming its work: `"T" From X`.
pub(crate) static QUOTED_FROM: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?i)^"(.+?)"\s*(?:from|de)\s+(.+)$"#));

/// A dedication: never a credit.
pub(crate) static DEDICATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?i:dedicated\s+to|for|à|para|für)\s+(.+)$"));

/// The words that name the capo, and its fret.
pub(crate) static CAPO: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:capo|cejilla|capotasto|kapodaster|capodastre)\.?\s*(?:on|en|fret|case|traste|bund|tasto)?\s*(\d{1,2}|[IVX]{1,4})\b",
    )
});

/// A retuned string: "6 = D".
pub(crate) static RETUNE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?<!\w)([1-6])\s*[-=]\s*([A-G][#b]?)(?![\w#])"));

/// Tunings, and how each is named.
pub(crate) enum Tuning {
    /// "Drop" and the note matched.
    Drop,
    /// "Open" and the note matched.
    Open,
    HalfStepDown,
    WholeStepDown,
    /// The six notes matched, standard tuning left out.
    Notes,
}

pub(crate) static TUNINGS: LazyLock<Vec<(Tuning, Regex)>> = LazyLock::new(|| {
    vec![
        (
            Tuning::Drop,
            pattern(r"(?i)\bdrop(?:ped)?\s*([A-G](?:#|b)?)(?:\s+tuning)?\b"),
        ),
        (
            Tuning::Open,
            pattern(r"(?i)\bopen\s+([A-G](?:#|b)?)\s*(?:tuning)?\b"),
        ),
        (
            Tuning::HalfStepDown,
            pattern(
                r"(?i)\b(?:tune|tuned|tuning)\b[^.]*?\bdown\b[^.]*?\b(?:1/2|half|a\s+half)[ -]?step\b|\bhalf[ -]step\s+down\b|\b(?:1/2|half)[ -]?step\s+down\b",
            ),
        ),
        (
            Tuning::WholeStepDown,
            pattern(
                r"(?i)\b(?:tune|tuned|tuning)\b[^.]*?\bdown\b[^.]*?\bwhole[ -]?step\b|\bwhole[ -]step\s+down\b",
            ),
        ),
        (
            Tuning::Notes,
            pattern(r"(?<![\w#])((?:[A-G][#b]?){6})(?![\w#])"),
        ),
    ]
});

/// Text that is never a unit: copyright, licences, links, publishers,
/// catalogue numbers, page numbers, export marks, instrument names...
pub(crate) static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)©|\bcopyright\b|\ball rights\b|\breserved\b|\bpublish|\blicen[cs]e|\bauthori[sz]ed\b|\bpermission\b|\binternational\b|",
        r"\bwww\.|https?:|\.com\b|@|\bpage\s*\d|\(track\s*\d+\)|^\s*(?:for\s+)?(?:solo\s+)?(?:classical\s+)?guitar\s*$|",
        r"\b(?:inc|ltd|llc|corp|gmbh)\b\.?|\bmusic\s+(?:co|publishing|group)\b|\b(?:bwv|op|no|hob|k)\.?\s*\d|",
        r"standard\s+tuning|^t$|^a$|^b$|\btab\b\s*$|sheet music|partition|tablature|",
        r"^\s*(?:solo\s+|classical\s+|acoustic\s+)?(?:guitar|gtr|guit)\.?\s*(?:\d+|[IV]+|duo|trio|quartet)?\s*$|",
        r"^\s*(?:arranged|transcribed|written)\s+for\b(?!.*\bby\b)|",
        r"^\s*[A-C]\s*[IVX]{1,4}\s*$",
    ))
});

/// What a title never is: copyright and links.
pub(crate) static COPYRIGHT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)©|copyright|all rights|www\.|https?:|\.com|@|licen[cs]e|authori[sz]ed")
});

/// A tempo mark: "q = 120", "120 bpm".
pub(crate) static TEMPO: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(?:[qhe]\.?\s*)?=|^\d+\s*bpm\b"));

/// A tempo mark inside a line, to take out of it.
pub(crate) static TEMPO_INSIDE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?:\b[qhe]\.?\s*)?=\s*\d+\S*"));

/// Playing directions: tempo, expression, sections.
pub(crate) static DIRECTION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)^(?:tempo|a tempo|swing|swung|rubato|moderato|andante|andantino|allegro|allegretto|adagio|presto|",
        r"prestissimo|largo|lento|legato|staccato|let ring|palm mute|fine|coda|to coda|intro|verse|chorus|",
        r"strum|strummed|simile|tremolo|freely|dolce|espressivo|moderate|moderately|vivace|maestoso|slow|",
        r"slowly|fast|play|repeat|pista|rit\.|rall\.|accel\.|cresc\.|dim\.|nat\.|art\.|harm\.|p\.m\.?|d\.s\.|d\.c\.)(?=\W|$)",
    ))
});

/// A name and the years of a life: "Name (1885-1944)".
pub(crate) static LIFE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(.+?)\s*\(\s*(?:c\.\s*)?\d{4}\s*[-–]\s*(?:\d{4})?\s*\)$"));

/// What separates names in a list.
pub(crate) static NAME_SEPARATOR: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\s*(?:/|,|;|&|\+|\band\b|\by\b|\bet\b|\bund\b|\be\b)\s*"));

/// Small words: never a word of a person's name, and not capitalised in
/// a title.
pub(crate) const SMALL_WORDS: [&str; 20] = [
    "of", "the", "and", "a", "an", "in", "on", "to", "for", "de", "la", "le", "du", "des", "et",
    "y", "is", "with", "from", "at",
];

/// The words left in lower case when ALL-CAPS text is put in title case.
pub(crate) const LOWER_IN_TITLES: [&str; 19] = [
    "of", "the", "and", "a", "an", "in", "on", "to", "for", "de", "la", "le", "du", "des", "et",
    "y", "van", "der", "von",
];

/// A chord name, or a chord quality alone.
pub(crate) static CHORD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"^(?:[A-G][#b]?(?:m|maj|min|dim|aug|sus|add|M)?(?:6|7|9|11|13)?(?:[#b]\d{1,2}|sus\d|add\d|M\d?)*(?:/[A-G][#b]?)?|dim|aug|maj|min|sus\d?)$",
    )
});
