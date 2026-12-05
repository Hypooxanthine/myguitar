# Saved files carry a version and migrate step by step

Every JSON file myguitar saves (`library.json`, `state.json`, `window.json`) carries a `version` number. On reading, a file of an older version is migrated one version at a time up to the current one, each step a pure function from one JSON shape to the next, tested on its own; a file of a newer version (an older myguitar meeting newer data) is refused rather than guessed at. The first migration, `library.json` 1 to 2, turns each Score's Pages shown (One or Two pages, odd or even on the left) into Pages per spread and a First page of music, and finds the First page of music in the PDF of each Score that never had Pages shown set.

## Considered Options

- **Refuse any other version** (what `library.json` did at version 1): safe, but every change of format would lock the user out of their Library.
- **Fall back to defaults**, as `state.json` and `window.json` do for a value that is missing or corrupt: fine for a window position, not for per-Score settings the user chose one by one.
- **Read old fields forever with serde defaults and aliases**: no version needed, but every past format stays alive in the current types, and a change of meaning, as from Odd or Even on the left to a First page of music, cannot be expressed this way.

## Consequences

- Within a version, `state.json` and `window.json` still read a missing or corrupt value as its default: the version only decides which migrations run.
- A migration may need more than the JSON, as the 1 to 2 step needs to read PDFs: such steps take what they need as a parameter, and run once, at the first launch after the update.
