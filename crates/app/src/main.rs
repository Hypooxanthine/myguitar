//! Starts myguitar. Window, audio device and file locations only: excluded
//! from coverage. Everything it calls is tested in the library.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use myguitar::{Action, Backend, Saved, View};
use myguitar_core::metronome::{NullPlayer, Player};
use tauri::{Manager, RunEvent, State, WebviewWindow};

type Shared = Mutex<Backend<Box<dyn Player + Send>>>;

/// The UI's only entry point: applies one user gesture.
#[tauri::command]
fn dispatch(
    action: Action,
    state: State<'_, Shared>,
    window: WebviewWindow,
) -> Result<View, String> {
    let mut backend = lock(&state);
    let view = backend
        .dispatch(action, Instant::now())
        .map_err(|error| error.to_string())?;
    if let Some(title) = backend.title_change() {
        window
            .set_title(&title)
            .map_err(|error| error.to_string())?;
    }
    Ok(view)
}

/// A panic while holding the lock leaves the state usable: take it anyway.
fn lock(state: &Shared) -> MutexGuard<'_, Backend<Box<dyn Player + Send>>> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn state_file(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("state.json"))
}

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let saved = Saved::load(&state_file(app.handle())?);
            let (player, error): (Box<dyn Player + Send>, _) =
                match myguitar_audio::open_default_output() {
                    Ok(player) => (Box::new(player), None),
                    Err(error) => (Box::new(NullPlayer), Some(error.to_string())),
                };
            let backend = Backend::new(saved.settings, saved.layout, player, error);
            app.manage::<Shared>(Mutex::new(backend));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![dispatch])
        .build(tauri::generate_context!())
        .expect("failed to start the application");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            let state = app.state::<Shared>();
            let backend = lock(&state);
            let saved = Saved {
                settings: *backend.metronome().settings(),
                layout: backend.layout(),
            };
            if let Err(error) = state_file(app).and_then(|path| Ok(saved.save(&path)?)) {
                eprintln!("could not save the settings: {error}");
            }
        }
    });
}
