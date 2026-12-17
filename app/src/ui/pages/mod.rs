//! The pages of the main window.

pub mod about;
mod advanced;
mod debug;
pub mod general;
mod history;
pub mod models;
mod postprocess;

use super::{
    hub::{Hub, Page},
    i18n::{find, t, tf},
    shortcut_field::ShortcutField,
    widgets::{self, Icon},
};
use crate::commands::audio::AudioDevice;
use eframe::egui::{self, Ui};
use serde::Serialize;
use tauri::AppHandle;



/// Something only the window can do.
pub enum Request {
    WhatsNew,
    /// A step to look at without changing anything, or the real run.
    Onboarding(Option<super::onboarding::Step>),
}

#[derive(Default)]
pub struct Pages {
    pub shortcut: ShortcutField,
    pub request: Option<Request>,
    general: general::State,
    models: models::State,
    advanced: advanced::State,
    postprocess: postprocess::State,
    history: history::State,
    debug: debug::State,
}

impl Pages {
    pub fn show(&mut self, ui: &mut Ui, hub: &mut Hub) {
        // Entries arrive while other pages are open.
        self.history.follow(hub);
        match hub.page {
            Page::General => general::show(ui, hub, &mut self.general, &mut self.shortcut),
            Page::Models => models::show(ui, hub, &mut self.models),
            Page::Advanced => advanced::show(ui, hub, &mut self.advanced),
            Page::PostProcessing => {
                postprocess::show(ui, hub, &mut self.postprocess, &mut self.shortcut)
            }
            Page::History => history::show(ui, hub, &mut self.history),
            Page::Debug => debug::show(ui, hub, &mut self.debug, &mut self.request),
            Page::About => about::show(ui, hub),
        }
    }
}

/// The name the settings file gives a value, which the setters take as text.
pub fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        _ => String::new(),
    }
}

/// A setting's name: `<key>.label` or `<key>.title`.
pub fn name_of(key: &str) -> &'static str {
    find(&format!("{key}.label"))
        .or_else(|| find(&format!("{key}.title")))
        .unwrap_or_else(|| t(key))
}

fn about_of(key: &str) -> &'static str {
    find(&format!("{key}.description")).unwrap_or("")
}

/// A row for a setting whose texts live under `key`.
pub fn setting<R>(ui: &mut Ui, key: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    widgets::row(ui, name_of(key), about_of(key), control)
}

/// A row with an on/off setting.
pub fn switch(
    ui: &mut Ui,
    hub: &mut Hub,
    on: bool,
    key: &str,
    set: impl FnOnce(AppHandle, bool) -> Result<(), String>,
) {
    if setting(ui, key, |ui| widgets::toggle(ui, on, name_of(key)).clicked()) {
        hub.run(|app| set(app, !on));
    }
}

/// The small button that puts a setting back to its default.
pub fn reset(ui: &mut Ui, key: &str) -> bool {
    let label = tf("common.resetSetting", &[("setting", name_of(key))]);
    widgets::icon_button(ui, Icon::Retry, &label).clicked()
}

/// A microphone or speaker menu. `chosen` is `None` for the system's default.
/// Returns the device picked, as the setters take it.
pub fn device(
    ui: &mut Ui,
    hub: &mut Hub,
    id: &str,
    chosen: Option<&str>,
    input: bool,
) -> Option<String> {
    let key = if input { "microphones" } else { "speakers" };
    // Plugging one in should show up without reopening the window.
    let stale = egui::Id::unique((key, "read at"));
    let now = ui.input(|i| i.time);
    let read = ui.data(|d| d.get_temp::<f64>(stale));
    if hub.wants(key) || read.is_some_and(|at| now - at > 4.0) {
        ui.data_mut(|d| d.insert_temp(stale, now));
        if input {
            hub.ask(key, |_| crate::commands::audio::get_available_microphones());
        } else {
            hub.ask(key, |_| crate::commands::audio::get_available_output_devices());
        }
    }
    let texts = if input {
        "settings.sound.microphone"
    } else {
        "settings.sound.outputDevice"
    };
    let devices: Vec<AudioDevice> = hub.answer(key).unwrap_or_default();
    let current = chosen.unwrap_or("default").to_owned();
    let mut options: Vec<(String, String)> = devices
        .into_iter()
        .map(|d| {
            let value = if d.is_default { "default".into() } else { d.name.clone() };
            (value, d.name)
        })
        .collect();
    let shown = match options.iter().find(|(value, _)| *value == current) {
        Some((_, name)) => name.clone(),
        None if options.is_empty() => t(&format!("{texts}.loading")).to_owned(),
        // Unplugged: keep saying which one it is.
        None => current.clone(),
    };
    options.dedup_by(|a, b| a.0 == b.0);
    widgets::select_labeled(ui, id, &shown, Some(&current), &options)
}
