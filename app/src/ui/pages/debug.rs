use super::{setting, switch, word, Request};
use crate::commands;
use crate::settings::{update_checks_forced_disabled, LogLevel, SoundTheme};
use crate::shortcut;
use crate::ui::{
    hub::Hub,
    i18n::{t, tf},
    log_lines,
    onboarding::Step,
    theme,
    widgets::{self, Icon, Kind},
};
use eframe::egui::{self, RichText, Ui};
use tauri::AppHandle;

#[derive(Default)]
pub struct State {
    /// The lines on screen while paused.
    paused: Option<Vec<(log::Level, String)>>,
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State, request: &mut Option<Request>) {
    widgets::card(ui, t("settings.debug.title"), |ui| {
        let key = "settings.debug.logLevel";
        let levels = [
            (LogLevel::Error, "Error".to_owned()),
            (LogLevel::Warn, "Warning".to_owned()),
            (LogLevel::Info, "Info".to_owned()),
            (LogLevel::Debug, "Debug".to_owned()),
            (LogLevel::Trace, "Trace".to_owned()),
        ];
        let current = hub.settings.log_level;
        let picked = setting(ui, key, |ui| {
            widgets::select(ui, "log level", &current, &levels)
        });
        if let Some(level) = picked {
            hub.run(|app| commands::set_log_level(app, level));
        }
        screens(ui, request);
        updates(ui, hub);
        sounds(ui, hub);
        numbers(ui, hub);
        switch(
            ui,
            hub,
            hub.settings.reliable_paste,
            "settings.debug.reliablePaste",
            shortcut::change_reliable_paste_setting,
        );
        let on = hub.settings.always_on_microphone;
        let key = "settings.debug.alwaysOnMicrophone";
        if setting(ui, key, |ui| {
            widgets::toggle(ui, on, super::name_of(key)).clicked()
        }) {
            hub.later(move |app| commands::audio::update_microphone_mode(app, !on));
        }
        folder(
            ui,
            hub,
            "settings.debug.logDirectory",
            commands::get_log_dir_path,
            commands::open_log_dir,
        );
        logs(ui, state);
    });
}

/// A folder's path with a button that opens it.
pub fn folder(
    ui: &mut Ui,
    hub: &mut Hub,
    key: &str,
    path: fn(AppHandle) -> Result<String, String>,
    open: fn(AppHandle) -> Result<(), String>,
) {
    let path = path(hub.app.clone()).unwrap_or_default();
    let pressed = setting(ui, key, |ui| {
        let pressed = widgets::icon_button(ui, Icon::Folder, t("common.open")).clicked();
        ui.add(
            egui::Label::new(
                RichText::new(&path)
                    .font(egui::FontId::monospace(11.5))
                    .color(theme::of(ui).muted),
            )
            .truncate(),
        )
        .on_hover_text(&path);
        pressed
    });
    if pressed {
        hub.run(open);
    }
}

fn screens(ui: &mut Ui, request: &mut Option<Request>) {
    let key = "settings.debug.whatsNewPreview";
    let label = t(&format!("{key}.button"));
    if setting(ui, key, |ui| {
        widgets::button(ui, Kind::Plain, label).clicked()
    }) {
        *request = Some(Request::WhatsNew);
    }

    let key = "settings.debug.onboardingPreview";
    let steps = Step::ALL.map(|step| {
        let name = t(&format!("{key}.screens.{}", step.name()));
        (step, name.to_owned())
    });
    let choose = t(&format!("{key}.choose"));
    let picked = setting(ui, key, |ui| {
        widgets::select_labeled(ui, "onboarding step", choose, None, &steps)
    });
    if let Some(step) = picked {
        *request = Some(Request::Onboarding(Some(step)));
    }

    let key = "settings.debug.onboardingRun";
    let label = t(&format!("{key}.button"));
    if setting(ui, key, |ui| {
        widgets::button(ui, Kind::Plain, label).clicked()
    }) {
        *request = Some(Request::Onboarding(None));
    }
}

fn updates(ui: &mut Ui, hub: &mut Hub) {
    let key = "settings.debug.updateChecks";
    if update_checks_forced_disabled() {
        let label = t(&format!("{key}.label"));
        widgets::row(ui, label, t(&format!("{key}.lockedDescription")), |ui| {
            ui.add_enabled_ui(false, |ui| widgets::toggle(ui, false, label))
        });
        return;
    }
    switch(
        ui,
        hub,
        hub.settings.update_checks_enabled,
        key,
        shortcut::change_update_checks_setting,
    );
}

fn sounds(ui: &mut Ui, hub: &mut Hub) {
    let mut themes = vec![
        (SoundTheme::Marimba, "Marimba".to_owned()),
        (SoundTheme::Pop, "Pop".to_owned()),
    ];
    let own = commands::audio::check_custom_sounds(hub.app.clone());
    if own.start && own.stop {
        themes.push((SoundTheme::Custom, "Custom".to_owned()));
    }
    let current = hub.settings.sound_theme;
    let mut play = false;
    let picked = setting(ui, "settings.debug.soundTheme", |ui| {
        play = widgets::icon_button(ui, Icon::Play, t("settings.debug.soundTheme.label")).clicked();
        widgets::select(ui, "sounds", &current, &themes)
    });
    if let Some(theme) = picked {
        hub.run(|app| shortcut::change_sound_theme_setting(app, word(&theme)));
    }
    if play {
        hub.later(|app| async move {
            commands::audio::play_test_sound(app.clone(), "start".into()).await;
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
            commands::audio::play_test_sound(app, "stop".into()).await;
            Ok(())
        });
    }
}

