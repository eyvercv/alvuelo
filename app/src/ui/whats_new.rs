//! The note shown once after an update.

use super::hub::Hub;
use super::i18n::{language, tf};
use super::widgets::{self, Icon};
use super::{i18n::t, theme};
use crate::shortcut;
use eframe::egui::{self, vec2, Align, Layout, RichText, Ui};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn note() -> &'static str {
    if language() == "es" {
        include_str!("../../resources/novedades/es.md")
    } else {
        include_str!("../../resources/novedades/en.md")
    }
}

/// The version whose note is still to be seen.
pub fn due(hub: &mut Hub) -> Option<String> {
    let s = &hub.settings;
    if !s.onboarding_completed || s.whats_new_last_seen_version == VERSION {
        return None;
    }
    // A first install has nothing to compare with, and a switched-off note stays off.
    if s.whats_new_last_seen_version.is_empty() || !s.show_whats_new_on_update {
        seen(hub);
        return None;
    }
    Some(VERSION.to_owned())
}

pub fn seen(hub: &mut Hub) {
    hub.run(|app| {
        shortcut::change_whats_new_last_seen_version_setting(app, VERSION.to_owned())
    });
}

/// shortcut: headings, lists and paragraphs only, add links when a note needs one.
fn markdown(ui: &mut Ui, text: &str) {
    let p = theme::of(ui);
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('#') {
            ui.add_space(8.0);
            let line = line.trim_start_matches('#').trim();
            ui.label(RichText::new(line).font(theme::bold(15.0)).color(p.text));
        } else if let Some(line) = line.strip_prefix("- ") {
            ui.horizontal_top(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(12.0, 18.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 2.5, p.primary);
                ui.add(egui::Label::new(RichText::new(line).font(theme::font(14.0))).wrap());
            });
        } else {
            ui.label(RichText::new(line).font(theme::font(14.0)).color(p.muted));
        }
    }
}

/// True once it is closed.
pub fn show(ctx: &egui::Context, version: &str) -> bool {
    let modal = egui::Modal::new(egui::Id::unique("whats new")).show(ctx, |ui| {
        ui.set_width(440.0);
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tf("whatsNew.title", &[("version", version)]))
                    .font(theme::title(22.0)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = widgets::icon_button(ui, Icon::Close, t("common.close")).clicked();
            });
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| markdown(ui, note()));
        close
    });
    modal.inner || modal.should_close()
}
