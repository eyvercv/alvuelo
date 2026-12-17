//! Models: the ones on disk, the ones that fit the spoken languages, and the
//! rest by search.

use super::general::spoken_languages;
use crate::catalog::{
    language_identity,
    ranking::{self, Facts, Grade, Role},
};
use crate::commands::{self, models::rescan_local_models};
use crate::managers::model::{ModelInfo, ModelSource};
use crate::managers::transcription::AvailableAccelerators;
use crate::settings::TranscribeAcceleratorSetting;
use crate::shortcut;
use crate::ui::{
    hub::{Hub, Page},
    i18n::{t, tf, tn},
    languages, theme,
    widgets::{self, Icon, Kind},
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Layout, Popup, PopupCloseBehavior, Rect, RichText,
    Sense, Ui,
};
use std::collections::HashMap;
use tauri::Manager;

const YOURS_SHOWN: usize = 5;

#[derive(Default)]
pub struct State {
    query: String,
    preview: bool,
    translate: bool,
    all_yours: bool,
    /// The row asking whether to delete its model.
    deleting: Option<String>,
    facts: HashMap<String, Facts>,
    facts_for: Option<(Vec<String>, bool, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Catalog,
    Custom,
    Legacy,
}

struct Entry<'a> {
    model: &'a ModelInfo,
    facts: Option<&'a Facts>,
    origin: Origin,
}

impl Entry<'_> {
    fn curated(&self) -> bool {
        self.origin == Origin::Catalog && self.facts.is_some_and(|f| f.curated)
    }

    fn rank(&self) -> f64 {
        self.facts.map_or(10_000.0, |f| f.rank)
    }
}

/// `Q8_0` in `model-Q8_0.gguf`.
fn quant(filename: &str) -> Option<String> {
    let stem = filename.strip_suffix(".gguf")?;
    let start = stem.rfind(['.', '-']).map_or(0, |i| i + 1);
    let last = stem[start..].to_uppercase();
    let digits = last.trim_start_matches('I').strip_prefix('Q');
    let known = digits.is_some_and(|d| d.starts_with(|c: char| c.is_ascii_digit()))
        || matches!(last.as_str(), "F16" | "BF16" | "F32");
    known.then_some(last)
}

fn origin(model: &ModelInfo) -> Origin {
    if model.is_custom {
        Origin::Custom
    } else if matches!(model.source, ModelSource::Url { .. }) {
        Origin::Legacy
    } else {
        Origin::Catalog
    }
}

/// Whether the speeds to show are a graphics card's.
fn accelerated(hub: &mut Hub) -> bool {
    if hub.wants("accelerators") {
        hub.ask("accelerators", |app| async move {
            Ok(shortcut::get_available_accelerators(app).await)
        });
    }
    let gpu = hub
        .answer::<AvailableAccelerators>("accelerators")
        .is_some_and(|a| !a.gpu_devices.is_empty());
    gpu && hub.settings.transcribe_accelerator != TranscribeAcceleratorSetting::Cpu
}

impl State {
    fn searching(&self) -> bool {
        !self.query.trim().is_empty() || self.preview || self.translate
    }

    fn matches(&self, entry: &Entry) -> bool {
        let model = entry.model;
        if self.preview && !model.supports_streaming
            || self.translate && !model.supports_translation
        {
            return false;
        }
        if self.query.trim().is_empty() {
            return true;
        }
        let mut hay = format!("{} {}", model.name, model.description);
        if model.supports_streaming {
            hay += " ";
            hay += t("modelTable.tags.preview");
        }
        if model.supports_translation {
            hay += " ";
            hay += t("modelTable.tags.translate");
        }
        for code in &model.supported_languages {
            hay += &format!(" {} {}", languages::name(code), languages::native(code));
        }
        let hay = hay.to_lowercase();
        self.query
            .to_lowercase()
            .split_whitespace()
            .all(|word| hay.contains(word))
    }

