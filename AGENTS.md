# AGENTS.md

## Project

`myguitar` gathers personal tools for guitar practice.

- Desktop application, Windows only for now.
- Single user, local data, no synchronization.
- Hardware: acoustic guitar, stand microphone, wired listening.
- In progress: the metronome, alone.
- Later: sheet music library and viewer, PDF sheet compaction, image to PDF conversion, microphone listening. Do not implement any of these yet.

## Technical

- Rust is the main language; UI with `egui`. Other technologies are welcome when the project benefits.
- Rely on proven libraries.
- Cargo workspace, one executable:
  - `crates/core`: pure domain logic, one module per tool. Side effects go through traits defined here.
  - `crates/audio`: sound output.
  - `crates/app`: `egui` UI and persistence, no domain rules.

## Quality

- Work test-first (TDD) whenever possible.
- Line coverage: 90% minimum.
- Never sacrifice input validation, error handling, security or accessibility.

## Working style

- Write everything in English: code, comments, docs, UI text, commits. Talk to the user in French.
- The user is a developer interested in Rust: explain notable choices.
- Make the smallest change that fully solves the request.
- Report what was not done or not verified.

## Documentation and skills

- `GLOSSARY.md`: domain vocabulary, no implementation details.
- `docs/adr/NNNN-title.md`: decisions that are hard to reverse, surprising and the result of a real trade-off.
- Project skills: `.claude/skills/`.
