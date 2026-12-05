# Score headers read by deterministic rules, in their own crate

The Import review suggests tags and a title from the Score header of each PDF. A new pure crate, `crates/score-header`, reads a Score header: its input is the characters of the first page of music (the first of the first three pages that holds music, else page 1) with their position and size, and their font name when known; its output is a title and units of information, each with an optional category (work, composer, arranger, lyricist, transcriber, tuning, capo) and a confidence. It knows nothing of Tags or the Library: `crates/pdf` turns PDFium's characters into its input, and `crates/core` turns its output into Tag suggestions, matching them to existing Tags with the Tag rules it owns, which also keeps the dependencies acyclic. Reading is done by deterministic rules on the layout (font size, position, font name to drop music-font glyphs) and on language markers kept as data ("arr.", "Music by", "Compositor"…), never on names of people or works: the Scores imported over the app's life may look like nothing seen so far. The rules were developed against the user's 549 Scores, measured per source so that one publisher's layout does not dominate, then checked once on public-domain scores never used to tune them; both corpora stay outside the repo.

## Considered Options

- **A module of `crates/core`**: simpler wiring, but this is an algorithm developed and measured on its own, with its own benchmarks and an evaluation harness outside the repo that must call it directly.
- **A trained model** (classifier or neural network over the header's text and layout): a few hundred examples, most from one arranger, are far too few to train without overfitting; it would add a runtime and a model to ship, against a budget of about 20 ms per file, for output that is only ever a suggestion; rules can be explained and tested one by one.
- **Matching only existing Tag names in the text**: 75 % recall and 99 % precision on the user's Library (leave-one-out), but about 6 % with a Library tagged from folder names only, and it can never suggest a new composer, work or tuning.

## Consequences

- A PDF without text yields no characters, hence no suggestions. OCR, if added later, produces the same input (without font names) and needs no change to the crate's interface.
- The confidence of each unit lets the Import review filter suggestions by a relevance level chosen live, without reading the PDFs again.