    fn read_facts(&mut self, hub: &Hub, spoken: &[String], cpu: bool) {
        let key = (spoken.to_vec(), cpu, hub.models.len());
        if self.facts_for.as_ref() != Some(&key) {
            let codes: Vec<String> = spoken.iter().map(|l| language_identity(l)).collect();
            self.facts = ranking::facts(&codes, cpu);
            self.facts_for = Some(key);
        }
    }
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let spoken = spoken_languages(hub);
    let fast = accelerated(hub);
    state.read_facts(hub, &spoken, !fast);
    let p = theme::of(ui);

    ui.horizontal(|ui| {
        ui.label(RichText::new(t("settings.models.title")).font(theme::title(22.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::link(ui, t("settings.models.changeLanguages")).clicked() {
                hub.page = Page::General;
            }
            ui.add(
                egui::Label::new(RichText::new(languages::join(&spoken)).color(p.muted)).truncate(),
            );
        });
    });
    ui.add_space(6.0);
    filters(ui, state, fast);
    ui.add_space(6.0);

    let models = hub.models.clone();
    let facts = state.facts.clone();
    let mut entries: Vec<Entry> = models
        .iter()
        .map(|model| Entry {
            model,
            facts: facts.get(&model.id),
            origin: origin(model),
        })
        .filter(|e| e.origin != Origin::Legacy || e.model.is_downloaded)
        .collect();
    entries.sort_by(|a, b| a.rank().total_cmp(&b.rank()));
    let untested_count = entries
        .iter()
        .filter(|e| !e.curated() && !e.model.is_downloaded)
        .count();
    let searching = state.searching();
    entries.retain(|e| state.matches(e));

    let current = hub.settings.selected_model.clone();
    let (mut yours, rest): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|e| e.model.is_downloaded);
    yours.sort_by_key(|e| (e.model.id != current, e.origin));
    let curated = rest.iter().filter(|e| e.curated());
    let (fits, partial): (Vec<&&Entry>, Vec<&&Entry>) =
        curated.partition(|e| e.facts.is_some_and(|f| f.missing.is_empty()));

    let nothing = entries.is_empty();
    if nothing {
        let text = if state.query.trim().is_empty() {
            t("modelTable.noFilterMatch").to_owned()
        } else {
            tf("modelTable.noMatch", &[("query", state.query.trim())])
        };
        ui.add_space(30.0);
        ui.vertical_centered(|ui| ui.label(RichText::new(text).color(p.muted)));
        return;
    }

    if !yours.is_empty() || !searching {
        let rescan = section(ui, t("settings.models.sections.yours"), true);
        if rescan {
            hub.later(|app| async move {
                rescan_local_models(app.state()).await?;
                crate::ui::post("models-updated", "null".into());
                Ok(())
            });
        }
        list(ui, |ui| {
            if yours.is_empty() {
                ui.add_space(14.0);
                ui.label(RichText::new(t("settings.models.emptyYours")).color(p.muted));
                ui.add_space(14.0);
            }
            let folded = !state.all_yours && !searching && yours.len() > YOURS_SHOWN;
            let shown = if folded { YOURS_SHOWN } else { yours.len() };
            for (i, entry) in yours[..shown].iter().enumerate() {
                row(ui, hub, state, entry, i == 0);
            }
            if !searching && yours.len() > YOURS_SHOWN {
                widgets::divider(ui);
                ui.add_space(8.0);
                let count = (yours.len() - YOURS_SHOWN).to_string();
                let text = if folded {
                    tf("settings.models.showMore", &[("count", &count)])
                } else {
                    t("settings.models.showFewer").to_owned()
                };
                if widgets::link(ui, &text).clicked() {
                    state.all_yours = folded;
                }
                ui.add_space(8.0);
            }
        });
    }
    if !fits.is_empty() {
        section(ui, t("settings.models.sections.fits"), false);
        list(ui, |ui| {
            for (i, entry) in fits.iter().enumerate() {
                row(ui, hub, state, entry, i == 0);
            }
        });
    }
    if !partial.is_empty() {
        section(ui, t("modelTable.missingLanguage"), false);
        list(ui, |ui| {
            for (i, entry) in partial.iter().enumerate() {
                row(ui, hub, state, entry, i == 0);
            }
        });
    }
    if !state.query.trim().is_empty() {
        let untested: Vec<_> = rest.iter().filter(|e| !e.curated()).collect();
        if !untested.is_empty() {
            section(ui, t("settings.models.sections.untested"), false);
            ui.label(
                RichText::new(t("settings.models.untestedNote"))
                    .font(theme::font(12.5))
                    .color(p.muted),
            );
            ui.add_space(4.0);
            list(ui, |ui| {
                for (i, entry) in untested.iter().enumerate() {
                    row(ui, hub, state, entry, i == 0);
                }
            });
        }
    } else if !searching && untested_count > 0 {
        ui.add_space(4.0);
        let text = tn("settings.models.untestedHidden", untested_count, &[]);
        ui.label(RichText::new(text).font(theme::font(12.5)).color(p.muted));
    }
}

