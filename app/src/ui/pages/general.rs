use super::{device, name_of, reset, setting, switch, word};
use crate::catalog::language_identity;
use crate::commands::{self, transcription::get_language_status};
use crate::language_detection::policy::{AutoUnavailableReason, LanguageStatus};
use crate::managers::model::{ModelInfo, LANGUAGE_DETECTOR_ID};
use crate::settings::{ChineseScript, ShortcutActivation};
use crate::shortcut;
use crate::system_languages::{suggested_languages, system_languages};
use crate::ui::{
    hub::Hub,
    i18n::{t, tf},
    languages,
    shortcut_field::ShortcutField,
    theme,
    widgets::{self, Icon},
};
use eframe::egui::{self, Popup, PopupCloseBehavior, RichText, Ui};
use tauri::Manager;

#[derive(Default)]
pub struct State {
    spoken_query: String,
    language_query: String,
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State, field: &mut ShortcutField) {
    widgets::card(ui, t("settings.general.title"), |ui| {
        for id in ["transcribe", "cancel"] {
            if id == "cancel" {
                activation(ui, hub);
            }
            let key = format!("settings.general.shortcut.bindings.{id}");
            let (name, about) = (t(&format!("{key}.name")), t(&format!("{key}.description")));
            widgets::row(ui, name, about, |ui| field.show(ui, hub, id));
        }
    });

    widgets::card(ui, t("settings.languages.title"), |ui| {
        let key = "settings.general.preferredLanguages";
        let spoken = spoken_languages(hub);
        if let Some(next) = setting(ui, key, |ui| {
            picker(ui, &mut state.spoken_query, &spoken, &languages::all_codes())
        }) {
            hub.run(|app| shortcut::change_spoken_languages_setting(app, next));
        }
        weak_note(ui, &spoken);
        let script = hub.settings.chinese_script;
        if spoken.iter().any(|l| l.starts_with("zh")) || script != ChineseScript::AsTranscribed {
            let picked = setting(ui, "settings.advanced.chineseScript", |ui| {
                widgets::select(ui, "chinese", &script, &chinese_options())
            });
            if let Some(script) = picked {
                hub.run(|app| shortcut::change_chinese_script_setting(app, script));
            }
        }
    });

    if let Some(model) = hub.current_model().cloned() {
        if model.supports_language_selection || model.supports_translation {
            let title = tf("settings.modelSettings.title", &[("model", &model.name)]);
            widgets::card(ui, &title, |ui| {
                if model.supports_language_selection {
                    language(ui, hub, &mut state.language_query, &model);
                }
                if model.supports_translation {
                    switch(
                        ui,
                        hub,
                        hub.settings.translate_to_english,
                        "settings.advanced.translateToEnglish",
                        shortcut::change_translate_to_english_setting,
                    );
                }
            });
        }
    }

    widgets::card(ui, t("settings.sound.title"), |ui| sound(ui, hub));
}

fn activation(ui: &mut Ui, hub: &mut Hub) {
    let key = "settings.general.shortcutActivation";
    let current = hub.settings.shortcut_activation;
    let options = [
        (ShortcutActivation::HoldOrToggle, "holdOrToggle"),
        (ShortcutActivation::PushToTalk, "pushToTalk"),
        (ShortcutActivation::Toggle, "toggle"),
    ]
    .map(|(value, name)| (value, t(&format!("{key}.options.{name}")).to_owned()));
    let about = t(&format!("{key}.descriptions.{}", word(&current)));
    let picked = widgets::row(ui, name_of(key), about, |ui| {
        widgets::select(ui, "activation", &current, &options)
    });
    if let Some(next) = picked {
        hub.run(|app| shortcut::change_shortcut_activation_setting(app, next));
    }
}

/// The languages they said they speak, or the system's until they say.
pub fn spoken_languages(hub: &Hub) -> Vec<String> {
    if hub.settings.spoken_languages.is_empty() {
        suggested_languages(system_languages().iter().map(String::as_str))
    } else {
        hub.settings.spoken_languages.clone()
    }
}

pub fn chinese_options() -> Vec<(ChineseScript, String)> {
    [
        (ChineseScript::AsTranscribed, "asTranscribed"),
        (ChineseScript::Simplified, "simplified"),
        (ChineseScript::TraditionalTw, "traditionalTw"),
        (ChineseScript::TraditionalHk, "traditionalHk"),
    ]
    .map(|(value, name)| {
        let label = t(&format!("settings.advanced.chineseScript.options.{name}"));
        (value, label.to_owned())
    })
    .to_vec()
}

