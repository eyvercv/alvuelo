//! The animated, step-by-step installer and uninstaller. They share Alvuelo's
//! own colours, type and controls.

#[allow(dead_code)]
#[path = "../../app/src/ui/anim.rs"]
mod anim;
#[allow(dead_code)]
#[path = "../../app/src/ui/theme.rs"]
mod theme;
#[allow(dead_code)]
#[path = "../../app/src/ui/widgets.rs"]
mod widgets;

pub mod tarea;

use anim::{animations_on, ease_out, Anim};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke,
    Ui, UiBuilder, Vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;
use tarea::Plan;
use widgets::{Icon, Kind};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 460.0;

struct Words {
    title: &'static str,
    tagline: &'static str,
    start: &'static str,
    update: &'static str,
    back: &'static str,
    install: &'static str,
    where_title: &'static str,
    where_about: &'static str,
    change: &'static str,
    desktop: &'static str,
    license: &'static str,
    working: &'static str,
    working_about: &'static str,
    done: &'static str,
    done_about: &'static str,
    open: &'static str,
    close: &'static str,
    failed: &'static str,
    retry: &'static str,
    remove_title: &'static str,
    remove_about: &'static str,
    remove_data: &'static str,
    remove_models: &'static str,
    remove: &'static str,
    keep: &'static str,
    removing: &'static str,
    removed: &'static str,
    removed_about: &'static str,
}

const ES: Words = Words {
    title: "Instalar Alvuelo",
    tagline: "Hablas y ya está escrito",
    start: "Empezar",
    update: "Actualizar",
    back: "Atrás",
    install: "Instalar",
    where_title: "¿Dónde lo ponemos?",
    where_about: "Solo para tu usuario, sin permisos de administrador.",
    change: "Cambiar",
    desktop: "Acceso directo en el escritorio",
    license: "Código abierto con licencia MIT.",
    working: "Instalando",
    working_about: "Tu voz nunca sale de este equipo.",
    done: "Todo listo",
    done_about: "Al abrirlo eliges tus idiomas y haces la primera prueba.",
    open: "Abrir Alvuelo",
    close: "Cerrar",
    failed: "No se pudo terminar",
    retry: "Reintentar",
    remove_title: "¿Quitar Alvuelo?",
    remove_about: "Se borran el programa y sus accesos directos.",
    remove_data: "Borrar también mis ajustes, historial y grabaciones",
    remove_models: "Los modelos de voz se quedan en la carpeta de Hugging Face, que otras apps comparten.",
    remove: "Quitar",
    keep: "Conservar",
    removing: "Quitando Alvuelo",
    removed: "Alvuelo ya no está",
    removed_about: "Gracias por haberlo probado.",
};

const EN: Words = Words {
    title: "Install Alvuelo",
    tagline: "You speak and it's already written",
    start: "Start",
    update: "Update",
    back: "Back",
    install: "Install",
    where_title: "Where should it go?",
    where_about: "Only for your user, no administrator rights needed.",
    change: "Change",
    desktop: "Desktop shortcut",
    license: "Open source under the MIT licence.",
    working: "Installing",
    working_about: "Your voice never leaves this computer.",
    done: "All set",
    done_about: "Open it to choose your languages and try it for the first time.",
    open: "Open Alvuelo",
    close: "Close",
    failed: "It could not finish",
    retry: "Try again",
    remove_title: "Remove Alvuelo?",
    remove_about: "This deletes the program and its shortcuts.",
    remove_data: "Also delete my settings, history and recordings",
    remove_models: "Speech models stay in the Hugging Face folder, which other apps share.",
    remove: "Remove",
    keep: "Keep it",
    removing: "Removing Alvuelo",
    removed: "Alvuelo is gone",
    removed_about: "Thank you for trying it.",
};

// shortcut: the installer speaks Spanish and English only, the app has 29;
// add a table here when someone asks for another.
fn words() -> &'static Words {
    let mut name = [0u16; 85];
    let length = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    if name.starts_with("es") {
        &ES
    } else {
        &EN
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Welcome,
    Where,
    Working,
    Done,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Install,
    /// Started by the app: no questions, and it opens again at the end.
    Update,
    Uninstall,
}

enum Report {
    Progress(f32),
    End(Result<(), String>),
}

struct Setup {
    mode: Mode,
    words: &'static Words,
    payload: &'static [u8],
    step: Step,
    entered: Instant,
    folder: PathBuf,
    again: bool,
    desktop: bool,
    with_data: bool,
    reports: Option<Receiver<Report>>,
    progress: Anim,
    ended: bool,
    error: Option<String>,
}

