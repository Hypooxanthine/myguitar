//! Starts myguitar. Window, audio device, desktop and file locations only:
//! excluded from coverage. Everything it calls is tested in the library.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use myguitar::{Action, Backend, Desktop, DiskFiles, LibrarySetup, Saved, View, serve_page};
use myguitar_core::library::{Library, Progress};
use myguitar_core::metronome::{NullPlayer, Player};
use myguitar_core::viewer::{NullPdf, Pdf};
use myguitar_pdf::PdfiumReader;
use tauri::ipc::Channel;
use tauri::{Manager, RunEvent, State, WebviewWindow};

type AppBackend = Backend<Box<dyn Player + Send>, DiskFiles>;
type Shared = Mutex<AppBackend>;
/// The PDF reader, shared by the backend and the page renderer.
type SharedPdf = Arc<dyn Pdf + Send + Sync>;

/// The UI's only entry point: applies one user gesture. Async so that a
/// long import runs off the window's thread, telling its progress to the
/// UI through `progress` as it goes.
#[tauri::command]
async fn dispatch(
    action: Action,
    progress: Channel<Progress>,
    state: State<'_, Shared>,
    window: WebviewWindow,
) -> Result<View, String> {
    let mut backend = lock(&state);
    // A closed UI only misses the progress: the action goes on.
    let mut report = |step| drop(progress.send(step));
    let view = backend
        .dispatch(action, Instant::now(), &mut report)
        .map_err(|error| error.to_string())?;
    if let Some(title) = backend.title_change() {
        window
            .set_title(&title)
            .map_err(|error| error.to_string())?;
    }
    Ok(view)
}

/// A panic while holding the lock leaves the state usable: take it anyway.
fn lock(state: &Shared) -> MutexGuard<'_, AppBackend> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn state_file(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("state.json"))
}

/// The library folder: in Documents, for the user to back it up.
fn library_folder(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().document_dir()?.join("myguitar").join("Library"))
}

/// PDFium, bundled next to the executable; if it cannot load, every Score
/// shows why.
fn pdf_reader(app: &tauri::AppHandle) -> tauri::Result<SharedPdf> {
    let dll = app.path().resource_dir()?.join("pdfium.dll");
    Ok(match PdfiumReader::load(&dll) {
        Ok(reader) => Arc::new(reader),
        Err(reason) => Arc::new(NullPdf { reason }),
    })
}

/// Windows' default applications and file explorer.
struct WindowsDesktop;

impl Desktop for WindowsDesktop {
    fn open(&self, path: &Path) -> Result<(), String> {
        tauri_plugin_opener::open_path(path, None::<&str>).map_err(|error| error.to_string())
    }

    fn reveal(&self, path: &Path) -> Result<(), String> {
        tauri_plugin_opener::reveal_item_in_dir(path).map_err(|error| error.to_string())
    }
}

fn main() {
    let app = tauri::Builder::default()
        // First: a second launch only brings the running window forward,
        // so two processes never write the library at once.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // Score pages for the Viewer. Rendering takes a while: off the
        // window's thread, and without holding the backend.
        .register_asynchronous_uri_scheme_protocol("score", |context, request, responder| {
            let app = context.app_handle().clone();
            std::thread::spawn(move || {
                let find = |id| lock(&app.state::<Shared>()).score_file(id);
                let pdf = app.state::<SharedPdf>();
                responder.respond(serve_page(request.uri(), find, pdf.as_ref()));
            });
        })
        .setup(|app| {
            let saved = Saved::load(&state_file(app.handle())?);
            let (player, error): (Box<dyn Player + Send>, _) =
                match myguitar_audio::open_default_output() {
                    Ok(player) => (Box::new(player), None),
                    Err(error) => (Box::new(NullPlayer), Some(error.to_string())),
                };
            let folder = library_folder(app.handle())?;
            let library = LibrarySetup {
                location: folder.display().to_string(),
                library: Library::open(DiskFiles::new(folder)),
                desktop: Box::new(WindowsDesktop),
            };
            let pdf = pdf_reader(app.handle())?;
            app.manage::<SharedPdf>(pdf.clone());
            let backend = Backend::new(saved, player, error, library, pdf);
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
            let saved = backend.saved();
            if let Err(error) = state_file(app).and_then(|path| Ok(saved.save(&path)?)) {
                eprintln!("could not save the settings: {error}");
            }
        }
    });
}
