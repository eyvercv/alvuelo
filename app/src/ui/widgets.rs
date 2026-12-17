//! The house pieces: icons drawn in code, cards, rows, switches, lists.

use super::theme::{self, bold, font, Palette};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    General,
    History,
    Models,
    Advanced,
    Sparkle,
    Bug,
    Info,
    Copy,
    Check,
    Star,
    StarFilled,
    Retry,
    Trash,
    Play,
    Pause,
    Folder,
    Close,
    Plus,
    Search,
    Down,
    Download,
    Alert,
    File,
    Mic,
}

/// Draws on a 24-unit grid with 1.8-unit round strokes.
pub fn icon(painter: &egui::Painter, at: Rect, icon: Icon, color: Color32) {
    let scale = at.width().min(at.height()) / 24.0;
    let origin = at.center() - Vec2::splat(12.0 * scale);
    let p = |x: f32, y: f32| pos2(origin.x + x * scale, origin.y + y * scale);
    let stroke = Stroke::new(1.8 * scale, color);
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        for end in [points[0], points[points.len() - 1]] {
            painter.circle_filled(end, 0.9 * scale, color);
        }
        painter.line(points, stroke);
    };
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let points: Vec<(f32, f32)> = (0..=24)
            .map(|i| from + (to - from) * i as f32 / 24.0)
            .map(|a| (x + r * (a * TAU).cos(), y + r * (a * TAU).sin()))
            .collect();
        line(&points);
    };
    let ring = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(p(x, y), r * scale, stroke);
    };
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(p(x, y), r * scale, color);
    };
    let frame = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        painter.rect_stroke(
            Rect::from_min_size(p(x, y), vec2(w, h) * scale),
            CornerRadius::same((r * scale).round() as u8),
            stroke,
            StrokeKind::Middle,
        );
    };
    let fill = |points: &[(f32, f32)]| {
        painter.add(Shape::convex_polygon(
            points.iter().map(|(x, y)| p(*x, *y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    let star: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 9.0 } else { 4.0 };
            let a = TAU * (i as f32 / 10.0 - 0.25);
            (12.0 + r * a.cos(), 12.6 + r * a.sin())
        })
        .collect();
    match icon {
        Icon::General => {
            for (y, knob) in [(7.0, 15.0), (17.0, 9.0)] {
                line(&[(4.0, y), (knob - 3.0, y)]);
                line(&[(knob + 3.0, y), (20.0, y)]);
                ring(knob, y, 3.0);
            }
        }
        Icon::History => {
            ring(12.0, 12.0, 8.5);
            line(&[(12.0, 7.0), (12.0, 12.0), (15.5, 14.0)]);
        }
        Icon::Models => {
            for (i, h) in [4.0, 9.0, 14.0, 8.0, 3.0].into_iter().enumerate() {
                let x = 4.0 + 4.0 * i as f32;
                line(&[(x, 12.0 - h / 2.0), (x, 12.0 + h / 2.0)]);
            }
        }
        Icon::Advanced => {
            ring(12.0, 12.0, 3.2);
            for i in 0..8 {
                let a = TAU * i as f32 / 8.0;
                let (s, c) = a.sin_cos();
                line(&[
                    (12.0 + 6.4 * c, 12.0 + 6.4 * s),
                    (12.0 + 8.8 * c, 12.0 + 8.8 * s),
                ]);
            }
        }
        Icon::Sparkle => {
            line(&[
                (12.0, 3.5),
                (14.0, 10.0),
                (20.5, 12.0),
                (14.0, 14.0),
                (12.0, 20.5),
                (10.0, 14.0),
                (3.5, 12.0),
                (10.0, 10.0),
                (12.0, 3.5),
            ]);
        }
        Icon::Bug => {
            frame(7.5, 8.0, 9.0, 12.0, 4.5);
            arc(12.0, 8.0, 3.2, 0.5, 1.0);
            for y in [10.5, 14.0, 17.5] {
                line(&[(3.5, y), (7.5, y)]);
                line(&[(16.5, y), (20.5, y)]);
            }
        }
        Icon::Info => {
            ring(12.0, 12.0, 8.5);
            dot(12.0, 8.0, 1.2);
            line(&[(12.0, 11.5), (12.0, 16.0)]);
        }
        Icon::Copy => {
            frame(8.5, 8.5, 11.5, 11.5, 3.0);
            line(&[(15.5, 4.0), (6.5, 4.0), (4.0, 6.5), (4.0, 15.5)]);
        }
        Icon::Check => line(&[(5.0, 12.5), (10.0, 17.5), (19.5, 7.0)]),
        Icon::Star => {
            let mut closed = star;
            closed.push(closed[0]);
            line(&closed);
        }
        Icon::StarFilled => {
            for i in 0..5 {
                let tip = i * 2;
                fill(&[star[tip], star[(tip + 1) % 10], (12.0, 12.6), star[(tip + 9) % 10]]);
            }
        }
        Icon::Retry => {
            arc(12.0, 12.0, 8.0, 0.0, 0.9);
            line(&[(19.6, 3.4), (19.6, 8.2), (14.8, 8.2)]);
        }
        Icon::Trash => {
            line(&[(4.5, 6.5), (19.5, 6.5)]);
            line(&[(9.0, 6.0), (9.8, 3.5), (14.2, 3.5), (15.0, 6.0)]);
            line(&[(6.5, 7.0), (7.5, 20.0), (16.5, 20.0), (17.5, 7.0)]);
        }
        Icon::Play => fill(&[(7.5, 4.5), (19.5, 12.0), (7.5, 19.5)]),
        Icon::Pause => {
            for x in [6.5, 13.5] {
                painter.rect_filled(
                    Rect::from_min_size(p(x, 5.0), vec2(4.0, 14.0) * scale),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        Icon::Folder => line(&[
            (3.5, 18.5),
            (3.5, 5.5),
            (9.0, 5.5),
            (11.5, 8.0),
            (20.5, 8.0),
            (20.5, 18.5),
            (3.5, 18.5),
        ]),
        Icon::Close => {
            line(&[(6.0, 6.0), (18.0, 18.0)]);
            line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Plus => {
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Search => {
            ring(10.5, 10.5, 6.0);
            line(&[(15.0, 15.0), (20.0, 20.0)]);
        }
        Icon::Down => line(&[(6.0, 9.5), (12.0, 15.5), (18.0, 9.5)]),
        Icon::Download => {
            line(&[(12.0, 4.0), (12.0, 15.0)]);
            line(&[(7.0, 10.5), (12.0, 15.5), (17.0, 10.5)]);
            line(&[(5.0, 20.0), (19.0, 20.0)]);
        }
        Icon::Alert => {
            line(&[(12.0, 4.0), (21.0, 19.5), (3.0, 19.5), (12.0, 4.0)]);
            line(&[(12.0, 9.5), (12.0, 13.5)]);
            dot(12.0, 16.6, 1.1);
        }
        Icon::File => {
            line(&[
                (13.5, 3.5),
                (6.0, 3.5),
                (6.0, 20.5),
                (18.0, 20.5),
                (18.0, 8.0),
                (13.5, 3.5),
                (13.5, 8.0),
                (18.0, 8.0),
            ]);
        }
        Icon::Mic => {
            frame(9.0, 3.5, 6.0, 11.0, 3.0);
            arc(12.0, 11.5, 6.5, 0.0, 0.5);
            line(&[(12.0, 18.0), (12.0, 21.0)]);
        }
    }
}

/// A quarter disc: a straight top edge from `start`, then a quarter turn that
/// ends `radius` below it.
fn wing(start: (f32, f32), radius: f32) -> Vec<(f32, f32)> {
    let mut points = vec![start];
    points.extend((0..=28).map(|i| {
        let a = TAU / 4.0 * i as f32 / 28.0;
        (start.0 + radius * a.cos(), start.1 + radius * a.sin())
    }));
    points
}

/// Alvuelo's mark. `lift` (0–1) beats the wings; `back` is the small wing.
pub fn mark(painter: &egui::Painter, at: Rect, back: Color32, front: Color32, lift: f32) {
    let scale = at.width().min(at.height()) / 100.0;
    let origin = at.center() - Vec2::splat(50.0 * scale);
    let draw = |points: Vec<(f32, f32)>, pivot: (f32, f32), angle: f32, color: Color32| {
        let (sin, cos) = angle.sin_cos();
        let points = points
            .into_iter()
            .map(|(x, y)| {
                let (dx, dy) = (x - pivot.0, y - pivot.1);
                pos2(
                    origin.x + (pivot.0 + dx * cos - dy * sin) * scale,
                    origin.y + (pivot.1 + dx * sin + dy * cos) * scale,
                )
            })
            .collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    draw(
        wing((4.0, 46.0), 34.0),
        (38.0, 46.0),
        0.5 * lift,
        back,
    );
    draw(
        wing((42.0, 16.0), 54.0),
        (42.0, 70.0),
        -0.32 * lift,
        front,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Plain,
    Ghost,
    Danger,
}

pub fn button(ui: &mut Ui, kind: Kind, text: &str) -> Response {
    button_sized(ui, kind, text, 13.5, vec2(14.0, 7.0))
}

pub fn big_button(ui: &mut Ui, text: &str) -> Response {
    button_sized(ui, Kind::Primary, text, 15.0, vec2(22.0, 11.0))
}

fn button_sized(ui: &mut Ui, kind: Kind, text: &str, size: f32, pad: Vec2) -> Response {
    let p = theme::of(ui);
    let width = (ui.available_width() - pad.x * 2.0).max(40.0);
    let galley = ui
        .painter()
        .layout(text.to_owned(), bold(size), Color32::PLACEHOLDER, width);
    let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text)
    });
    let hot = ui.ctx().animate_bool(response.id, response.hovered());
    let (fill, ink, line) = match kind {
        Kind::Primary => (p.primary.lerp_to_gamma(p.primary_hover, hot), p.on_primary, None),
        Kind::Plain => (p.alt.lerp_to_gamma(p.border, hot), p.text, Some(p.border)),
        Kind::Ghost => (p.alt.gamma_multiply(hot), p.text, None),
        Kind::Danger => (
            p.danger.gamma_multiply(0.10 + 0.08 * hot),
            p.danger,
            Some(p.danger.gamma_multiply(0.4)),
        ),
    };
    let pressed = response.is_pointer_button_down_on() as u8 as f32;
    let shape = rect.shrink(pressed * 0.8);
    let radius = CornerRadius::same((rect.height() / 2.0).min(11.0) as u8);
    ui.painter().rect_filled(shape, radius, fill);
    if let Some(line) = line {
        ui.painter()
            .rect_stroke(shape, radius, Stroke::new(1.0, line), StrokeKind::Inside);
    }
    focus_ring(ui, &response, radius);
    ui.painter()
        .galley(shape.center() - galley.size() / 2.0, galley, ink);
    response
}

fn focus_ring(ui: &Ui, response: &Response, radius: CornerRadius) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            radius,
            Stroke::new(2.0, theme::of(ui).primary),
            StrokeKind::Outside,
        );
    }
}

pub fn icon_button(ui: &mut Ui, which: Icon, label: &str) -> Response {
    let p = theme::of(ui);
    icon_button_colored(ui, which, label, p.muted)
}

pub fn icon_button_colored(ui: &mut Ui, which: Icon, label: &str, color: Color32) -> Response {
    let p = theme::of(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label)
    });
    let hot = ui.ctx().animate_bool(response.id, response.hovered());
    let radius = CornerRadius::same(9);
    ui.painter()
        .rect_filled(rect, radius, p.alt.gamma_multiply(hot));
    focus_ring(ui, &response, radius);
    icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
        which,
        color.lerp_to_gamma(p.text, hot * 0.6),
    );
    if label.is_empty() {
        response
    } else {
        response.on_hover_text(label)
    }
}

