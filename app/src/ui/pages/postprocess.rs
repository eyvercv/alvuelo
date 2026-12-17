//! Post-processing: the provider that rewrites a transcription, and its prompts.

use super::setting;
use crate::settings::{LLMPrompt, PostProcessApiFormat, PostProcessProvider};
use crate::shortcut;
use crate::ui::{
    hub::Hub,
    i18n::{pieces, t},
    shortcut_field::ShortcutField,
    theme,
    widgets::{self, Icon, Kind},
};
use eframe::egui::{self, Margin, Popup, RichText, TextEdit, Ui};

const CUSTOM: &str = "custom";

#[derive(Default)]
pub struct State {
    /// The provider the fields below belong to.
    provider: String,
    base_url: String,
    api_key: String,
    model: String,
    /// The prompt being edited: its id, or none while writing a new one.
    prompt: Option<String>,
    creating: bool,
    name: String,
    text: String,
}

impl State {
    fn open_prompt(&mut self, prompt: Option<&LLMPrompt>) {
        self.creating = false;
        self.prompt = prompt.map(|p| p.id.clone());
        self.name = prompt.map(|p| p.name.clone()).unwrap_or_default();
        self.text = prompt.map(|p| p.prompt.clone()).unwrap_or_default();
    }
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State, field: &mut ShortcutField) {
    widgets::card(ui, t("settings.postProcessing.hotkey.title"), |ui| {
        let id = "transcribe_with_post_process";
        let key = format!("settings.general.shortcut.bindings.{id}");
        widgets::row(
            ui,
            t(&format!("{key}.name")),
            t(&format!("{key}.description")),
            |ui| field.show(ui, hub, id),
        );
    });
    widgets::card(ui, t("settings.postProcessing.api.title"), |ui| {
        api(ui, hub, state)
    });
    widgets::card(ui, t("settings.postProcessing.prompts.title"), |ui| {
        prompts(ui, hub, state)
    });
}

fn line<'a>(text: &'a mut String, hint: &str, width: f32) -> TextEdit<'a> {
    TextEdit::singleline(text)
        .hint_text(hint)
        .margin(Margin::symmetric(10, 7))
        .desired_width(width)
}

fn fetch_key(provider: &str) -> String {
    format!("post process models {provider}")
}

fn fetch(hub: &mut Hub, provider: &str) {
    let id = provider.to_owned();
    let key = fetch_key(provider);
    hub.forget(&key);
    hub.ask(&key, |app| shortcut::fetch_post_process_models(app, id));
}

fn api(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let s = hub.settings.clone();
    let key = "settings.postProcessing.api";
    let Some(provider) = s
        .post_process_providers
        .iter()
        .find(|p| p.id == s.post_process_provider_id)
        .or(s.post_process_providers.first())
        .cloned()
    else {
        return;
    };
    let saved_key = s
        .post_process_api_keys
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();
    let saved_model = s
        .post_process_models
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();
    if state.provider != provider.id {
        state.provider = provider.id.clone();
        state.base_url = provider.base_url.clone();
        state.api_key = saved_key.clone();
        state.model = saved_model.clone();
    }

    let options: Vec<(String, String)> = s
        .post_process_providers
        .iter()
        .map(|p| (p.id.clone(), p.label.clone()))
        .collect();
    let picked = setting(ui, &format!("{key}.provider"), |ui| {
        widgets::select(ui, "provider", &provider.id, &options)
    });
    if let Some(id) = picked {
        hub.run(|app| shortcut::set_post_process_provider(app, id.clone()));
        let next = s.post_process_providers.iter().find(|p| p.id == id);
        if next.is_some_and(|p| configured(p, s.post_process_api_keys.get(&id))) {
            fetch(hub, &id);
        }
        return;
    }

    if provider.id == CUSTOM {
        endpoint(ui, hub, state, &provider);
    }

    let left = setting(ui, &format!("{key}.apiKey"), |ui| {
        let hint = t("settings.postProcessing.api.apiKey.placeholder");
        ui.add(line(&mut state.api_key, hint, 260.0).password(true))
            .lost_focus()
    });
    let typed = state.api_key.trim().to_owned();
    if left && typed != *saved_key {
        let id = provider.id.clone();
        hub.run(|app| shortcut::change_post_process_api_key_setting(app, id, typed));
    }

    model(ui, hub, state, &provider, &saved_model);
}

