//! The main window: the glass bar, the page under it and the status line.

use super::hub::{Hub, Page};
use super::i18n::{t, tf};
use super::pages::{self, Pages};
use super::widgets::{self, icon, Icon};
use super::{anim, glass::Glass, notice_text, onboarding::Onboarding, theme, update, whats_new};
use crate::managers::transcription_jobs::{TranscriptionJobManager, TranscriptionJobStatus};
use crate::notices::{Notice, NoticeLevel};
use crate::shortcut;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Layout, Rect, RichText, Sense, Ui,
};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

const BAR_HEIGHT: f32 = 46.0;
const BAR_TOP: f32 = 12.0;

pub fn run(app: &AppHandle) -> eframe::Result {
    let (width, height) = crate::utils::MAIN_WINDOW_SIZE;
    let size = [width as f32, height as f32];
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Alvuelo")
        .with_app_id("my.eyver.alvuelo")
        .with_inner_size(size)
        .with_min_inner_size(size)
        .with_drag_and_drop(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../icons/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        renderer: eframe::Renderer::Glow,
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        })),
        // Intel's OpenGL driver spins a whole core while it waits for the screen; `wait_for_screen` sleeps.
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    let app = app.clone();
    eframe::run_native(
        "Alvuelo",
        options,
        Box::new(move |cc| Ok(Box::new(Window::new(&app, cc)))),
    )
}

struct Window {
    hub: Hub,
    glass: Glass,
    pages: Pages,
    onboarding: Option<Onboarding>,
    update: update::Updater,
    whats_new: Option<String>,
    dark: Option<bool>,
    transparent: bool,
    shown_at: f64,
    /// Notices shown as a passing toast, with the seconds they have left.
    passing: Vec<(Notice, f32)>,
    notices_open: bool,
}

impl Window {
    fn new(app: &AppHandle, cc: &eframe::CreationContext) -> Self {
        cc.egui_ctx.set_fonts(theme::fonts());
        *super::CONTEXT.lock().unwrap() = Some(cc.egui_ctx.clone());
        let mut hub = Hub::new(app);
        Self {
            onboarding: Onboarding::needed(&mut hub),
            whats_new: whats_new::due(&mut hub),
            update: update::Updater::new(&hub),
            hub,
            glass: Glass::new(cc.gl.as_ref()),
            pages: Pages::default(),
            dark: None,
            transparent: theme::transparency_on(),
            shown_at: 0.0,
            passing: Vec::new(),
            notices_open: false,
        }
    }

    fn nav(&self) -> Vec<(Page, Icon, &'static str)> {
        let s = &self.hub.settings;
        let mut items = vec![
            (Page::General, Icon::General, t("sidebar.general")),
            (Page::History, Icon::History, t("sidebar.history")),
            (Page::Models, Icon::Models, t("sidebar.models")),
            (Page::Advanced, Icon::Advanced, t("sidebar.advanced")),
        ];
        if s.post_process_enabled {
            let label = t("sidebar.postProcessing");
            items.push((Page::PostProcessing, Icon::Sparkle, label));
        }
        if s.debug_mode {
            items.push((Page::Debug, Icon::Bug, t("sidebar.debug")));
        }
        items.push((Page::About, Icon::Info, t("sidebar.about")));
        items
    }

