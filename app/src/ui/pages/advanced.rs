use super::{setting, switch, word};
use crate::commands;
use crate::managers::model::LANGUAGE_DETECTOR_ID;
use crate::managers::transcription::AvailableAccelerators;
use crate::settings::{
    AutoSubmitKey, ClipboardHandling, KeyboardImplementation, LanguageDetectionMode,
    ModelUnloadTimeout, OverlayPosition, OverlayStyle, PasteMethod, RecordingRetentionPeriod,
    TranscribeAcceleratorSetting, VadBackend,
};
use crate::shortcut;
use crate::ui::{
    hub::Hub,
    i18n::{t, tf},
    theme,
    widgets::{self, Kind},
};
use eframe::egui::{self, RichText, Ui};
use tauri::Manager;

#[derive(Default)]
pub struct State {
    word: String,
    limit: Option<usize>,
}

/// `(value, text of <key>.options.<name>)` for a menu.
fn options<T: Clone, const N: usize>(key: &str, all: [(T, &str); N]) -> Vec<(T, String)> {
    all.map(|(value, name)| (value, t(&format!("{key}.options.{name}")).to_owned()))
        .to_vec()
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    widgets::card(ui, t("settings.advanced.groups.app"), |ui| app(ui, hub));
    widgets::card(ui, t("settings.advanced.groups.output"), |ui| output(ui, hub));
    widgets::card(ui, t("settings.advanced.groups.transcription"), |ui| {
        transcription(ui, hub, state)
    });
    widgets::card(ui, t("settings.advanced.groups.history"), |ui| {
        history(ui, hub, state)
    });
    if hub.settings.experimental_enabled {
        widgets::card(ui, t("settings.advanced.groups.experimental"), |ui| {
            experimental(ui, hub)
        });
    }
}

fn app(ui: &mut Ui, hub: &mut Hub) {
    let s = hub.settings.clone();
    let key = "settings.advanced.startHidden";
    if s.show_tray_icon {
        switch(ui, hub, s.start_hidden, key, shortcut::change_start_hidden_setting);
    } else {
        // Hidden and with no tray icon there would be no way back in.
        widgets::row(
            ui,
            t("settings.advanced.startHidden.label"),
            t("settings.advanced.startHidden.needsTray"),
            |ui| {
                ui.add_enabled_ui(false, |ui| {
                    widgets::toggle(ui, false, t("settings.advanced.startHidden.label"))
                })
            },
        );
    }
    switch(
        ui,
        hub,
        s.autostart_enabled,
        "settings.advanced.autostart",
        shortcut::change_autostart_setting,
    );
    switch(
        ui,
        hub,
        s.show_tray_icon,
        "settings.advanced.showTrayIcon",
        shortcut::change_show_tray_icon_setting,
    );

    let key = "settings.advanced.overlay.style";
    let styles = options(
        key,
        [
            (OverlayStyle::None, "none"),
            (OverlayStyle::Minimal, "minimal"),
            (OverlayStyle::Live, "live"),
        ],
    );
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "overlay style", &s.overlay_style, &styles)
    });
    if let Some(style) = picked {
        hub.run(|app| shortcut::change_overlay_style_setting(app, word(&style)));
    }
    if s.overlay_style != OverlayStyle::None {
        let key = "settings.advanced.overlay.position";
        let places = options(
            key,
            [
                (OverlayPosition::Bottom, "bottom"),
                (OverlayPosition::Top, "top"),
            ],
        );
        let picked = setting(ui, key, |ui| {
            widgets::select(ui, "overlay position", &s.overlay_position, &places)
        });
        if let Some(place) = picked {
            hub.run(|app| shortcut::change_overlay_position_setting(app, word(&place)));
        }
    }

    let key = "settings.advanced.modelUnload";
    let mut times = options(
        key,
        [
            (ModelUnloadTimeout::Never, "never"),
            (ModelUnloadTimeout::Immediately, "immediately"),
            (ModelUnloadTimeout::Min2, "min2"),
            (ModelUnloadTimeout::Min5, "min5"),
            (ModelUnloadTimeout::Min10, "min10"),
            (ModelUnloadTimeout::Min15, "min15"),
            (ModelUnloadTimeout::Hour1, "hour1"),
        ],
    );
    if s.debug_mode {
        times.extend(options(key, [(ModelUnloadTimeout::Sec15, "sec15")]));
    }
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "unload", &s.model_unload_timeout, &times)
    });
    if let Some(time) = picked {
        hub.run(|app| {
            commands::transcription::set_model_unload_timeout(app, time);
            Ok(())
        });
    }
    switch(
        ui,
        hub,
        s.experimental_enabled,
        "settings.advanced.experimentalToggle",
        shortcut::change_experimental_enabled_setting,
    );
}

