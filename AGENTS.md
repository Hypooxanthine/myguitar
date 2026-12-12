# AGENTS.md

## Project

`myguitar` gathers personal tools for guitar practice.

- Desktop application, Windows only for now.
- Single user, local data, no synchronization.
- Hardware: acoustic guitar, stand microphone, wired listening.
- Done: the metronome.
- In progress: the score library (import, tags, filter). Scores stay opaque PDFs: no conversion to an internal format (see `docs/adr/0004-library-owns-copies-of-scores.md`).
- Done: the score viewer inside myguitar, page by page (issue #1, `docs/adr/0005-scores-rendered-by-pdfium-in-the-backend.md`).
- Done: in the viewer, zoom, Two pages, Page by page or continuous scrolling, Links within a Score (issues #7, #13, #14), the History of Tools and Scores (issue #12), the Autoscroll at a Spread time per Score (issue #29), text Annotations on the pages, with Undo and Redo (issue #34, `docs/adr/0010-annotations-kept-apart-from-the-pdf.md`), and Strokes drawn with the Pen, in a chosen Color and Thickness, and removed with the Eraser (issue #38).
- Next: shape Annotations.
- Later: PDF sheet compaction, image to PDF conversion, microphone listening. Do not implement any of these yet.

## Technical

- Rust is the main language. UI: Svelte 5 + TypeScript in a Tauri v2 WebView (see `docs/adr/0003-tauri-svelte-ui.md`). Other technologies are welcome when the project benefits.
- Rely on proven libraries.
- Cargo workspace, one executable, plus the web UI:
  - `crates/core`: pure domain logic, one module per tool. Side effects go through traits defined here.
  - `crates/audio`: sound output.
  - `crates/pdf`: PDF reading and page rendering with PDFium.
  - `crates/score-header`: pure reading of a Score header (title, credits) from the characters of a page (ADR 0008).
  - `crates/app`: Tauri backend: one `dispatch` command (UI `Action` in, `View` out) and persistence, no domain rules.
  - `ui/`: Svelte UI, built by Vite (`package.json` and configs at the root). It only sends actions and shows views.

## Commands

- Setup, once: `npm install` (needs Node.js LTS), then `powershell -File scripts/fetch-pdfium.ps1` (the PDFium DLL, needed to build the app)
- Run: `npm run tauri dev` (Vite dev server with hot reload, then the app). To drive it and check a change: the `run-app` skill, which backs up and restores the user's data.
- Release build (MSI): `npm run tauri build`
- Test: `cargo test --workspace` and `npm test`
- All checks (format, clippy, types, tests, coverage >= 95% for Rust and for the UI, release build): `powershell -File scripts/check.ps1`. Run it before every commit.

## Quality

- Work test-first (TDD) whenever possible.
- Line coverage: 95% minimum. Only startup and hardware glue is excluded (`app/src/main.rs`, `audio/src/output.rs`, `pdf/src/binding.rs`, `ui/src/main.ts`, `ui/src/platform.ts`): keep it thin.
- Rust unit tests sit next to the code (`#[cfg(test)]`). UI tests (`ui/src/*.test.ts`) use Vitest and Testing Library: drive components by accessible role and name, with a fake `send`.
- Never sacrifice input validation, error handling, security or accessibility.
- Check every user-visible change in the real app, driven with real input: the `run-app` skill. jsdom has no WebView2, layout or OS input. Report what could not be checked there.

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

## Agent skills

### Issue tracker

Issues live in the repo's GitHub Issues (`Hypooxanthine/myguitar`), managed with the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