fn weak_note(ui: &mut Ui, spoken: &[String]) {
    let weak: Vec<String> = spoken
        .iter()
        .filter(|l| crate::catalog::ranking::is_weak_language(l))
        .cloned()
        .collect();
    if weak.is_empty() {
        return;
    }
    let names = languages::join(&weak);
    let text = tf(
        "settings.general.preferredLanguages.weak",
        &[("languages", &names)],
    );
    ui.label(RichText::new(text).font(theme::font(12.5)).color(theme::of(ui).muted));
    ui.add_space(10.0);
}

/// Chips that fit, "+N" for the rest, and a searchable menu. Returns the new
/// list when it changes; one language always stays.
fn picker(ui: &mut Ui, query: &mut String, spoken: &[String], codes: &[&str]) -> Option<Vec<String>> {
    let add = widgets::icon_button(ui, Icon::Plus, t("languagePicker.addAnother"));
    let mut next = None;
    let measure = |text: &str| {
        let galley =
            ui.painter()
                .layout_no_wrap(text.to_owned(), theme::bold(13.0), egui::Color32::WHITE);
        galley.size().x + 22.0 + 20.0 + ui.spacing().item_spacing.x
    };
    let room = ui.available_width();
    let mut used = 0.0;
    let mut fit = 0;
    for (i, code) in spoken.iter().enumerate() {
        used += measure(&languages::name(code));
        let more = if i + 1 < spoken.len() { 48.0 } else { 0.0 };
        if fit > 0 && used + more > room {
            break;
        }
        fit += 1;
    }
    // The layout runs right to left.
    if fit < spoken.len() {
        widgets::chip(ui, &format!("+{}", spoken.len() - fit), None);
    }
    for code in spoken[..fit].iter().rev() {
        let name = languages::name(code);
        let label = tf("languagePicker.remove", &[("language", &name)]);
        let remove = (spoken.len() > 1).then_some(label.as_str());
        if widgets::chip(ui, &name, remove) {
            next = Some(spoken.iter().filter(|c| *c != code).cloned().collect());
        }
    }
    let popup = Popup::menu(&add)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(290.0)
        .show(|ui| {
            ui.set_width(290.0);
            languages::list(ui, query, codes, &|c| spoken.iter().any(|s| s == c), 270.0)
        });
    match popup.and_then(|p| p.inner) {
        Some(code) if !spoken.contains(&code) => {
            let mut all = spoken.to_vec();
            all.push(code);
            next = Some(all);
        }
        Some(code) if spoken.len() > 1 => {
            next = Some(spoken.iter().filter(|c| **c != code).cloned().collect());
        }
        _ => {}
    }
    next
}

fn language(ui: &mut Ui, hub: &mut Hub, query: &mut String, model: &ModelInfo) {
    let key = "settings.general.language";
    let status = get_language_status(hub.app.clone(), hub.app.state(), model.id.clone());
    let shown = match &status {
        LanguageStatus::Auto => "auto".to_owned(),
        LanguageStatus::Selected { language }
        | LanguageStatus::AutoUnavailable { language, .. } => language_identity(language),
        LanguageStatus::DetectorMissing { fallback } => language_identity(fallback),
    };
    let label = if shown == "auto" {
        t("settings.general.language.auto").to_owned()
    } else {
        languages::name(&shown)
    };
    let mut codes: Vec<&'static str> = languages::all_codes();
    if !model.supported_languages.is_empty() {
        let known: Vec<String> = model
            .supported_languages
            .iter()
            .map(|l| language_identity(l))
            .collect();
        codes.retain(|c| known.iter().any(|k| k == c));
    }
    let spoken = spoken_languages(hub);
    codes.sort_by_key(|c| spoken.iter().position(|s| s == c).unwrap_or(usize::MAX));

    let mut picked: Option<String> = None;
    setting(ui, key, |ui| {
        ui.add_enabled_ui(hub.settings.selected_language != "auto", |ui| {
            if reset(ui, key) {
                picked = Some("auto".into());
            }
        });
        let button = widgets::button(ui, widgets::Kind::Plain, &label);
        let popup = Popup::menu(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(290.0)
            .show(|ui| {
                ui.set_width(290.0);
                if query.trim().is_empty() {
                    auto_option(ui, hub, &status, shown == "auto", &mut picked);
                }
                if let Some(code) = languages::list(ui, query, &codes, &|c| c == shown, 250.0) {
                    picked = Some(code);
                }
            });
        if popup.is_none() {
            query.clear();
        } else if picked.is_some() {
            Popup::close_all(ui.ctx());
        }
    });
    if let Some(code) = picked {
        hub.run(|app| shortcut::change_selected_language_setting(app, code));
    }
}

/// Auto is always there: usable, waiting for the detector, or with the reason
/// it can't work.
fn auto_option(
    ui: &mut Ui,
    hub: &mut Hub,
    status: &LanguageStatus,
    on: bool,
    picked: &mut Option<String>,
) {
    let key = "settings.general.language";
    let p = theme::of(ui);
    let auto = t("settings.general.language.auto");
    let note = |ui: &mut Ui, text: &str| {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new(text).font(theme::font(12.0)).color(p.muted));
        });
    };
    match status {
        LanguageStatus::AutoUnavailable { reason, .. } => {
            let why = match reason {
                AutoUnavailableReason::OneLanguage => {
                    t(&format!("{key}.autoUnavailable.oneLanguage")).to_owned()
                }
                AutoUnavailableReason::NoMatch => {
                    t(&format!("{key}.autoUnavailable.noMatch")).to_owned()
                }
                AutoUnavailableReason::Undetectable { languages: codes } => {
                    let codes: Vec<String> = codes.iter().map(|c| language_identity(c)).collect();
                    let names = languages::join(&codes);
                    tf(
                        &format!("{key}.autoUnavailable.undetectable"),
                        &[("languages", &names)],
                    )
                }
            };
            ui.add_enabled_ui(false, |ui| languages::option(ui, auto, auto, false));
            note(ui, &why);
        }
        LanguageStatus::DetectorMissing { .. } => {
            let id = LANGUAGE_DETECTOR_ID;
            if hub.progress.contains_key(id) || hub.verifying.contains(id) {
                let part = hub.progress.get(id).map(|d| d.percentage as f32 / 100.0);
                languages::option(ui, auto, auto, false);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    widgets::progress(ui, 220.0, part);
                    if widgets::icon_button(ui, Icon::Close, t(&format!("{key}.stopDetectorDownload")))
                        .clicked()
                    {
                        hub.stop_download(id);
                    }
                });
            } else {
                if languages::option(ui, auto, t(&format!("{key}.detectorMissingTitle")), false)
                    .clicked()
                {
                    download_detector(hub);
                }
                note(ui, t(&format!("{key}.detectorMissing")));
            }
        }
        _ => {
            if languages::option(ui, auto, auto, on).clicked() {
                *picked = Some("auto".into());
            }
        }
    }
    ui.add_space(4.0);
}

