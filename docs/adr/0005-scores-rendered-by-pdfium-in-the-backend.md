# Scores rendered by PDFium in the backend, served as images

The Viewer renders Score pages in Rust with PDFium (`pdfium-render`), behind a `Pdf` port defined in `core::viewer` and implemented in `crates/pdf`. The backend owns the Open score and its page, as for every other tool (ADR 0003); the UI shows each page as an `<img>` loaded from a custom `score://` URI protocol, at the size of its area times the device pixel ratio, and asks again after a resize. Rendering happens outside the backend lock, so a heavy page never freezes the UI or the metronome. We chose Rust rendering so that page counts and navigation are validated where the state lives, and so that future pixel work on Scores (compaction, following the music by microphone) stays in tested Rust code. Animations such as smooth or automatic scrolling still belong to the UI, which only receives their settings from the backend.

`pdfium.dll` is loaded at run time: `scripts/fetch-pdfium.ps1` downloads a pinned `bblanchon/pdfium-binaries` release and checks its SHA-256; git ignores the DLL and the MSI bundles it as a resource. Only the tests of `crates/pdf` need it.

## Considered Options

- **The WebView2 built-in PDF viewer** (`<iframe>`): almost no code, but a black box: no control over the page, layout, zoom or scrolling, nothing to test.
- **pdf.js in the UI**: crisp vector rendering and zoom without IPC, but the document would live in the UI, against ADR 0003, and pixel analysis would be written in TypeScript.
- **Images through `dispatch`** (base64 in the view) or a binary command: heavier views, or blobs managed by hand, where an `<img>` on a URI gets loading and caching from the browser.
- **PDFium linked statically, or the DLL committed to git**: building PDFium is heavy, and a 5 MB binary in history is never removed.