fn filters(ui: &mut Ui, state: &mut State, fast: bool) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 250.0).max(180.0);
        let field = widgets::search_field(ui, &mut state.query, t("modelTable.search"), width);
        // Typing anywhere on the page searches.
        let free = ui.memory(|m| m.focused().is_none());
        let typed = ui.input(|i| {
            let text = i.events.iter().find_map(|e| match e {
                egui::Event::Text(text) if !text.trim().is_empty() => Some(text.clone()),
                _ => None,
            });
            text.filter(|_| !i.modifiers.command)
        });
        if let (true, Some(text)) = (free, typed) {
            state.query.push_str(&text);
            field.request_focus();
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !Popup::is_any_open(ui.ctx()) {
            state.query.clear();
        }
        let tags = [
            (&mut state.preview, "preview"),
            (&mut state.translate, "translate"),
        ];
        for (on, name) in tags {
            let label = RichText::new(t(&format!("modelTable.tags.{name}"))).font(theme::bold(12.5));
            if ui
                .selectable_label(*on, label)
                .on_hover_text(t(&format!("modelTable.tags.{name}Title")))
                .clicked()
            {
                *on = !*on;
            }
        }
        let help = widgets::icon_button(ui, Icon::Info, t("settings.models.legend.open"));
        Popup::menu(&help)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(330.0)
            .show(|ui| legend(ui, fast));
    });
}

/// A section's heading; true when its rescan button was pressed.
fn section(ui: &mut Ui, title: &str, rescan: bool) -> bool {
    ui.add_space(12.0);
    let pressed = ui
        .horizontal(|ui| {
            ui.label(RichText::new(title).font(theme::title(15.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                rescan
                    && widgets::icon_button(ui, Icon::Retry, t("settings.models.rescan.tooltip"))
                        .clicked()
            })
            .inner
        })
        .inner;
    ui.add_space(2.0);
    pressed
}

fn list(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    widgets::card(ui, "", add);
}

fn grade_color(ui: &Ui, letter: char) -> Color32 {
    let p = theme::of(ui);
    match letter {
        'A' => p.success,
        'B' => p.success.lerp_to_gamma(p.warning, 0.4),
        'C' => p.warning,
        _ => p.danger,
    }
}

/// Four bars, as many lit as the model is fast.
pub fn speed_bars(ui: &mut Ui, level: usize) -> egui::Response {
    let p = theme::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(22.0, 14.0), Sense::hover());
    for (i, height) in [5.0, 8.0, 11.0, 14.0].into_iter().enumerate() {
        let x = rect.left() + i as f32 * 6.0;
        let bar = Rect::from_min_max(
            pos2(x, rect.bottom() - height),
            pos2(x + 4.0, rect.bottom()),
        );
        let color = if i < level { p.primary } else { p.border };
        ui.painter().rect_filled(bar, 1.5, color);
    }
    response
}