fn output(ui: &mut Ui, hub: &mut Hub) {
    let s = hub.settings.clone();
    let key = "settings.advanced.pasteMethod";
    let mut methods = options(
        key,
        [
            (PasteMethod::CtrlV, "clipboard"),
            (PasteMethod::Direct, "direct"),
            (PasteMethod::None, "none"),
            (PasteMethod::CtrlShiftV, "clipboardCtrlShiftV"),
            (PasteMethod::ShiftInsert, "clipboardShiftInsert"),
        ],
    );
    methods[0].1 = tf(&format!("{key}.options.clipboard"), &[("modifier", "Ctrl")]);
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "paste", &s.paste_method, &methods)
    });
    if let Some(method) = picked {
        hub.run(|app| shortcut::change_paste_method_setting(app, word(&method)));
    }

    let key = "settings.advanced.clipboardHandling";
    let ways = options(
        key,
        [
            (ClipboardHandling::DontModify, "dontModify"),
            (ClipboardHandling::CopyToClipboard, "copyToClipboard"),
        ],
    );
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "clipboard", &s.clipboard_handling, &ways)
    });
    if let Some(way) = picked {
        hub.run(|app| shortcut::change_clipboard_handling_setting(app, word(&way)));
    }

    let key = "settings.advanced.autoSubmit";
    let keys = options(
        key,
        [
            (None, "off"),
            (Some(AutoSubmitKey::Enter), "enter"),
            (Some(AutoSubmitKey::CtrlEnter), "ctrlEnter"),
            (Some(AutoSubmitKey::CmdEnter), "superEnter"),
        ],
    );
    let current = s.auto_submit.then_some(s.auto_submit_key);
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "auto submit", &current, &keys)
    });
    match picked {
        Some(Some(key)) => {
            hub.run(|app| {
                shortcut::change_auto_submit_key_setting(app.clone(), word(&key))?;
                shortcut::change_auto_submit_setting(app, true)
            });
        }
        Some(None) => {
            hub.run(|app| shortcut::change_auto_submit_setting(app, false));
        }
        None => {}
    }
}

fn transcription(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let s = hub.settings.clone();
    switch(
        ui,
        hub,
        s.vad_enabled,
        "settings.advanced.voiceActivityDetection",
        shortcut::change_vad_enabled_setting,
    );
    switch(
        ui,
        hub,
        s.long_form_chunking,
        "settings.advanced.longFormChunking",
        shortcut::change_long_form_chunking_setting,
    );
    switch(
        ui,
        hub,
        s.filler_word_removal_enabled,
        "settings.advanced.fillerWordRemoval",
        shortcut::change_filler_word_removal_enabled_setting,
    );
    custom_words(ui, hub, state, &s.custom_words);
    switch(
        ui,
        hub,
        s.append_trailing_space,
        "settings.debug.appendTrailingSpace",
        shortcut::change_append_trailing_space_setting,
    );
}