pub fn toggle(ui: &mut Ui, on: bool, label: &str) -> Response {
    let p = theme::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, label)
    });
    let t = ui.ctx().animate_bool(response.id, on);
    let off = p.muted.gamma_multiply(0.45);
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(12),
        off.lerp_to_gamma(p.primary, t),
    );
    focus_ring(ui, &response, CornerRadius::same(12));
    let stretch = 5.0 * (4.0 * t * (1.0 - t));
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    ui.painter().rect_filled(
        Rect::from_center_size(pos2(x, rect.center().y), vec2(18.0 + stretch, 18.0)),
        CornerRadius::same(9),
        if t > 0.5 { p.on_primary } else { Color32::WHITE },
    );
    response
}

/// A titled card; rows inside are split by hairlines.
pub fn card<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = theme::of(ui);
    if !title.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(title).font(theme::title(15.0)).color(p.text));
        ui.add_space(2.0);
    }
    let inner = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        });
    ui.add_space(8.0);
    inner.inner
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, theme::of(ui).border),
    );
}

/// One setting: name and explanation on the left, its control on the right.
pub fn row<R>(ui: &mut Ui, title: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    let p = theme::of(ui);
    if ui.cursor().top() > ui.min_rect().top() + 1.0 {
        divider(ui);
    }
    ui.add_space(11.0);
    let out = ui
        .horizontal(|ui| {
            let total = ui.available_width();
            let left = (total * 0.56).max(total - 290.0);
            ui.vertical(|ui| {
                ui.set_width(left);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).font(bold(14.0)).color(p.text));
                if !about.is_empty() {
                    ui.label(RichText::new(about).font(font(12.5)).color(p.muted));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), control)
                .inner
        })
        .inner;
    ui.add_space(11.0);
    out
}