    fn bar(&mut self, ui: &mut Ui) {
        let p = theme::of(ui);
        let items = self.nav();
        if !items.iter().any(|(page, ..)| *page == self.hub.page) {
            self.hub.page = Page::General;
        }
        let window = ui.ctx().content_rect();
        let widths: Vec<f32> = items
            .iter()
            .map(|(page, _, label)| {
                let on = ui.ctx().animate_bool_with_time(
                    Id::unique(("nav", *page as u8)),
                    *page == self.hub.page,
                    0.2,
                );
                let text = ui
                    .painter()
                    .layout_no_wrap(label.to_string(), theme::bold(13.0), p.text)
                    .size()
                    .x;
                38.0 + (text + 12.0) * on
            })
            .collect();
        let width = widths.iter().sum::<f32>() + 8.0;
        let rect = Rect::from_min_size(
            pos2(window.center().x - width / 2.0, window.top() + BAR_TOP),
            vec2(width, BAR_HEIGHT),
        );
        let glass = self.glass.clone();
        let transparent = self.transparent;
        egui::Area::new(Id::unique("bar"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                glass.paint(ui.painter(), rect, p, transparent);
                let mut x = rect.left() + 4.0;
                for ((page, shape, label), width) in items.into_iter().zip(widths) {
                    let on = page == self.hub.page;
                    let place = Rect::from_min_size(
                        pos2(x, rect.top() + 4.0),
                        vec2(width, BAR_HEIGHT - 8.0),
                    );
                    x += width;
                    let response = ui.interact(place, Id::unique(("tab", page as u8)), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Tab,
                            true,
                            on,
                            label,
                        )
                    });
                    if on {
                        ui.painter().rect_filled(place, 19.0, p.primary);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(place, 19.0, p.text.gamma_multiply(0.08));
                    }
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            place,
                            19.0,
                            egui::Stroke::new(2.0, p.primary),
                            egui::StrokeKind::Outside,
                        );
                    }
                    let ink = if on { p.on_primary } else { p.text };
                    let at = pos2(place.left() + 19.0, place.center().y);
                    icon(
                        ui.painter(),
                        Rect::from_center_size(at, vec2(18.0, 18.0)),
                        shape,
                        ink,
                    );
                    if width > 40.0 {
                        ui.painter().with_clip_rect(place).text(
                            pos2(place.left() + 35.0, place.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            theme::bold(13.0),
                            ink,
                        );
                    }
                    if on {
                        continue;
                    }
                    if response.on_hover_text(label).clicked() {
                        self.hub.page = page;
                        self.shown_at = ui.input(|i| i.time);
                    }
                }
            });
    }

    fn footer(&mut self, ui: &mut Ui) {
        let p = theme::of(ui);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            self.model_button(ui);
            self.job_status(ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .font(theme::font(12.0))
                        .color(p.muted),
                );
                self.update.show(ui, &mut self.hub);
                self.notice_chip(ui);
            });
        });
    }

    /// The footer's words for the model, their colour, and whether it's busy.
    fn model_state(&self, p: &theme::Palette) -> (String, Color32, bool) {
        let hub = &self.hub;
        let name = |id: &str| hub.model(id).map_or(String::new(), |m| m.name.clone());
        if let Some(id) = &hub.switching {
            let text = tf("modelSelector.loading", &[("modelName", &name(id))]);
            return (text, p.warning, true);
        }
        if let Some(id) = hub.verifying.iter().next() {
            let name = name(id);
            let text = if name.is_empty() {
                t("modelSelector.verifyingGeneric").to_owned()
            } else {
                tf("modelSelector.verifying", &[("modelName", &name)])
            };
            return (text, p.warning, true);
        }
        let count = hub.progress.len();
        if count > 1 {
            let text = tf(
                "modelSelector.downloadingMultiple",
                &[("count", &count.to_string())],
            );
            return (text, p.warning, true);
        }
        if let Some(progress) = hub.progress.values().next() {
            let percent = format!("{:.0}", progress.percentage);
            let text = tf("modelSelector.downloading", &[("percentage", &percent)]);
            return (text, p.warning, true);
        }
        if hub.model_error {
            return (t("modelSelector.modelError").to_owned(), p.danger, false);
        }
        match hub.current_model() {
            Some(model) => (model.name.clone(), p.success, false),
            None => {
                let text = t("modelSelector.noModelDownloadRequired").to_owned();
                (text, p.danger, false)
            }
        }
    }

    fn model_button(&mut self, ui: &mut Ui) {
        let p = theme::of(ui);
        let (text, color, busy) = self.model_state(p);
        let galley = ui
            .painter()
            .layout_no_wrap(text.clone(), theme::bold(12.5), p.text);
        let (rect, response) =
            ui.allocate_exact_size(vec2(galley.size().x + 46.0, 28.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &text));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 14.0, p.alt);
        }
        let pulse = if busy && anim::animations_on() {
            ui.ctx().request_repaint();
            0.6 + 0.4 * (ui.input(|i| i.time) * 5.0).sin() as f32
        } else {
            1.0
        };
        ui.painter().circle_filled(
            rect.left_center() + vec2(13.0, 0.0),
            3.5,
            color.gamma_multiply(pulse),
        );
        let at = pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, p.text);
        icon(
            ui.painter(),
            Rect::from_center_size(rect.right_center() - vec2(12.0, 0.0), vec2(12.0, 12.0)),
            Icon::Down,
            p.muted,
        );
        let hub = &mut self.hub;
        let mut chosen = None;
        egui::Popup::menu(&response).width(280.0).show(|ui| {
            let locked = hub.locked();
            if locked {
                let why = t("modelSelector.lockedWhileTranscribing");
                ui.label(RichText::new(why).font(theme::font(12.0)).color(p.muted));
            }
            let ready: Vec<_> = hub.models.iter().filter(|m| m.is_downloaded).collect();
            if ready.is_empty() {
                ui.label(t("modelSelector.noModelsAvailable"));
            }
            ui.add_enabled_ui(!locked, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for model in ready {
                            let beside = if model.supports_streaming {
                                t("modelSelector.streaming")
                            } else if model.is_custom {
                                t("modelSelector.custom")
                            } else {
                                ""
                            };
                            let on = model.id == hub.settings.selected_model;
                            if super::languages::option(ui, &model.name, beside, on).clicked() {
                                chosen = Some(model.id.clone());
                            }
                        }
                    });
            });
            ui.separator();
            if super::languages::option(ui, t("sidebar.models"), "", false).clicked() {
                chosen = Some(String::new());
            }
        });
        match chosen.as_deref() {
            Some("") => hub.page = Page::Models,
            Some(id) => hub.pick_model(id),
            None => {}
        }
    }

    fn job_status(&mut self, ui: &mut Ui) {
        if self.hub.jobs.is_empty() {
            return;
        }
        let running = self.hub.jobs.values().find_map(|status| match status {
            TranscriptionJobStatus::Running { percent } => Some(percent.to_string()),
            _ => None,
        });
        let text = match running {
            Some(percent) => tf(
                "settings.history.transcribingPercent",
                &[("percent", &percent)],
            ),
            None => t("settings.history.waiting").to_owned(),
        };
        if widgets::link(ui, &text).clicked() {
            self.hub.page = Page::History;
        }
    }

    fn notice_chip(&mut self, ui: &mut Ui) {
        if self.hub.notices.is_empty() {
            self.notices_open = false;
            return;
        }
        let p = theme::of(ui);
        let is_error = |n: &&Notice| n.level == NoticeLevel::Error;
        let errors = self.hub.notices.iter().filter(is_error).count();
        let color = if errors > 0 { p.danger } else { p.warning };
        let (rect, response) = ui.allocate_exact_size(vec2(44.0, 26.0), Sense::click());
        let count = self.hub.notices.len().to_string();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &count));
        ui.painter()
            .rect_filled(rect, 13.0, color.gamma_multiply(0.14));
        icon(
            ui.painter(),
            Rect::from_center_size(rect.left_center() + vec2(15.0, 0.0), vec2(14.0, 14.0)),
            Icon::Alert,
            color,
        );
        ui.painter().text(
            rect.right_center() - vec2(13.0, 0.0),
            Align2::CENTER_CENTER,
            &count,
            theme::bold(12.0),
            color,
        );
        if response.clicked() {
            self.notices_open = !self.notices_open;
        }
        let mut closed = None;
        let notices = &self.hub.notices;
        egui::Popup::from_response(&response)
            .open_bool(&mut self.notices_open)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(330.0)
            .show(|ui| {
                for notice in notices {
                    if notice_card(ui, notice) {
                        closed = Some(notice.clone());
                    }
                }
            });
        if let Some(notice) = closed {
            self.dismiss(&notice);
        }
    }

    fn dismiss(&mut self, notice: &Notice) {
        self.passing
            .retain(|(n, _)| n.code != notice.code || n.source != notice.source);
        crate::notices::dismiss_notice(self.hub.app.clone(), notice.source, notice.code);
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        for notice in std::mem::take(&mut self.hub.raised) {
            self.passing
                .retain(|(n, _)| n.code != notice.code || n.source != notice.source);
            self.passing.push((notice, 8.0));
        }
        let active = &self.hub.notices;
        self.passing.retain(|(n, left)| {
            let alive = active.iter().any(|a| a.code == n.code && a.source == n.source);
            alive && *left > 0.0
        });
        self.hub.toasts.retain(|toast| toast.left > 0.0);
        if self.passing.is_empty() && self.hub.toasts.is_empty() {
            return;
        }
        let time = ctx.input(|i| i.stable_dt).min(0.1);
        let mut closed = None;
        let area = egui::Area::new(Id::unique("toasts"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -56.0))
            .show(ctx, |ui| {
                ui.set_width(330.0);
                for (notice, _) in &self.passing {
                    if notice_card(ui, notice) {
                        closed = Some(notice.clone());
                    }
                }
                let p = theme::of(ui);
                for toast in &mut self.hub.toasts {
                    let (shape, color) = if toast.error {
                        (Icon::Alert, p.danger)
                    } else {
                        (Icon::Check, p.success)
                    };
                    if message(ui, shape, color, &toast.text, None) {
                        toast.left = 0.0;
                    }
                }
            });
        // Reading one keeps it: the clock stops under the pointer.
        if !area.response.contains_pointer() {
            for (_, left) in &mut self.passing {
                *left -= time;
            }
            for toast in &mut self.hub.toasts {
                toast.left -= time;
            }
        }
        ctx.request_repaint_after_secs(0.05);
        if let Some(notice) = closed {
            self.dismiss(&notice);
        }
    }

    fn files(&mut self, ctx: &egui::Context) {
        let (over, dropped) = ctx.input(|i| {
            let paths = i.raw.dropped_files.iter().map(|f| f.path().to_path_buf());
            (!i.raw.hovered_files.is_empty(), paths.collect::<Vec<_>>())
        });
        if over {
            let p = theme::palette(ctx.global_style().visuals.dark_mode);
            let rect = ctx.content_rect();
            let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("drop"));
            let painter = ctx.layer_painter(layer);
            painter.rect_filled(rect, 0.0, p.bg.gamma_multiply(0.94));
            painter.rect_stroke(
                rect.shrink(18.0),
                18.0,
                egui::Stroke::new(2.0, p.primary),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                t("settings.history.dropTitle"),
                theme::title(22.0),
                p.text,
            );
        }
        for path in dropped {
            transcribe_file(&mut self.hub, path);
        }
    }
}