/// The word as it's saved: no marks that would break a prompt, single spaces.
fn clean_word(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | '"' | '\''))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn custom_words(ui: &mut Ui, hub: &mut Hub, state: &mut State, words: &[String]) {
    let key = "settings.advanced.customWords";
    let clean = clean_word(&state.word);
    let fine = !clean.is_empty() && clean.chars().count() <= 50;
    let add = setting(ui, key, |ui| {
        let pressed = ui
            .add_enabled_ui(fine, |ui| {
                widgets::button(ui, Kind::Primary, t(&format!("{key}.add"))).clicked()
            })
            .inner;
        let field = ui.add(
            egui::TextEdit::singleline(&mut state.word)
                .hint_text(t(&format!("{key}.placeholder")))
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(ui.available_width().min(170.0)),
        );
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter {
            field.request_focus();
        }
        pressed || (enter && fine)
    });
    if add {
        if words.contains(&clean) {
            hub.fail(tf(&format!("{key}.duplicate"), &[("word", &clean)]));
        } else {
            let mut all = words.to_vec();
            all.push(clean);
            state.word.clear();
            hub.run(|app| shortcut::update_custom_words(app, all));
        }
    }
    if words.is_empty() {
        return;
    }
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for word in words {
            let label = tf(&format!("{key}.remove"), &[("word", word)]);
            if widgets::chip(ui, word, Some(&label)) {
                gone = Some(word.clone());
            }
        }
    });
    ui.add_space(12.0);
    if let Some(gone) = gone {
        let left = words.iter().filter(|w| **w != gone).cloned().collect();
        hub.run(|app| shortcut::update_custom_words(app, left));
    }
}

fn history(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let saved = hub.settings.history_limit;
    let mut limit = state.limit.unwrap_or(saved);
    let done = setting(ui, "settings.debug.historyLimit", |ui| {
        ui.label(
            RichText::new(t("settings.debug.historyLimit.entries")).color(theme::of(ui).muted),
        );
        let field = ui.add(egui::DragValue::new(&mut limit).range(0..=1000));
        !field.dragged() && !field.has_focus()
    });
    state.limit = (limit != saved).then_some(limit);
    // Older entries go as soon as it's saved, so wait until they finish typing.
    if done && limit != saved {
        state.limit = None;
        hub.settings.history_limit = limit;
        hub.later(move |app| async move {
            commands::history::update_history_limit(app.clone(), app.state(), limit).await
        });
    }

    let key = "settings.debug.recordingRetention";
    let count = saved.to_string();
    let periods = [
        (RecordingRetentionPeriod::Never, "never"),
        (RecordingRetentionPeriod::PreserveLimit, "preserveLimit"),
        (RecordingRetentionPeriod::Days3, "days3"),
        (RecordingRetentionPeriod::Weeks2, "weeks2"),
        (RecordingRetentionPeriod::Months3, "months3"),
    ]
    .map(|(value, name)| (value, tf(&format!("{key}.{name}"), &[("count", &count)])));
    let current = hub.settings.recording_retention_period;
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "retention", &current, &periods)
    });
    if let Some(period) = picked {
        hub.later(move |app| async move {
            let state = app.state();
            commands::history::update_recording_retention_period(
                app.clone(),
                state,
                word(&period),
            )
            .await
        });
    }
}

fn experimental(ui: &mut Ui, hub: &mut Hub) {
    let s = hub.settings.clone();
    switch(
        ui,
        hub,
        s.post_process_enabled,
        "settings.debug.postProcessingToggle",
        shortcut::change_post_process_enabled_setting,
    );

    let key = "settings.debug.keyboardImplementation";
    let kinds = [
        (KeyboardImplementation::AlvueloKeys, "Alvuelo Keys".to_owned()),
        (KeyboardImplementation::Tauri, "Tauri Global Shortcut".to_owned()),
    ];
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "keyboard", &s.keyboard_implementation, &kinds)
    });
    if let Some(kind) = picked {
        let result = hub
            .run(|app| shortcut::change_keyboard_implementation_setting(app, word(&kind)));
        if result.is_some_and(|r| !r.reset_bindings.is_empty()) {
            hub.say(t(&format!("{key}.bindingsReset")).to_owned());
        }
    }

    acceleration(ui, hub);
    switch(
        ui,
        hub,
        s.lazy_stream_close,
        "settings.advanced.lazyStreamClose",
        shortcut::change_lazy_stream_close_setting,
    );

    let key = "settings.advanced.vadBackend";
    let backends = options(
        key,
        [
            (VadBackend::Silero, "silero"),
            (VadBackend::Earshot, "earshot"),
        ],
    );
    let picked = setting(ui, key, |ui| {
        widgets::select(ui, "vad", &s.vad_backend, &backends)
    });
    if let Some(backend) = picked {
        hub.later(move |app| shortcut::change_vad_backend_setting(app, backend));
    }
    detection(ui, hub);
}