/// Whether there is enough to ask the provider for its models.
fn configured(provider: &PostProcessProvider, key: Option<&String>) -> bool {
    if provider.id == CUSTOM {
        !provider.base_url.trim().is_empty()
    } else {
        key.is_some_and(|k| !k.trim().is_empty())
    }
}

fn endpoint(ui: &mut Ui, hub: &mut Hub, state: &mut State, provider: &PostProcessProvider) {
    let key = "settings.postProcessing.api";
    let formats = [
        (PostProcessApiFormat::OpenAi, "openai"),
        (PostProcessApiFormat::Anthropic, "anthropic"),
    ]
    .map(|(f, name)| (f, t(&format!("{key}.apiFormat.options.{name}")).to_owned()));
    let picked = setting(ui, &format!("{key}.apiFormat"), |ui| {
        widgets::select(ui, "api format", &provider.api_format, &formats)
    });
    if let Some(format) = picked {
        let id = provider.id.clone();
        hub.run(|app| shortcut::change_post_process_api_format_setting(app, id, format));
    }
    let hint = if provider.api_format == PostProcessApiFormat::Anthropic {
        t("settings.postProcessing.api.baseUrl.placeholderAnthropic")
    } else {
        t("settings.postProcessing.api.baseUrl.placeholder")
    };
    let left = setting(ui, &format!("{key}.baseUrl"), |ui| {
        ui.add(line(&mut state.base_url, hint, 260.0)).lost_focus()
    });
    let typed = state.base_url.trim().to_owned();
    if left && !typed.is_empty() && typed != provider.base_url {
        let id = provider.id.clone();
        hub.run(|app| shortcut::change_post_process_base_url_setting(app, id, typed));
    }
}

/// The model: typed, or picked from what the provider offers.
fn model(
    ui: &mut Ui,
    hub: &mut Hub,
    state: &mut State,
    provider: &PostProcessProvider,
    saved: &str,
) {
    let key = "settings.postProcessing.api.model";
    let fetch_id = fetch_key(&provider.id);
    let mut offered = hub.answer::<Vec<String>>(&fetch_id).unwrap_or_default();
    if !saved.is_empty() && !offered.iter().any(|m| m == saved) {
        offered.insert(0, saved.to_owned());
    }
    let about = if provider.id == CUSTOM {
        "descriptionCustom"
    } else {
        "descriptionDefault"
    };
    let mut save = None;
    let mut refresh = false;
    widgets::row(
        ui,
        t(&format!("{key}.title")),
        t(&format!("{key}.{about}")),
        |ui| {
            let label = t(&format!("{key}.refreshModels"));
            refresh = widgets::icon_button(ui, Icon::Retry, label).clicked();
            let hint = if offered.is_empty() {
                "placeholderNoOptions"
            } else {
                "placeholderWithOptions"
            };
            let field = ui.add(line(&mut state.model, t(&format!("{key}.{hint}")), 224.0));
            let query = state.model.trim().to_lowercase();
            // Until they change it, show everything on offer.
            let all = state.model.trim() == saved;
            let shown: Vec<&String> = offered
                .iter()
                .filter(|m| all || m.to_lowercase().contains(&query))
                .collect();
            let mut picked = None;
            let list = Popup::from_response(&field)
                .open(field.has_focus() && !shown.is_empty())
                .width(field.rect.width())
                .show(|ui| {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for model in shown {
                                let on = model == saved;
                                // On press: the field loses focus before a click ends.
                                if ui.selectable_label(on, model).is_pointer_button_down_on() {
                                    picked = Some(model.clone());
                                }
                            }
                        });
                });
            if let Some(model) = picked {
                state.model = model.clone();
                save = Some(model);
            } else if field.lost_focus() && list.is_none_or(|l| !l.response.contains_pointer()) {
                save = Some(state.model.trim().to_owned());
            }
        },
    );
    if let Some(model) = save.filter(|m| m != saved) {
        let id = provider.id.clone();
        hub.run(|app| shortcut::change_post_process_model_setting(app, id, model));
    }
    if refresh {
        fetch(hub, &provider.id);
    }
}