type Save = fn(AppHandle, f64) -> Result<(), String>;

fn numbers(ui: &mut Ui, hub: &mut Hub) {
    let s = &hub.settings;
    // key, value, range, step, default, unit, setter
    let all: [(&str, f64, std::ops::RangeInclusive<f64>, f64, f64, &str, Save); 6] = [
        (
            "wordCorrectionThreshold",
            s.word_correction_threshold,
            0.0..=1.0,
            0.01,
            0.18,
            "",
            shortcut::change_word_correction_threshold_setting,
        ),
        (
            "pasteDelay",
            s.paste_delay_ms as f64,
            10.0..=5000.0,
            10.0,
            crate::settings::get_default_settings().paste_delay_ms as f64,
            " ms",
            |app, v| shortcut::change_paste_delay_ms_setting(app, v as u64),
        ),
        (
            "pasteDelayAfter",
            s.paste_delay_after_ms as f64,
            10.0..=5000.0,
            10.0,
            crate::settings::get_default_settings().paste_delay_after_ms as f64,
            " ms",
            |app, v| shortcut::change_paste_delay_after_ms_setting(app, v as u64),
        ),
        (
            "holdThreshold",
            s.hold_threshold_ms as f64,
            100.0..=1000.0,
            50.0,
            300.0,
            " ms",
            |app, v| shortcut::change_hold_threshold_ms_setting(app, v as u64),
        ),
        (
            "recordingBuffer",
            s.extra_recording_buffer_ms as f64,
            0.0..=1500.0,
            50.0,
            0.0,
            " ms",
            |app, v| shortcut::change_extra_recording_buffer_setting(app, v as u64),
        ),
        (
            "languageDetectionWindow",
            s.language_detection_window_secs as f64,
            2.0..=30.0,
            1.0,
            5.0,
            " s",
            |app, v| shortcut::change_language_detection_window_setting(app, v as u32),
        ),
    ];
    for (name, value, range, step, default, unit, save) in all {
        let shown = |v: f64| {
            if step < 1.0 {
                format!("{v:.2}")
            } else {
                format!("{v:.0}{unit}")
            }
        };
        let picked = setting(ui, &format!("settings.debug.{name}"), |ui| {
            widgets::slider(ui, name, value, range, step, Some(default), shown)
        });
        if let Some(value) = picked {
            hub.run(|app| save(app, value));
        }
    }
}

fn logs(ui: &mut Ui, state: &mut State) {
    let key = "settings.debug.liveLogs";
    let live = state.paused.is_none();
    let lines = state.paused.clone().unwrap_or_else(log_lines::snapshot);
    let p = theme::of(ui);
    setting(ui, key, |ui| {
        if widgets::icon_button(ui, Icon::Trash, t("common.clear")).clicked() {
            log_lines::clear();
            state.paused = None;
        }
        if widgets::icon_button(ui, Icon::Copy, t("common.copy")).clicked() {
            let text: Vec<String> = lines.iter().map(|(l, s)| format!("[{l}] {s}")).collect();
            ui.ctx().copy_text(text.join("\n"));
        }
        let (shape, name) = if live {
            (Icon::Pause, "pause")
        } else {
            (Icon::Play, "resume")
        };
        if widgets::icon_button(ui, shape, t(&format!("{key}.{name}"))).clicked() {
            state.paused = live.then(|| lines.clone());
        }
        let count = lines.len().to_string();
        let text = tf(&format!("{key}.lineCount"), &[("count", &count)]);
        ui.label(RichText::new(text).font(theme::font(12.0)).color(p.muted));
        let (name, color) = if live {
            ("live", p.success)
        } else {
            ("paused", p.muted)
        };
        widgets::pill(ui, t(&format!("{key}.{name}")), color);
    });
    egui::Frame::new()
        .fill(p.bg)
        .corner_radius(10)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("logs")
                .max_height(220.0)
                .auto_shrink([false, true])
                .stick_to_bottom(live)
                .show(ui, |ui| {
                    if lines.is_empty() {
                        ui.label(RichText::new(t(&format!("{key}.empty"))).color(p.muted));
                    }
                    for (level, text) in &lines {
                        let color = match level {
                            log::Level::Error => p.danger,
                            log::Level::Warn => p.warning,
                            _ => p.muted,
                        };
                        ui.label(
                            RichText::new(format!("{level:<5} {text}"))
                                .font(egui::FontId::monospace(11.0))
                                .color(color),
                        );
                    }
                });
        });
    ui.add_space(12.0);
    if live {
        ui.ctx().request_repaint_after_secs(0.5);
    }
}