pub fn download_detector(hub: &mut Hub) {
    hub.failed.remove(LANGUAGE_DETECTOR_ID);
    hub.later(|app| async move {
        commands::models::download_language_detector(app.clone(), app.state()).await
    });
}

fn sound(ui: &mut Ui, hub: &mut Hub) {
    let s = hub.settings.clone();
    let mic = s.selected_microphone.as_deref();
    let picked = setting(ui, "settings.sound.microphone", |ui| {
        let mut back = None;
        ui.add_enabled_ui(mic.is_some(), |ui| {
            if reset(ui, "settings.sound.microphone") {
                back = Some("default".to_owned());
            }
        });
        back.or(device(ui, hub, "microphone", mic, true))
    });
    if let Some(name) = picked {
        hub.forget("channels");
        hub.later(|app| commands::audio::set_selected_microphone(app, name));
    }

    if hub.wants("channels") {
        let name = mic.unwrap_or("default").to_owned();
        hub.ask("channels", |_| commands::audio::get_microphone_channels(name));
    }
    let channels: u16 = hub.answer("channels").unwrap_or(1);
    if channels > 1 {
        let key = "settings.sound.channel";
        let mut options = vec![(None, t(&format!("{key}.average")).to_owned())];
        options.extend((0..channels).map(|i| {
            let n = (i + 1).to_string();
            (Some(i), tf(&format!("{key}.channel"), &[("n", &n)]))
        }));
        let picked = setting(ui, key, |ui| {
            widgets::select(ui, "channel", &s.selected_channel, &options)
        });
        if let Some(channel) = picked {
            hub.later(|app| commands::audio::set_selected_channel(app, channel));
        }
    }

    switch(
        ui,
        hub,
        s.mute_while_recording,
        "settings.debug.muteWhileRecording",
        shortcut::change_mute_while_recording_setting,
    );
    switch(
        ui,
        hub,
        s.audio_feedback,
        "settings.sound.audioFeedback",
        shortcut::change_audio_feedback_setting,
    );
    // Without the sounds these two change nothing.
    ui.add_enabled_ui(s.audio_feedback, |ui| {
        widgets::divider(ui);
        let out = s.selected_output_device.as_deref();
        let picked = setting(ui, "settings.sound.outputDevice", |ui| {
            device(ui, hub, "speaker", out, false)
        });
        if let Some(name) = picked {
            hub.run(|app| commands::audio::set_selected_output_device(app, name));
        }
        let volume = s.audio_feedback_volume as f64;
        let picked = setting(ui, "settings.sound.volume", |ui| {
            let percent = |v: f64| format!("{:.0} %", v * 100.0);
            widgets::slider(ui, "volume", volume, 0.0..=1.0, 0.05, None, percent)
        });
        if let Some(volume) = picked {
            hub.run(|app| shortcut::change_audio_feedback_volume_setting(app, volume as f32));
        }
    });
}
