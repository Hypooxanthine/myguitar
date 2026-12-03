# Domain core with ports, adapters in separate crates

The workspace has three crates: `core` holds every domain rule and defines traits (ports, such as `Player`) for side effects; `audio` and `app` implement or use them. The UI only maps input to core calls and shows core state. We chose this over a single crate so that rules stay testable without a sound card or a window, the UI toolkit can be replaced, and future tools (sheet music, microphone listening) are added as new `core` modules with their own adapters.

## Considered Options

- **Single crate with modules**: less ceremony, but nothing stops UI or audio code from absorbing domain rules.
- **`Box<dyn Player>` instead of a generic `Metronome<P>`**: would avoid the type parameter, but tests could no longer inspect the concrete test double.
