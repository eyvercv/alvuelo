//! Alvuelo's interface, drawn natively: the overlay (`overlay`) and the main
//! window. The main window lives on its own thread and only exists while it is
//! open, so a closed window costs nothing.

mod anim;
mod app;
mod demo;
mod glass;
mod hub;
mod i18n;
mod languages;
pub mod log_lines;
mod notice_text;
mod onboarding;
pub mod overlay;
mod pages;
mod shortcut_field;
mod theme;
mod try_it;
mod update;
mod whats_new;
mod widgets;

pub use i18n::set_language;

use crate::settings::get_settings;
use eframe::egui;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Listener};

static CONTEXT: Mutex<Option<egui::Context>> = Mutex::new(None);
static OPEN: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
static INBOX: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// The model to switch to once its download ends. Kept here so it still
/// happens with the window closed.
pub static WANTED_MODEL: Mutex<Option<String>> = Mutex::new(None);

const EVENTS: &[&str] = &[
    "model-state-changed",
    "theme-changed",
    "recording-state-event",
    "transcription-complete-event",
    "notices-changed",
    "history-update-payload",
    "transcription-job",
    "hook-keys-event",
    "models-updated",
    "model-download-progress",
    "model-verification-started",
    "model-verification-completed",
    "model-download-complete",
    "model-download-cancelled",
    "model-download-failed",
    "model-deleted",
    "check-for-updates",
];

pub fn init(app: &AppHandle) {
    let settings = get_settings(app);
    i18n::set_language(&settings.app_language);
    overlay::init(app);

    for name in EVENTS {
        app.listen(*name, move |event| post(name, event.payload().to_owned()));
    }
    let handle = app.clone();
    app.listen("model-download-complete", move |event| {
        let Ok(id) = serde_json::from_str::<String>(event.payload()) else {
            return;
        };
        if WANTED_MODEL.lock().unwrap().take_if(|w| *w == id).is_some() {
            hub::switch_model(&handle, id);
        }
    });

    let (sender, receiver) = channel();
    let _ = OPEN.set(Mutex::new(sender));
    let handle = app.clone();
    // winit's event loop stays with the thread that made it, so every opening
    // of the window has to happen here.
    std::thread::Builder::new()
        .name("window".into())
        .spawn(move || {
            while receiver.recv().is_ok() {
                while receiver.try_recv().is_ok() {}
                INBOX.lock().unwrap().clear();
                if let Err(error) = app::run(&handle) {
                    log::error!("The window could not open: {error}");
                }
                *CONTEXT.lock().unwrap() = None;
                if !crate::tray::tray_enabled_for(&handle) {
                    handle.exit(0);
                }
            }
        })
        .expect("window thread");

    if settings.onboarding_completed {
        let handle = app.clone();
        std::thread::spawn(move || start_input(&handle));
    }
}

/// Turns on typing and the global shortcuts. Safe to call again.
pub fn start_input(app: &AppHandle) {
    if let Err(error) = crate::commands::initialize_enigo(app.clone()) {
        log::error!("Typing is not available: {error}");
    }
    if let Err(error) = crate::commands::initialize_shortcuts(app.clone()) {
        log::error!("Shortcuts are not available: {error}");
    }
}

pub fn show_main_window(_app: &AppHandle) {
    if let Some(ctx) = CONTEXT.lock().unwrap().as_ref() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
        return;
    }
    if let Some(open) = OPEN.get() {
        let _ = open.lock().unwrap().send(());
    }
}

/// Hands an event to the window, if there is one.
pub fn post(name: &str, payload: String) {
    let ctx = CONTEXT.lock().unwrap();
    if let Some(ctx) = ctx.as_ref() {
        INBOX.lock().unwrap().push((name.to_owned(), payload));
        ctx.request_repaint();
    }
}

pub fn repaint() {
    if let Some(ctx) = CONTEXT.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
}

/// What the user chose; `System` follows Windows' app colour.
fn is_dark(app: &tauri::AppHandle) -> bool {
    use crate::settings::Theme;
    match crate::settings::get_settings(app).theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => theme::windows_is_dark(),
    }
}