fn acceleration(ui: &mut Ui, hub: &mut Hub) {
    let s = hub.settings.clone();
    if hub.wants("accelerators") {
        hub.ask("accelerators", |app| async move {
            Ok(shortcut::get_available_accelerators(app).await)
        });
    }
    let Some(found) = hub.answer::<AvailableAccelerators>("accelerators") else {
        return;
    };
    type Choice = (TranscribeAcceleratorSetting, Option<String>);
    let auto = t("settings.advanced.acceleration.gpuDevice.auto").to_owned();
    let mut options: Vec<(Choice, String)> =
        vec![((TranscribeAcceleratorSetting::Auto, None), auto)];
    options.extend(found.gpu_devices.into_iter().map(|gpu| {
        let label = format!("{} ({:.1} GB)", gpu.name, gpu.total_vram_mb as f64 / 1024.0);
        ((TranscribeAcceleratorSetting::Gpu, Some(gpu.id)), label)
    }));
    options.push(((TranscribeAcceleratorSetting::Cpu, None), "CPU".to_owned()));
    let current: Choice = match s.transcribe_accelerator {
        TranscribeAcceleratorSetting::Gpu => (
            TranscribeAcceleratorSetting::Gpu,
            s.transcribe_gpu_device.clone(),
        ),
        other => (other, None),
    };
    let picked = setting(ui, "settings.advanced.acceleration.transcribe", |ui| {
        widgets::select(ui, "accelerator", &current, &options)
    });
    if let Some((accelerator, gpu)) = picked {
        // The device first: the model reloads when the accelerator changes.
        hub.run(|app| {
            shortcut::change_transcribe_gpu_device(app.clone(), gpu)?;
            shortcut::change_transcribe_accelerator_setting(app, accelerator)
        });
    }
}

/// Detecting the language of every dictation; it needs a small download.
fn detection(ui: &mut Ui, hub: &mut Hub) {
    let key = "settings.advanced.languageDetection";
    let id = LANGUAGE_DETECTOR_ID;
    let always = hub.settings.language_detection == LanguageDetectionMode::Always;
    let downloading = hub.progress.contains_key(id) || hub.verifying.contains(id);
    let ready = hub.models_manager().language_detector_path().is_some();
    let on = always && (ready || downloading);
    let about = if downloading {
        t(&format!("{key}.downloadingHint"))
    } else if ready {
        t(&format!("{key}.description"))
    } else {
        t(&format!("{key}.downloadHint"))
    };
    let pressed = widgets::row(ui, t(&format!("{key}.title")), about, |ui| {
        let pressed = widgets::toggle(ui, on, t(&format!("{key}.title"))).clicked();
        if downloading {
            let part = hub.progress.get(id).map(|d| d.percentage as f32 / 100.0);
            widgets::progress(ui, 90.0, part);
        }
        pressed
    });
    if !pressed {
        return;
    }
    let mode = if on {
        LanguageDetectionMode::WhenNeeded
    } else {
        LanguageDetectionMode::Always
    };
    hub.run(|app| shortcut::change_language_detection_setting(app, mode));
    if on && downloading {
        hub.stop_download(id);
    } else if !on && !ready && !downloading {
        super::general::download_detector(hub);
    }
}

#[cfg(test)]
mod tests {
    use super::clean_word;

    #[test]
    fn words_are_saved_clean() {
        assert_eq!(clean_word("  <Alvuelo>   'uno'  "), "Alvuelo uno");
        assert_eq!(clean_word(" \" "), "");
    }
}