/// Reads the file into History and queues it.
pub fn transcribe_file(hub: &mut Hub, path: PathBuf) {
    hub.page = Page::History;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    super::post("reading-file", serde_json::json!(name).to_string());
    let jobs = Arc::clone(&hub.app.state::<Arc<TranscriptionJobManager>>());
    std::thread::spawn(move || {
        let result = jobs.transcribe_file(path);
        super::post("file-read", serde_json::json!(name).to_string());
        if let Err(error) = result {
            log::error!("Could not read a file for transcription: {error}");
            let text = serde_json::json!(error.to_string()).to_string();
            super::post("ui-error", text);
        }
    });
}

fn notice_card(ui: &mut Ui, notice: &Notice) -> bool {
    let p = theme::of(ui);
    let color = match notice.level {
        NoticeLevel::Error => p.danger,
        NoticeLevel::Warning => p.warning,
    };
    let (title, text) = notice_text::text(notice);
    message(ui, Icon::Alert, color, title, text.as_deref())
}

/// A small floating card; true when its close button is pressed.
fn message(ui: &mut Ui, shape: Icon, color: Color32, title: &str, text: Option<&str>) -> bool {
    let p = theme::of(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(12)
        .inner_margin(12)
        .shadow(ui.visuals().popup_shadow)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icon(ui.painter(), rect, shape, color);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 38.0);
                    ui.label(RichText::new(title).font(theme::bold(13.5)));
                    if let Some(text) = text {
                        ui.label(RichText::new(text).font(theme::font(12.5)).color(p.muted));
                    }
                });
                widgets::icon_button(ui, Icon::Close, t("common.close")).clicked()
            })
            .inner
        })
        .inner
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::wait_for_screen();
        self.hub.begin();
        // Also during the welcome, which has no footer to show it in.
        self.update.follow(ctx, &mut self.hub);
        let dark = super::is_dark(&self.hub.app);
        if self.dark != Some(dark) {
            self.dark = Some(dark);
            self.transparent = theme::transparency_on();
            theme::apply(ctx, dark);
            super::overlay::send(super::overlay::Msg::Look);
        }
        // The system's theme can change without an event reaching us.
        ctx.request_repaint_after_secs(1.0);
        let keys = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
        if ctx.input_mut(|i| i.consume_key(keys, egui::Key::D)) {
            let on = !self.hub.settings.debug_mode;
            self.hub
                .run(|app| shortcut::change_debug_mode_setting(app, on));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(onboarding) = &mut self.onboarding {
            if onboarding.show(ui, &mut self.hub) {
                self.onboarding = None;
                self.hub.reload();
                self.shown_at = ctx.input(|i| i.time);
            }
            self.toasts(&ctx);
            return;
        }
        let bottom = egui::Frame::new()
            .fill(theme::of(ui).surface)
            .inner_margin(egui::Margin::symmetric(12, 0));
        egui::Panel::bottom("status")
            .exact_size(42.0)
            .resizable(false)
            .frame(bottom)
            .show(ui, |ui| self.footer(ui));
        let page = self.hub.page;
        let since = (ctx.input(|i| i.time) - self.shown_at) as f32;
        let enter = if anim::animations_on() && since < 0.2 {
            ctx.request_repaint();
            anim::ease_out((since / 0.2).max(0.0))
        } else {
            1.0
        };
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("page", page as u8))
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.multiply_opacity(0.2 + 0.8 * enter);
                    let side = ((ui.available_width() - 660.0) / 2.0).max(22.0);
                    ui.add_space(BAR_TOP + BAR_HEIGHT + 14.0 + 10.0 * (1.0 - enter));
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(side);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.set_width(ui.available_width() - side);
                            self.pages.show(ui, &mut self.hub);
                            ui.add_space(24.0);
                        });
                    });
                });
        });
        self.bar(ui);
        self.files(&ctx);
        self.toasts(&ctx);
        if self.hub.page != page {
            self.pages.shortcut.stop(&mut self.hub);
            self.shown_at = ctx.input(|i| i.time);
        }
        match self.pages.request.take() {
            Some(pages::Request::WhatsNew) => {
                self.whats_new = Some(env!("CARGO_PKG_VERSION").to_owned())
            }
            Some(pages::Request::Onboarding(step)) => {
                self.onboarding = Some(Onboarding::open(&mut self.hub, step))
            }
            None => {}
        }
        if let Some(version) = &self.whats_new {
            if whats_new::show(&ctx, version) {
                whats_new::seen(&mut self.hub);
                self.whats_new = None;
            }
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.pages.shortcut.stop(&mut self.hub);
        if let Some(gl) = gl {
            self.glass.destroy(gl);
        }
    }
}