fn prompts(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let key = "settings.postProcessing.prompts";
    let all = hub.settings.post_process_prompts.clone();
    let chosen = hub.settings.post_process_selected_prompt_id.clone();
    let current = all.iter().find(|p| Some(&p.id) == chosen.as_ref());
    if !state.creating && state.prompt != current.map(|p| p.id.clone()) {
        state.open_prompt(current);
    }

    let options: Vec<(String, String)> = all
        .iter()
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let shown = current.map_or_else(
        || {
            let empty = if all.is_empty() { "noPrompts" } else { "selectPrompt" };
            t(&format!("{key}.{empty}")).to_owned()
        },
        |p| p.name.clone(),
    );
    let mut create = false;
    let picked = setting(ui, &format!("{key}.selectedPrompt"), |ui| {
        let label = t("settings.postProcessing.prompts.createNew");
        create = ui
            .add_enabled_ui(!state.creating, |ui| {
                widgets::icon_button(ui, Icon::Plus, label).clicked()
            })
            .inner;
        widgets::select_labeled(ui, "prompt", &shown, chosen.as_ref(), &options)
    });
    if let Some(id) = picked {
        state.open_prompt(all.iter().find(|p| p.id == id));
        hub.run(|app| shortcut::set_post_process_selected_prompt(app, id));
        return;
    }
    if create {
        state.open_prompt(None);
        state.creating = true;
    }

    let p = theme::of(ui);
    if !state.creating && current.is_none() {
        let empty = if all.is_empty() { "createFirst" } else { "selectToEdit" };
        ui.label(RichText::new(t(&format!("{key}.{empty}"))).color(p.muted));
        ui.add_space(14.0);
        return;
    }
    let heading = |ui: &mut Ui, name: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(t(&format!("{key}.{name}"))).font(theme::bold(13.0)));
        ui.add_space(2.0);
    };
    heading(ui, "promptLabel");
    let width = ui.available_width() - 20.0;
    let hint = t("settings.postProcessing.prompts.promptLabelPlaceholder");
    ui.add(line(&mut state.name, hint, width));
    heading(ui, "promptInstructions");
    let hint = t("settings.postProcessing.prompts.promptInstructionsPlaceholder");
    ui.add(
        TextEdit::multiline(&mut state.text)
            .hint_text(hint)
            .margin(Margin::symmetric(10, 8))
            .desired_rows(6)
            .desired_width(width),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (tag, text) in pieces(t("settings.postProcessing.prompts.promptTip")) {
            let text = RichText::new(text).color(p.muted);
            ui.label(if tag.is_some() {
                text.font(egui::FontId::monospace(12.0)).background_color(p.alt)
            } else {
                text.font(theme::font(12.5))
            });
        }
    });
    ui.add_space(8.0);

    let (name, text) = (state.name.trim().to_owned(), state.text.trim().to_owned());
    let filled = !name.is_empty() && !text.is_empty();
    let changed = current.is_some_and(|p| p.name != name || p.prompt != text);
    ui.horizontal(|ui| {
        let press = |ui: &mut Ui, on: bool, kind: Kind, name: &str| {
            ui.add_enabled_ui(on, |ui| {
                widgets::button(ui, kind, t(&format!("{key}.{name}"))).clicked()
            })
            .inner
        };
        if state.creating {
            if press(ui, filled, Kind::Primary, "createPrompt") {
                let made = hub.run(|app| {
                    let made = shortcut::add_post_process_prompt(app.clone(), name, text)?;
                    shortcut::set_post_process_selected_prompt(app, made.id.clone())?;
                    Ok(made)
                });
                if made.is_some() {
                    state.open_prompt(made.as_ref());
                }
            }
            if press(ui, true, Kind::Plain, "cancel") {
                state.open_prompt(current);
            }
        } else if let Some(prompt) = current {
            let id = prompt.id.clone();
            if press(ui, filled && changed, Kind::Primary, "updatePrompt") {
                hub.run(|app| shortcut::update_post_process_prompt(app, id, name, text));
            } else if press(ui, all.len() > 1, Kind::Plain, "deletePrompt") {
                hub.run(|app| shortcut::delete_post_process_prompt(app, id));
            }
        }
    });
    ui.add_space(14.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_models_only_when_it_can() {
        let mut provider = crate::settings::get_default_settings()
            .post_process_providers
            .into_iter()
            .find(|p| p.id != CUSTOM)
            .unwrap();
        assert!(!configured(&provider, Some(&" ".to_owned())));
        assert!(configured(&provider, Some(&"key".to_owned())));
        provider.id = CUSTOM.into();
        assert!(configured(&provider, None));
        provider.base_url.clear();
        assert!(!configured(&provider, None));
    }
}