/// A drop-down; returns the newly chosen value.
pub fn select<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: &str,
    current: &T,
    options: &[(T, String)],
) -> Option<T> {
    let shown = options
        .iter()
        .find(|(v, _)| v == current)
        .map(|(_, l)| l.as_str())
        .unwrap_or_default();
    select_labeled(ui, id, shown, Some(current), options)
}

pub fn select_labeled<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: &str,
    shown: &str,
    current: Option<&T>,
    options: &[(T, String)],
) -> Option<T> {
    let width = ui.available_width().min(220.0);
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(width)
        .height(300.0)
        .truncate()
        .show_ui(ui, |ui| {
            for (value, label) in options {
                let on = current == Some(value);
                if ui.selectable_label(on, label).clicked() && !on {
                    chosen = Some(value.clone());
                }
            }
        });
    chosen
}

/// A slider that reports only when let go, with a reset to `default`.
pub fn slider(
    ui: &mut Ui,
    id: &str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    default: Option<f64>,
    show: impl Fn(f64) -> String,
) -> Option<f64> {
    let key = ui.scope_id().with(id);
    let mut live = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(value);
    let mut chosen = None;
    if let Some(default) = default {
        let changed = (value - default).abs() > step / 2.0;
        ui.add_enabled_ui(changed, |ui| {
            if icon_button(ui, Icon::Retry, "").clicked() {
                chosen = Some(default);
            }
        });
    }
    let label = show(live);
    ui.add_sized(
        vec2(58.0, 20.0),
        egui::Label::new(RichText::new(label).color(theme::of(ui).muted)),
    );
    ui.spacing_mut().slider_width = (ui.available_width() - 8.0).clamp(80.0, 150.0);
    let response = ui.add(
        egui::Slider::new(&mut live, range)
            .step_by(step)
            .show_value(false),
    );
    if response.dragged() {
        ui.data_mut(|d| d.insert_temp(key, live));
    } else if response.changed() || response.drag_stopped() {
        ui.data_mut(|d| d.remove::<f64>(key));
        chosen = Some(live);
    }
    chosen.filter(|v| (v - value).abs() > f64::EPSILON)
}

