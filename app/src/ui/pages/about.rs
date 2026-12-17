use super::{debug::folder, setting, switch, word};
use crate::commands;
use crate::settings::Theme;
use crate::shortcut;
use crate::ui::{
    hub::Hub,
    i18n::{self, t},
    languages, theme,
    widgets::{self, Kind},
};
use eframe::egui::{vec2, RichText, Sense, Ui};
use tauri_plugin_opener::OpenerExt;

pub const REPOSITORY: &str = "https://github.com/eyvercv/alvuelo";

pub fn show(ui: &mut Ui, hub: &mut Hub) {
    widgets::card(ui, t("settings.about.title"), |ui| {
        let p = theme::of(ui);
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(52.0, 46.0), Sense::hover());
            widgets::mark(ui.painter(), rect, p.accent, p.primary, 0.0);
            ui.add_space(6.0);
            ui.label(RichText::new("Alvuelo").font(theme::title(30.0)));
        });
        ui.add_space(14.0);

        let options: Vec<(String, String)> = i18n::languages()
            .map(|code| (code.to_owned(), own_name(code)))
            .collect();
        let current = i18n::language().to_owned();
        let picked = setting(ui, "appLanguage", |ui| {
            widgets::select(ui, "app language", &current, &options)
        });
        if let Some(code) = picked {
            hub.run(|app| shortcut::change_app_language_setting(app, code));
        }

        let themes = [
            (Theme::System, "system"),
            (Theme::Light, "light"),
            (Theme::Dark, "dark"),
        ]
        .map(|(value, name)| (value, t(&format!("theme.options.{name}")).to_owned()));
        let current = hub.settings.theme;
        let picked = setting(ui, "theme", |ui| {
            widgets::select(ui, "theme", &current, &themes)
        });
        if let Some(theme) = picked {
            hub.run(|app| shortcut::change_theme_setting(app, word(&theme)));
        }

        setting(ui, "settings.about.version", |ui| {
            ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).color(p.muted))
        });
        switch(
            ui,
            hub,
            hub.settings.show_whats_new_on_update,
            "settings.about.whatsNewUpdates",
            shortcut::change_show_whats_new_on_update_setting,
        );
        let label = t("settings.about.sourceCode.button");
        if setting(ui, "settings.about.sourceCode", |ui| {
            widgets::button(ui, Kind::Plain, label).clicked()
        }) {
            open(hub, REPOSITORY);
        }
        folder(
            ui,
            hub,
            "settings.about.appDataDirectory",
            commands::get_app_dir_path,
            commands::open_app_data_dir,
        );
        folder(
            ui,
            hub,
            "settings.debug.logDirectory",
            commands::get_log_dir_path,
            commands::open_log_dir,
        );
    });

    widgets::card(ui, t("settings.about.acknowledgments.title"), |ui| {
        let key = "settings.about.acknowledgments.ggml";
        let p = theme::of(ui);
        widgets::row(
            ui,
            t(&format!("{key}.title")),
            t(&format!("{key}.description")),
            |_| {},
        );
        let details = t(&format!("{key}.details"));
        ui.label(RichText::new(details).font(theme::font(12.5)).color(p.muted));
        ui.add_space(12.0);
    });
}

pub fn open(hub: &mut Hub, url: &str) {
    hub.run(|app| {
        app.opener()
            .open_url(url, None::<String>)
            .map_err(|e| e.to_string())
    });
}

/// An interface language in its own words, telling the Chinese ones apart.
fn own_name(code: &str) -> String {
    match code {
        "zh" => "简体中文".into(),
        "zh-TW" => "繁體中文".into(),
        "zh-HK" => "繁體中文（香港）".into(),
        _ => languages::native(code),
    }
}