pub fn run(mode: Mode, payload: &'static [u8], folder: PathBuf) -> eframe::Result {
    let words = words();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../app/icons/icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([WIDTH, HEIGHT])
        .with_resizable(false)
        .with_maximize_button(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        // Intel's OpenGL driver spins a whole core while it waits for the screen; `wait_for_screen` sleeps.
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    let title = if mode == Mode::Uninstall { "Alvuelo" } else { words.title };
    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_fonts(theme::fonts());
            theme::apply(&cc.egui_ctx, theme::windows_is_dark());
            let mut setup = Setup {
                mode,
                words,
                payload,
                step: Step::Welcome,
                entered: Instant::now(),
                folder,
                again: tarea::installed().is_some(),
                desktop: true,
                with_data: false,
                reports: None,
                progress: Anim::new(0.0),
                ended: false,
                error: None,
            };
            if mode == Mode::Update {
                setup.work(&cc.egui_ctx);
            }
            Ok(Box::new(setup))
        }),
    )
}

impl Setup {
    fn go(&mut self, step: Step) {
        self.step = step;
        self.entered = Instant::now();
    }

    fn work(&mut self, ctx: &egui::Context) {
        self.go(Step::Working);
        self.progress.jump(0.0);
        self.ended = false;
        self.error = None;
        let (send, receive) = channel();
        self.reports = Some(receive);
        let (mode, payload, with_data) = (self.mode, self.payload, self.with_data);
        let plan = Plan {
            folder: self.folder.clone(),
            desktop: (mode == Mode::Install).then_some(self.desktop),
        };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |f: f32| {
                let _ = send.send(Report::Progress(f));
                ctx.request_repaint();
            };
            let end = match mode {
                Mode::Uninstall => tarea::uninstall(&plan.folder, with_data, &report),
                _ => tarea::install(payload, &plan, &report),
            };
            let _ = send.send(Report::End(end));
            ctx.request_repaint();
        });
    }

    fn listen(&mut self, ctx: &egui::Context) {
        let mut newest = None;
        for report in self.reports.iter().flat_map(|r| r.try_iter()) {
            match report {
                Report::Progress(f) => newest = Some(f),
                Report::End(Ok(())) => {
                    newest = Some(1.0);
                    self.ended = true;
                }
                Report::End(Err(error)) => self.error = Some(error),
            }
        }
        if let Some(f) = newest {
            self.progress.go(f, 900);
        }
        if self.step == Step::Working && self.ended && !self.progress.moving() {
            self.ended = false;
            self.reports = None;
            if self.mode == Mode::Update {
                let _ = tarea::open_app(&self.folder);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.go(Step::Done);
            }
        }
    }

    fn seconds(&self) -> f32 {
        self.entered.elapsed().as_secs_f32()
    }

    /// Wings land one after the other, then beat twice.
    fn welcome(&mut self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let t = if animations_on() { self.seconds() } else { 9.0 };
        let fly = ease_out(t / 0.9);
        let beat = ((t - 0.2) * 7.0).sin().abs() * (1.0 - (t - 0.2) / 1.5).clamp(0.0, 1.0);
        let idle = ((t * 1.1).sin().max(0.0)).powi(12) * 0.5 * (t > 2.0) as u8 as f32;
        let home = pos2(body.center().x, body.top() + 112.0);
        let at = home + vec2(-190.0 * (1.0 - fly), 90.0 * (1.0 - fly) - 50.0 * (fly * 3.14).sin());
        let box_ = Rect::from_center_size(at, Vec2::splat(120.0 * (0.4 + 0.6 * fly)));
        sound(ui, body, t);
        widgets::mark(ui.painter(), box_, p.accent, p.primary, beat + idle);
        let appear = |delay: f32| ease_out((t - delay) / 0.5);
        write_line(ui, body.center().x, body.top() + 206.0, "Alvuelo", theme::title(44.0), p.text, appear(0.45));
        write_line(
            ui,
            body.center().x,
            body.top() + 252.0,
            self.words.tagline,
            theme::font(18.0),
            p.muted,
            appear(0.6),
        );
    }

    fn place(&mut self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let words = self.words;
        widgets::inside(ui, body.shrink2(vec2(56.0, 14.0)), Layout::top_down(Align::Min), |ui| {
            ui.label(RichText::new(words.where_title).font(theme::title(28.0)));
            ui.label(RichText::new(words.where_about).font(theme::font(15.0)).color(p.muted));
            ui.add_space(22.0);
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(14)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                        widgets::icon(ui.painter(), rect, Icon::Folder, p.primary);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let pressed = widgets::button(ui, Kind::Plain, words.change).clicked();
                            if pressed {
                                let from = self.folder.parent().unwrap_or(&self.folder);
                                let picked = rfd::FileDialog::new().set_directory(from).pick_folder();
                                if let Some(picked) = picked {
                                    self.folder = tarea::own_folder(&picked);
                                }
                            }
                            let path = self.folder.display().to_string();
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(&path).truncate()).on_hover_text(&path);
                            });
                        });
                    });
                });
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(14)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(words.desktop).font(theme::bold(14.0)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::toggle(ui, self.desktop, words.desktop).clicked() {
                                self.desktop = !self.desktop;
                            }
                        });
                    });
                });
            ui.add_space(18.0);
            ui.label(RichText::new(words.license).font(theme::font(12.5)).color(p.muted));
        });
    }

    fn goodbye(&mut self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let words = self.words;
        widgets::inside(ui, body.shrink2(vec2(56.0, 14.0)), Layout::top_down(Align::Min), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
            widgets::mark(ui.painter(), rect, p.accent, p.primary, 0.0);
            ui.add_space(10.0);
            ui.label(RichText::new(words.remove_title).font(theme::title(28.0)));
            ui.label(RichText::new(words.remove_about).font(theme::font(15.0)).color(p.muted));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(words.remove_data).font(theme::bold(14.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::toggle(ui, self.with_data, words.remove_data).clicked() {
                        self.with_data = !self.with_data;
                    }
                });
            });
            ui.add_space(10.0);
            ui.label(RichText::new(words.remove_models).font(theme::font(12.5)).color(p.muted));
        });
    }

    /// The wings carry the voice from the left and leave it written on the right.
    fn working(&mut self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let words = self.words;
        let done = self.progress.value();
        let t = if animations_on() { self.seconds() } else { 0.8 };
        let scene = Rect::from_center_size(
            pos2(body.center().x, body.top() + 118.0),
            vec2(480.0, 150.0),
        );
        let left = Rect::from_center_size(pos2(scene.left() + 50.0, scene.center().y), vec2(84.0, 74.0));
        bars(ui, left, t, p.accent);
        let page = Rect::from_center_size(
            pos2(scene.right() - 62.0, scene.center().y),
            vec2(124.0, 142.0),
        );
        ui.painter()
            .rect(page, 12.0, p.surface, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        let shown = if self.mode == Mode::Uninstall { 1.0 - done } else { done };
        for (i, part) in [0.9, 0.7, 1.0, 0.55, 0.85, 0.4].into_iter().enumerate() {
            let fill = (shown * 6.0 - i as f32).clamp(0.0, 1.0);
            let at = pos2(page.left() + 16.0, page.top() + 22.0 + i as f32 * 18.0);
            let line = Rect::from_min_size(at, vec2((page.width() - 32.0) * part, 7.0));
            ui.painter().rect_filled(line, 3.5, p.alt);
            let inked = line.with_max_x(line.left() + line.width() * fill);
            if fill > 0.0 {
                ui.painter().rect_filled(inked, 3.5, p.primary);
            }
        }
        let trip = (t / 1.5).fract();
        let (from, to) = (left.right() + 10.0, page.left() - 10.0);
        let path = |k: f32| {
            let k = k.clamp(0.0, 1.0);
            pos2(egui::lerp(from..=to, k), scene.center().y - 46.0 * (k * 3.1416).sin())
        };
        let eased = trip * trip * (3.0 - 2.0 * trip);
        for i in 1..=3 {
            let behind = eased - i as f32 * 0.07;
            if behind > 0.0 {
                let faint = p.primary.gamma_multiply(0.35 - 0.1 * i as f32);
                ui.painter().circle_filled(path(behind), 5.0 - i as f32, faint);
            }
        }
        let size = 46.0 * (trip.min(1.0 - trip) * 8.0).clamp(0.0, 1.0);
        let wings = Rect::from_center_size(path(eased), Vec2::splat(size));
        widgets::mark(ui.painter(), wings, p.accent, p.primary, (t * 13.0).sin().abs());

        let mut text = ui.new_child(
            UiBuilder::new()
                .max_rect(body.with_min_y(scene.bottom() + 18.0))
                .layout(Layout::top_down(Align::Center)),
        );
        let ui = &mut text;
        if let Some(error) = &self.error {
            ui.label(RichText::new(words.failed).font(theme::title(24.0)).color(p.danger));
            ui.add(egui::Label::new(RichText::new(error).color(p.muted)).wrap());
            return;
        }
        let title = if self.mode == Mode::Uninstall { words.removing } else { words.working };
        ui.label(RichText::new(title).font(theme::title(24.0)));
        if self.mode != Mode::Uninstall {
            ui.label(RichText::new(words.working_about).font(theme::font(14.5)).color(p.muted));
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 380.0) / 2.0);
            widgets::progress(ui, 320.0, Some(done));
            let percent = format!("{:.0} %", done * 100.0);
            ui.label(RichText::new(percent).font(theme::bold(13.5)).color(p.muted));
        });
        ui.ctx().request_repaint();
    }

    /// The wings settle and a few feathers go off around them.
    fn finished(&mut self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let words = self.words;
        let t = if animations_on() { self.seconds() } else { 9.0 };
        let center = pos2(body.center().x, body.top() + 112.0);
        let out = ease_out(t / 1.1);
        let gone = (1.0 - (t - 0.25) / 1.0).clamp(0.0, 1.0);
        if self.mode != Mode::Uninstall && gone > 0.0 {
            for i in 0..14 {
                let angle = i as f32 / 14.0 * std::f32::consts::TAU + 0.2;
                let reach = 60.0 + 70.0 * out * (0.8 + 0.2 * (i % 3) as f32);
                let at = center + vec2(angle.cos(), angle.sin()) * reach;
                let color = [p.primary, p.accent, p.warning][i % 3].gamma_multiply(gone);
                let along = vec2(angle.cos(), angle.sin()) * 8.0;
                let side = along.rot90() * 0.35;
                ui.painter().add(Shape::convex_polygon(
                    vec![at - along, at + side, at + along, at - side],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        let pop = 0.7 + 0.3 * ease_out(t / 0.45);
        let beat = (t * 9.0).sin().abs() * (1.0 - t / 1.1).clamp(0.0, 1.0);
        // Leaving: it flies off instead.
        let away = if self.mode == Mode::Uninstall { (t / 1.6).clamp(0.0, 1.0).powi(2) } else { 0.0 };
        let at = center + vec2(380.0, -190.0) * away;
        let color = |c: Color32| c.gamma_multiply(1.0 - away);
        widgets::mark(
            ui.painter(),
            Rect::from_center_size(at, Vec2::splat(112.0 * pop)),
            color(p.accent),
            color(p.primary),
            if away > 0.0 && away < 1.0 { (t * 12.0).sin().abs() } else { beat },
        );
        let (title, about) = match self.mode {
            Mode::Uninstall => (words.removed, words.removed_about),
            _ => (words.done, words.done_about),
        };
        let appear = |delay: f32| ease_out((t - delay) / 0.45);
        let x = body.center().x;
        write_line(ui, x, body.top() + 210.0, title, theme::title(34.0), p.text, appear(0.2));
        write_line(ui, x, body.top() + 252.0, about, theme::font(16.0), p.muted, appear(0.32));
    }

    /// Back and next, as pressed.
    fn foot(&mut self, ui: &mut Ui, rect: Rect) -> (bool, bool) {
        let words = self.words;
        let uninstall = self.mode == Mode::Uninstall;
        let (back, next) = match self.step {
            Step::Welcome if uninstall => (Some(words.keep), Some(words.remove)),
            Step::Welcome if self.again => (None, Some(words.update)),
            Step::Welcome => (None, Some(words.start)),
            Step::Where => (Some(words.back), Some(words.install)),
            Step::Working if self.error.is_some() => (Some(words.close), Some(words.retry)),
            Step::Working => (None, None),
            Step::Done if uninstall => (None, Some(words.close)),
            Step::Done => (Some(words.close), Some(words.open)),
        };
        let (mut went_back, mut went_on) = (false, false);
        let place = rect.shrink2(vec2(26.0, 14.0));
        widgets::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
            if let Some(text) = back {
                went_back = widgets::button(ui, Kind::Ghost, text).clicked();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(text) = next {
                    went_on = widgets::big_button(ui, text).clicked();
                }
            });
        });
        // Enter never removes anything by itself.
        let free = ui.ctx().memory(|m| m.focused().is_none());
        let enter = free && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let asks = uninstall && self.step == Step::Welcome;
        (went_back, went_on || (enter && next.is_some() && !asks))
    }
}

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        theme::wait_for_screen();
        let ctx = ui.ctx().clone();
        self.listen(&ctx);
        let p = theme::of(ui);
        let full = ui.ctx().content_rect();
        ui.painter().rect_filled(full, 0.0, p.bg);
        let foot = full.with_min_y(full.bottom() - 78.0);
        let body = Rect::from_min_max(full.min + vec2(0.0, 34.0), foot.right_top());
        if self.mode == Mode::Install {
            steps(ui, full, self.step as usize);
        }
        let enter = if animations_on() { ease_out(self.seconds() / 0.34) } else { 1.0 };
        let placed = body.translate(vec2(0.0, 12.0 * (1.0 - enter)));
        let mut page = ui.new_child(UiBuilder::new().max_rect(placed));
        page.set_opacity(enter);
        match self.step {
            Step::Welcome if self.mode == Mode::Uninstall => self.goodbye(&mut page, placed),
            Step::Welcome => self.welcome(&mut page, placed),
            Step::Where => self.place(&mut page, placed),
            Step::Working => self.working(&mut page, placed),
            Step::Done => self.finished(&mut page, placed),
        }
        if animations_on() && (self.step == Step::Welcome || self.seconds() < 2.5) {
            ctx.request_repaint();
        }
        if self.step == Step::Welcome {
            let es = std::ptr::eq(self.words, &ES);
            let place = full.with_max_y(full.top() + 44.0).shrink2(vec2(12.0, 5.0));
            widgets::inside(ui, place, Layout::right_to_left(Align::Center), |ui| {
                let other = if es { "English" } else { "Español" };
                if widgets::button(ui, Kind::Ghost, other).clicked() {
                    self.words = if es { &EN } else { &ES };
                }
            });
        }
        let (back, next) = self.foot(ui, foot);
        let close = || ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        if back {
            match self.step {
                Step::Where => self.go(Step::Welcome),
                _ => close(),
            }
        }
        if next {
            match (self.step, self.mode) {
                (Step::Welcome, Mode::Uninstall) => self.work(&ctx),
                (Step::Welcome, _) if self.again => {
                    self.mode = Mode::Update;
                    self.work(&ctx);
                }
                (Step::Welcome, _) => self.go(Step::Where),
                (Step::Where | Step::Working, _) => self.work(&ctx),
                (Step::Done, Mode::Uninstall) => close(),
                (Step::Done, _) => match tarea::open_app(&self.folder) {
                    Ok(()) => close(),
                    Err(error) => {
                        self.go(Step::Working);
                        self.error = Some(error);
                    }
                },
            }
        }
    }
}