pub fn grade_mark(ui: &mut Ui, facts: &Facts) {
    let p = theme::of(ui);
    let (text, color) = match &facts.overall {
        Grade::Measured { letter, label } => (label.as_str(), grade_color(ui, *letter)),
        Grade::Unmeasured => ("?", p.muted),
        Grade::Unsupported => ("–", p.muted),
    };
    widgets::pill(ui, text, color).on_hover_text(t("modelTable.accuracy"));
}

pub fn role_name(role: Role) -> &'static str {
    t(match role {
        Role::Recommended => "modelTable.roles.recommended",
        Role::Faster => "modelTable.roles.faster",
        Role::Accurate => "modelTable.roles.accurate",
    })
}

fn row(ui: &mut Ui, hub: &mut Hub, state: &mut State, entry: &Entry, first: bool) {
    if !first {
        widgets::divider(ui);
    }
    let model = entry.model;
    let id = model.id.as_str();
    let p = theme::of(ui);
    let active = hub.settings.selected_model == id;
    let loading = hub.switching.as_deref() == Some(id);
    let checking = hub.verifying.contains(id);
    let downloading = hub.is_downloading(id);
    let wanted = crate::ui::WANTED_MODEL.lock().unwrap().as_deref() == Some(id);
    // Another model can't take over while files are being transcribed.
    let usable = !hub.locked() || !model.is_downloaded || active;

    let top = ui.cursor().min;
    let width = ui.available_width();
    let height = 62.0;
    let rect = Rect::from_min_size(top, vec2(width, height));
    let whole = ui.interact(rect, ui.scope_id().with(("model", id)), Sense::click());
    whole.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, usable, active, &model.name)
    });
    let glow = ui.ctx().animate_bool(whole.id, whole.hovered() && usable && !active);
    let wash = rect.expand2(vec2(10.0, -3.0));
    ui.painter()
        .rect_filled(wash, 10.0, p.alt.gamma_multiply(glow));
    if whole.has_focus() {
        let stroke = egui::Stroke::new(2.0, p.primary);
        ui.painter()
            .rect_stroke(wash, 10.0, stroke, egui::StrokeKind::Inside);
    }

    // The mark at the left: in use, on disk, or to download.
    let center = pos2(rect.left() + 12.0, rect.center().y);
    let painter = ui.painter().clone();
    if loading || checking {
        ui.put(
            Rect::from_center_size(center, vec2(18.0, 18.0)),
            egui::Spinner::new().size(17.0).color(p.primary),
        );
    } else if model.is_downloaded {
        let on = ui.ctx().animate_bool(whole.id.with("on"), active);
        let ring = p.muted.lerp_to_gamma(p.primary, on);
        painter.circle_stroke(center, 8.0, egui::Stroke::new(1.6, ring));
        painter.circle_filled(center, 4.6 * on, p.primary);
    } else {
        let shape = Rect::from_center_size(center, vec2(17.0, 17.0));
        widgets::icon(&painter, shape, Icon::Download, if wanted { p.primary } else { p.muted });
    }

    let right = Rect::from_min_max(pos2(rect.right() - 230.0, rect.top()), rect.max);
    let left = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top()),
        pos2(right.left() - 6.0, rect.bottom()),
    );
    let name = painter.with_clip_rect(left).text(
        pos2(left.left(), rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        &model.name,
        theme::bold(14.0),
        p.text,
    );
    let role = entry.facts.and_then(|f| f.role);
    let tag = if active {
        Some((t("modelSelector.active"), p.success))
    } else {
        role.map(|r| (role_name(r), p.primary))
    };
    if let Some((text, color)) = tag.filter(|(text, _)| !text.is_empty()) {
        let at = Rect::from_min_size(pos2(name.right() + 8.0, name.center().y - 10.0), vec2(150.0, 20.0));
        widgets::inside(ui, at, Layout::left_to_right(Align::Center), |ui| {
            widgets::pill(ui, text, color)
        });
    }

    // Second line: what it is, or what is happening to it.
    let percent = hub.progress.get(id).map(|d| d.percentage);
    let mut line = if let Some(error) = hub.failed.get(id) {
        (error.clone(), p.danger)
    } else if checking {
        (t("onboarding.download.checking").to_owned(), p.muted)
    } else if loading {
        (t("settings.models.loading").to_owned(), p.muted)
    } else if downloading {
        let done = format!("{:.0}", percent.unwrap_or(0.0));
        let total = widgets::megabytes(model.size_mb * 1024 * 1024);
        let key = if wanted && !hub.locked() {
            "settings.models.downloadingThenUse"
        } else {
            "modelTable.downloadingLine"
        };
        (tf(key, &[("percent", &done), ("total", &total)]), p.primary)
    } else {
        let mut bits = Vec::new();
        match entry.origin {
            Origin::Custom => bits.push(t("modelTable.customLine").to_owned()),
            Origin::Legacy => bits.push(t("modelTable.legacyLine").to_owned()),
            Origin::Catalog => {}
        }
        if let Some(facts) = entry.facts.filter(|f| !f.missing.is_empty()) {
            let codes: Vec<String> = facts.missing.clone();
            bits.push(format!("− {}", languages::join(&codes)));
        }
        if model.supports_streaming {
            bits.push(t("modelTable.tags.preview").to_owned());
        }
        if model.supports_translation {
            bits.push(t("modelTable.tags.translate").to_owned());
        }
        bits.extend(quant(&model.filename));
        (bits.join(" · "), p.muted)
    };
    if line.0.is_empty() {
        line.0 = model.description.clone();
    }
    painter.with_clip_rect(left).text(
        pos2(left.left(), rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        &line.0,
        theme::font(12.0),
        line.1,
    );

    widgets::inside(ui, right, Layout::right_to_left(Align::Center), |ui| {
        if downloading {
            let label = tf("settings.models.cancelDownload", &[("name", &model.name)]);
            if widgets::icon_button(ui, Icon::Close, &label).clicked() {
                hub.stop_download(id);
            }
            widgets::progress(ui, 130.0, percent.map(|v| v as f32 / 100.0));
            return;
        }
        if model.is_downloaded {
            let label = tf("settings.models.deleteModel", &[("name", &model.name)]);
            let free = !hub.locked() && !loading;
            let pressed = ui
                .add_enabled_ui(free, |ui| widgets::icon_button(ui, Icon::Trash, &label))
                .inner
                .clicked();
            if pressed {
                state.deleting = Some(id.to_owned());
            }
        }
        let size = widgets::megabytes(model.size_mb * 1024 * 1024);
        ui.add_sized(
            vec2(58.0, 20.0),
            egui::Label::new(RichText::new(size).font(theme::font(12.5)).color(p.muted)),
        );
        if let Some(facts) = entry.facts {
            let level = ranking::speed_level(facts.wait);
            let words = if facts.wait.is_none() {
                t("modelTable.speedUntested").to_owned()
            } else {
                t(&format!("modelTable.speedWords.{level}")).to_owned()
            };
            speed_bars(ui, level).on_hover_text(words);
            ui.add_space(6.0);
            grade_mark(ui, facts);
        }
    });
    ui.advance_cursor_after_rect(rect);

    if state.deleting.as_deref() == Some(id) {
        confirm(ui, hub, state, model, active);
    } else if whole.clicked() && usable && !active && !downloading {
        hub.pick_model(id);
    } else if whole.clicked() && downloading {
        // Pressing it again makes it the one to switch to.
        hub.pick_model(id);
    }
}

fn confirm(ui: &mut Ui, hub: &mut Hub, state: &mut State, model: &ModelInfo, active: bool) {
    let p = theme::of(ui);
    let size = widgets::megabytes(model.size_mb * 1024 * 1024);
    let text = if active {
        tf("settings.models.deleteAskActive", &[("name", &model.name)])
    } else {
        tf(
            "settings.models.deleteAsk",
            &[("name", &model.name), ("size", &size)],
        )
    };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, Kind::Danger, t("common.delete")).clicked() {
                state.deleting = None;
                let id = model.id.clone();
                hub.later(|app| async move {
                    commands::models::delete_model(app.clone(), app.state(), app.state(), id).await
                });
            }
            if widgets::button(ui, Kind::Plain, t("settings.models.cancel")).clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape))
            {
                state.deleting = None;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(text).color(p.danger)).wrap());
            });
        });
    });
    ui.add_space(10.0);
}

