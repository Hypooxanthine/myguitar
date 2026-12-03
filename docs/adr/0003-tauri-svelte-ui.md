# Web UI in Tauri with Svelte, behind one dispatch command

The UI is a Svelte + TypeScript app (`ui/`, built by Vite) shown by Tauri in a WebView; `crates/app` is the Tauri backend. The UI sends one `Action` per user gesture through a single `dispatch` command and renders the `View` it returns; the backend owns all state, validates every value and saves it to a JSON file on exit. A single command keeps the Tauri glue in `main.rs` to a few lines, while deserialization, dispatch and the view stay in the library, where Rust tests cover them. While playing, the UI asks for a fresh view every 15 ms to move the beat indicator. A long action, such as an import, reports its progress as it goes through a channel passed with every `dispatch`.

## Considered Options

- **egui (eframe)**: what we had. Dropped for a web UI, whose layout, styling and accessibility tooling suit the coming tools (sheet music library and viewer) better.
- **TypeScript without a framework**: fewer dependencies, but views would update the DOM by hand.
- **Leptos (Rust compiled to WASM)**: no Node toolchain, but a younger ecosystem and weaker UI testing.
- **One Tauri command per action**: more glue in the untested `main.rs`, and no gain while actions stay small.
- **Backend events pushing the beat**: smoother, but needs a thread per playback; polling is enough for a visual hint (see ADR 0002).
