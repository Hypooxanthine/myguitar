//! Starts myguitar. Window, audio device, desktop and file locations only:
//! excluded from coverage. Everything it calls is tested in the library.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use myguitar::{
    Action, Backend, Change, Desktop, DiskFiles, Frame, LibrarySetup, Placement, Saved, Seen,
    Tracker, View, serve_page,
};
use myguitar_core::library::{Library, Progress};
use myguitar_core::metronome::{NullPlayer, Player};
use myguitar_core::viewer::{NullPdf, Pdf};
use myguitar_pdf::PdfiumReader;
use tauri::ipc::Channel;
use tauri::{
    Manager, Monitor, PhysicalPosition, PhysicalSize, RunEvent, State, WebviewWindow, WindowEvent,
};

type AppBackend = Backend<Box<dyn Player + Send>, DiskFiles>;
type Shared = Mutex<AppBackend>;
/// The PDF reader, shared by the backend and the page renderer.
type SharedPdf = Arc<dyn Pdf + Send + Sync>;
/// Follows the main window, to reopen it as it was.
type SharedTracker = Mutex<Tracker>;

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

fn window_file(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("window.json"))
}

/// What the window looks like now: outer position, inner size, as the
/// window system restores them.
fn seen(window: &WebviewWindow) -> tauri::Result<Seen> {
    let position = window.outer_position()?;
    let size = window.inner_size()?;
    Ok(Seen {
        frame: Frame {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        },
        maximized: window.is_maximized()?,
        minimized: window.is_minimized()?,
        fullscreen: window.is_fullscreen()?,
    })
}

fn frame(monitor: &Monitor) -> Frame {
    let (position, size) = (monitor.position(), monitor.size());
    Frame {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    }
}

/// Puts the window back as it was saved, then shows it: hidden until then,
/// it never jumps. Out of reach on today's screens, it keeps its size but
/// goes to the middle of the main screen.
fn restore_window(window: &WebviewWindow, saved: Option<Placement>) -> tauri::Result<()> {
    if let Some(placement) = saved {
        let screens: Vec<Frame> = window.available_monitors()?.iter().map(frame).collect();
        let Frame {
            x,
            y,
            width,
            height,
        } = placement.frame;
        let reachable = placement.is_reachable(&screens);
        // Position first: on a screen with another scale, the size follows.
        if reachable {
            window.set_position(PhysicalPosition::new(x, y))?;
        }
        window.set_size(PhysicalSize::new(width, height))?;
        if !reachable {
            window.center()?;
        }
        if placement.maximized {
            window.maximize()?;
        }
    }
    window.show()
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
            // Before the Library: migrating it may read the Scores' PDFs.
            let pdf = pdf_reader(app.handle())?;
            let library = LibrarySetup {
                location: folder.display().to_string(),
                library: Library::open(DiskFiles::new(folder), pdf.as_ref()),
                desktop: Box::new(WindowsDesktop),
            };
            app.manage::<SharedPdf>(pdf.clone());
            let backend = Backend::new(saved, player, error, library, pdf);
            app.manage::<Shared>(Mutex::new(backend));
            let window = app
                .get_webview_window("main")
                .ok_or("the main window is missing")?;
            let placement = Placement::load(&window_file(app.handle())?);
            app.manage::<SharedTracker>(Mutex::new(Tracker::new(placement)));
            let watched = window.clone();
            window.on_window_event(move |event| {
                let change = match event {
                    WindowEvent::Moved(_) => Change::Moved,
                    WindowEvent::Resized(_) => Change::Resized,
                    _ => return,
                };
                if let Ok(now) = seen(&watched) {
                    let state = watched.state::<SharedTracker>();
                    let mut tracker = state.lock().unwrap_or_else(PoisonError::into_inner);
                    tracker.observe(change, now);
                }
            });
            restore_window(&window, placement)?;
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
            let placement = app
                .state::<SharedTracker>()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .placement();
            if let Some(placement) = placement
                && let Err(error) = window_file(app).and_then(|path| Ok(placement.save(&path)?))
            {
                eprintln!("could not save the window: {error}");
            }
        }
    });
}