/// What the grades and the bars mean.
fn legend(ui: &mut Ui, fast: bool) {
    let p = theme::of(ui);
    let note = |ui: &mut Ui, key: &str| {
        ui.label(RichText::new(t(key)).font(theme::font(12.0)).color(p.muted));
    };
    ui.set_width(330.0);
    ui.label(RichText::new(t("modelTable.accuracy")).font(theme::bold(14.0)));
    let mut low = 0.0;
    for (letter, max) in ranking::GRADE_CEILINGS.into_iter().chain([('F', f64::INFINITY)]) {
        let (min_text, max_text) = (format!("{low:.0}"), format!("{max:.0}"));
        let values = [("min", min_text.as_str()), ("max", max_text.as_str())];
        let text = match letter {
            'A' => tf("modelTable.rubric.under", &values),
            'F' => tf("modelTable.rubric.over", &values),
            _ => tf("modelTable.rubric.between", &values),
        };
        ui.horizontal(|ui| {
            widgets::pill(ui, &letter.to_string(), grade_color(ui, letter));
            ui.label(RichText::new(text).font(theme::font(12.5)));
        });
        low = max;
    }
    note(ui, "settings.models.legend.accuracyNote");
    ui.add_space(8.0);
    ui.label(RichText::new(t("modelTable.speed")).font(theme::bold(14.0)));
    let cut = ranking::SPEED_CUTOFFS;
    for level in (0..=4usize).rev() {
        let seconds = |i: usize| format!("{}", cut[i]);
        let text = match level {
            4 => tf("modelTable.rubric.underSeconds", &[("max", &seconds(0))]),
            0 => tf("modelTable.rubric.overSeconds", &[("min", &seconds(3))]),
            _ => tf(
                "modelTable.rubric.betweenSeconds",
                &[("min", &seconds(3 - level)), ("max", &seconds(4 - level))],
            ),
        };
        ui.horizontal(|ui| {
            speed_bars(ui, level);
            let name = t(&format!("modelTable.rubric.speedName.{level}"));
            ui.label(RichText::new(name).font(theme::bold(12.5)));
            ui.label(RichText::new(text).font(theme::font(12.5)).color(p.muted));
        });
    }
    note(
        ui,
        if fast {
            "settings.models.legend.speedNote.accelerated"
        } else {
            "settings.models.legend.speedNote.cpu"
        },
    );
}

#[cfg(test)]
mod tests {
    use super::quant;

    #[test]
    fn reads_the_quantization_from_the_name() {
        let cases = [
            ("nemotron-0.6b-Q8_0.gguf", Some("Q8_0")),
            ("a.Q4_K_M.gguf", Some("Q4_K_M")),
            ("a-iq4_xs.gguf", Some("IQ4_XS")),
            ("a-F16.gguf", Some("F16")),
            ("plain.gguf", None),
            ("model-Q8_0.bin", None),
        ];
        for (name, expected) in cases {
            assert_eq!(quant(name).as_deref(), expected, "{name}");
        }
    }
}