pub fn progress(ui: &mut Ui, width: f32, fraction: Option<f32>) {
    let p = theme::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    let radius = CornerRadius::same(3);
    ui.painter().rect_filled(rect, radius, p.border);
    let bar = match fraction {
        Some(f) => {
            let f = ui
                .ctx()
                .animate_value_with_time(ui.next_auto_id(), f.clamp(0.0, 1.0), 0.25);
            Rect::from_min_size(rect.min, vec2(rect.width() * f, rect.height()))
        }
        None => {
            ui.ctx().request_repaint();
            let t = (ui.input(|i| i.time) as f32 * 0.8).fract();
            let x = rect.left() + (rect.width() * 1.3) * t - rect.width() * 0.3;
            Rect::from_min_size(pos2(x, rect.top()), vec2(rect.width() * 0.3, 6.0)).intersect(rect)
        }
    };
    if bar.width() > 0.0 {
        ui.painter().rect_filled(bar, radius, p.primary);
    }
}

/// One key cap. `down` (0–1) presses it.
pub fn key_cap(painter: &egui::Painter, p: &Palette, min: Pos2, label: &str, size: f32, down: f32) -> Rect {
    let galley = painter.layout_no_wrap(label.to_owned(), bold(size), p.text);
    let body = vec2(
        (galley.size().x + size * 1.3).max(size * 2.1),
        size * 2.1,
    );
    let rect = Rect::from_min_size(min, body);
    let depth = size * 0.22;
    let radius = CornerRadius::same((size * 0.55) as u8);
    painter.rect_filled(rect.translate(vec2(0.0, depth)), radius, p.border);
    let face = rect.translate(vec2(0.0, depth * down));
    painter.rect_filled(
        face,
        radius,
        p.bg.lerp_to_gamma(p.primary, down * 0.18),
    );
    painter.rect_stroke(
        face,
        radius,
        Stroke::new(1.0, p.border.lerp_to_gamma(p.primary, down)),
        StrokeKind::Inside,
    );
    painter.galley(face.center() - galley.size() / 2.0, galley, p.text);
    Rect::from_min_size(min, body + vec2(0.0, depth))
}

