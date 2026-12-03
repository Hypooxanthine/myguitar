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

## Commands

- Run: `cargo run -p myguitar`
- Test: `cargo test --workspace`
- All checks (format, clippy, tests, coverage >= 90%): `powershell -File scripts/check.ps1`. Run it before every commit.

## Quality

- Work test-first (TDD) whenever possible.
- Line coverage: 90% minimum. Only hardware glue is excluded (`app/src/main.rs`, `audio/src/output.rs`): keep it thin.
- Unit tests sit next to the code (`#[cfg(test)]`); UI tests drive the app through `egui_kittest` in `crates/app/tests`.
- Never sacrifice input validation, error handling, security or accessibility.

## Working style

- Write everything in English: code, comments, docs, UI text, commits. Talk to the user in French.
- The user is a developer interested in Rust: explain notable choices.
- Make the smallest change that fully solves the request.
- Commit in small steps; every commit builds and passes `scripts/check.ps1`.
- Report what was not done or not verified.

## Documentation and skills

- `GLOSSARY.md`: domain vocabulary, no implementation details.
- `docs/adr/NNNN-title.md`: decisions that are hard to reverse, surprising and the result of a real trade-off.
- Project skills: `.claude/skills/`.
