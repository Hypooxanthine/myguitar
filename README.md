# myguitar

Personal tools for guitar practice: a desktop application for Windows.

- **Metronome**
- **Score library**: import PDF scores, tag them, filter them.
- **Score viewer**: page by page or continuous scrolling, zoom, two pages side by side, links within a score, autoscroll, and annotations (text, pen strokes) kept apart from the PDF.

One user, local data, no synchronization. The domain vocabulary is in [GLOSSARY.md](GLOSSARY.md).

## Build

Requirements: Windows, [Rust](https://rustup.rs/), [Node.js LTS](https://nodejs.org/).

```powershell
npm install
powershell -File scripts/fetch-pdfium.ps1   # the PDFium DLL the viewer renders pages with
npm run tauri dev                            # run in development, with hot reload
npm run tauri build                          # build the MSI installer
```

## Contributing

- [AGENTS.md](AGENTS.md): architecture, commands, quality rules and working style.
- [docs/adr/](docs/adr/): the decisions behind the design.
- Before every commit: `powershell -File scripts/check.ps1` (format, lints, tests, coverage, release build).