/// A row of key caps laid out inline.
pub fn key_caps(ui: &mut Ui, keys: &[String], size: f32, down: f32) -> Response {
    let p = theme::of(ui);
    let widths: Vec<f32> = keys
        .iter()
        .map(|k| {
            let g = ui.painter().layout_no_wrap(k.clone(), bold(size), p.text);
            (g.size().x + size * 1.3).max(size * 2.1)
        })
        .collect();
    let gap = 5.0;
    let total = widths.iter().sum::<f32>() + gap * (keys.len().max(1) - 1) as f32;
    let (rect, response) = ui.allocate_exact_size(vec2(total, size * 2.35), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), keys.join(" + "))
    });
    let mut x = rect.left();
    for (key, width) in keys.iter().zip(widths) {
        key_cap(ui.painter(), p, pos2(x, rect.top()), key, size, down);
        x += width + gap;
    }
    response
}

/// Text that links somewhere, underlined on hover.
pub fn link(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(bold(13.0))
                .color(theme::of(ui).primary),
        )
        .sense(Sense::click()),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(11.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), color.gamma_multiply(0.13));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// A chip with an optional ×; returns (clicked ×).
pub fn chip(ui: &mut Ui, text: &str, remove: Option<&str>) -> bool {
    let p = theme::of(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(13.0), p.text);
    let extra = if remove.is_some() { 20.0 } else { 0.0 };
    let size = vec2(galley.size().x + 22.0 + extra, 28.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let radius = CornerRadius::same(14);
    ui.painter().rect_filled(rect, radius, p.alt);
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ui.painter().galley(
        pos2(rect.left() + 11.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    let Some(label) = remove else { return false };
    let hit = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), Vec2::splat(22.0));
    let response = ui.interact(hit, ui.scope_id().with(("remove", text)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let color = if response.hovered() { p.danger } else { p.muted };
    icon(
        ui.painter(),
        Rect::from_center_size(hit.center(), Vec2::splat(11.0)),
        Icon::Close,
        color,
    );
    response.on_hover_text(label).clicked()
}

pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let p = theme::of(ui);
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width - 38.0)
            .margin(egui::Margin {
                left: 30,
                right: 8,
                top: 7,
                bottom: 7,
            }),
    );
    icon(
        ui.painter(),
        Rect::from_center_size(
            response.rect.left_center() + vec2(16.0, 0.0),
            Vec2::splat(15.0),
        ),
        Icon::Search,
        p.muted,
    );
    response
}

/// Lays `add` out in its own box without moving the parent's cursor.
pub fn inside<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    add(&mut child)
}

pub fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}