fn steps(ui: &Ui, full: Rect, now: usize) {
    let p = theme::of(ui);
    let mut x = full.center().x - (28.0 + 3.0 * 14.0 + 3.0 * 6.0) / 2.0;
    for i in 0..4 {
        let k = ui.ctx().animate_bool_with_time(egui::Id::unique(("step", i)), i == now, 0.3);
        let width = 14.0 + 14.0 * k;
        let dash = Rect::from_min_size(pos2(x, full.top() + 20.0), vec2(width, 4.0));
        let color = if i <= now { p.primary } else { p.border };
        ui.painter().rect_filled(dash, 2.0, color);
        x += width + 6.0;
    }
}

/// A centred line that fades in and rises as `k` goes to one.
fn write_line(ui: &Ui, x: f32, y: f32, text: &str, font: egui::FontId, color: Color32, k: f32) {
    let at = Pos2::new(x, y + 10.0 * (1.0 - k));
    let color = color.gamma_multiply(k.clamp(0.0, 1.0));
    ui.painter().text(at, Align2::CENTER_CENTER, text, font, color);
}

fn bars(ui: &Ui, rect: Rect, t: f32, color: Color32) {
    for i in 0..7 {
        let wave = ((t * 7.0 + i as f32 * 1.3).sin() * (t * 3.1 + i as f32 * 0.7).cos()).abs();
        let height = rect.height() * (0.16 + 0.84 * wave);
        let x = rect.left() + (i as f32 + 0.5) * rect.width() / 7.0;
        let bar = Rect::from_center_size(pos2(x, rect.center().y), vec2(6.0, height));
        ui.painter().rect_filled(bar, 3.0, color);
    }
}

/// A quiet voice line behind the welcome.
fn sound(ui: &Ui, body: Rect, t: f32) {
    let p = theme::of(ui);
    let color = p.accent.gamma_multiply(0.20 * ease_out(t / 1.2));
    let count = 41;
    for i in 0..count {
        let k = i as f32 / (count - 1) as f32;
        let edge = (k * std::f32::consts::PI).sin();
        let gap = ((k - 0.5).abs() * 7.0 - 0.8).clamp(0.0, 1.0);
        let wave = ((t * 2.2 + k * 17.0).sin() * (t * 1.3 + k * 9.0).cos()).abs();
        let height = 6.0 + 70.0 * edge * wave;
        let at = pos2(body.left() + 40.0 + k * (body.width() - 80.0), body.top() + 112.0);
        let bar = Rect::from_center_size(at, vec2(5.0, height));
        ui.painter().rect_filled(bar, 2.5, color.gamma_multiply(gap));
    }
}
