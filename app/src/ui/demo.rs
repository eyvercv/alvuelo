//! The welcome's demo: a drawn laptop where someone clicks, holds or taps the
//! shortcut, talks, and the words appear. Everything is drawn from the time.

use super::anim::{animations_on, ease_out};
use super::hub::Hub;
use super::i18n::{pieces, t};
use super::shortcut_field::{caps, ShortcutField};
use super::widgets::{self, icon, Icon};
use super::theme::{self, Palette};
use crate::settings::ChineseScript;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder,
};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Hold,
    Tap,
}

/// When each thing happens, in ms.
struct Beats {
    point: f32,
    click: f32,
    press: f32,
    release: f32,
    /// The second tap, for [`Way::Tap`].
    again: Option<(f32, f32)>,
    land: f32,
    end: f32,
    still: f32,
}

const HOLD: Beats = Beats {
    point: 300.0,
    click: 1200.0,
    press: 2400.0,
    release: 4400.0,
    again: None,
    land: 5200.0,
    end: 7200.0,
    still: 3400.0,
};

const TAP: Beats = Beats {
    point: 300.0,
    click: 1200.0,
    press: 2400.0,
    release: 2580.0,
    again: Some((5400.0, 5580.0)),
    land: 6180.0,
    end: 8180.0,
    still: 4000.0,
};

/// What the scene looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    /// 0: resting place, 1: over the field.
    pointer: f32,
    /// The click's ring, 0–1 while it grows.
    ring: f32,
    focused: bool,
    /// How far down the keys are, 0–1.
    keys: f32,
    listening: bool,
    preview: f32,
    working: bool,
    /// How much of the text has arrived, 0–1.
    landed: f32,
    /// Which of the sentence's three phrases is lit.
    phrase: usize,
}

fn between(now: f32, from: f32, length: f32) -> f32 {
    ((now - from) / length).clamp(0.0, 1.0)
}

fn moment(way: Way, now: f32) -> Moment {
    let b = match way {
        Way::Hold => &HOLD,
        Way::Tap => &TAP,
    };
    let stop = b.again.map_or(b.release, |(down, _)| down);
    let pressed = |down: f32, up: f32| {
        ease_out(between(now, down, 110.0)) * (1.0 - ease_out(between(now, up, 160.0)))
    };
    Moment {
        pointer: ease_out(between(now, b.point, 850.0)),
        ring: between(now, b.click, 420.0) % 1.0,
        focused: now >= b.click,
        keys: pressed(b.press, b.release)
            .max(b.again.map_or(0.0, |(down, up)| pressed(down, up))),
        listening: now >= b.press && now < stop,
        preview: between(now, b.press + 180.0, stop - b.press - 180.0),
        working: now >= stop && now < b.land,
        landed: ease_out(between(now, b.land, 320.0)),
        phrase: if now < b.press {
            0
        } else if now < stop {
            1
        } else {
            2
        },
    }
}

/// Sample speech, not interface text, so it isn't in `i18n`.
const SAMPLES: &[(&str, &str)] = &[
    ("es", "Oye, ¿podemos mover la revisión de diseño de mañana a las tres? Quiero un poco más de tiempo para terminar las maquetas."),
    ("fr", "Est-ce qu'on peut décaler la revue de design de demain à quinze heures ? J'aimerais un peu plus de temps pour finir les maquettes."),
    ("de", "Können wir die Design-Besprechung morgen auf drei Uhr verschieben? Ich brauche noch etwas Zeit für die Entwürfe."),
    ("ja", "明日のデザインレビューを三時に変更できますか？モックアップを仕上げる時間が少し欲しいです。"),
    ("ko", "내일 디자인 리뷰를 세 시로 옮길 수 있을까요? 시안을 마무리할 시간이 조금 더 필요해요."),
    ("zh-Hans", "我们明天的设计评审能改到三点吗？我想多一点时间把原型做完。"),
    ("zh-Hant", "我們明天的設計評審能改到三點嗎？我想多一點時間把原型做完。"),
    ("zh-HK", "我哋聽日嘅設計評審可唔可以改到三點？我想多啲時間做完個原型。"),
    ("pt", "Podemos mudar a revisão de design de amanhã para as três? Quero um pouco mais de tempo para terminar os protótipos."),
    ("ru", "Можем перенести завтрашний дизайн-ревью на три часа? Хочу ещё немного времени, чтобы доделать макеты."),
    ("it", "Possiamo spostare la revisione del design di domani alle tre? Vorrei un po' più di tempo per finire i prototipi."),
];

/// Holding uses the first spoken language and tapping the second.
fn line(languages: &[String], script: ChineseScript, way: Way) -> String {
    let i = (way == Way::Tap) as usize;
    let language = match languages.len() {
        0 => "en",
        n => languages[i % n].as_str(),
    };
    let key = if matches!(language.split('-').next(), Some("zh" | "yue")) {
        match script {
            ChineseScript::TraditionalTw => "zh-Hant",
            ChineseScript::TraditionalHk => "zh-HK",
            _ => "zh-Hans",
        }
    } else {
        language
    };
    let Some((_, sample)) = SAMPLES.iter().find(|(code, _)| *code == key) else {
        return match way {
            Way::Hold => "Yes! Running ten minutes late, save me a seat.",
            Way::Tap => "Picnic in the park on Saturday, then dinner at Rosa's. Bring the blue blanket and the good speaker.",
        }
        .to_owned();
    };
    let sentences: Vec<&str> = sample
        .split_inclusive(['?', '？', '。', '！', '!', '.'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    sentences[i % sentences.len()].to_owned()
}

/// Maps the drawing's own units (460 × 288) to the window.
#[derive(Clone, Copy)]
struct Scene {
    origin: Pos2,
    scale: f32,
}

const SIZE: egui::Vec2 = vec2(460.0, 288.0);

impl Scene {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.scale)
    }

    fn len(&self, v: f32) -> f32 {
        v * self.scale
    }

    fn font(&self, size: f32, strong: bool) -> FontId {
        let size = size * self.scale;
        if strong {
            theme::bold(size)
        } else {
            theme::font(size)
        }
    }
}

fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Bars that move like someone talking.
pub fn voice_bars(painter: &egui::Painter, at: Rect, time: f32, color: Color32) {
    let count = 9;
    let step = at.width() / count as f32;
    for i in 0..count {
        let shape = 0.35 + 0.65 * ((i as f32 + 0.5) / count as f32 * std::f32::consts::PI).sin();
        let s = time - i as f32 * 0.04;
        let syllable = ((s * 9.1).sin() * 0.5 + (s * 3.7 + 1.0).sin() * 0.35 + 0.1).max(0.0);
        let height = (at.height() * shape * (0.12 + syllable * 0.95).min(1.0)).max(at.height() / 6.0);
        painter.rect_filled(
            Rect::from_center_size(
                pos2(at.left() + step * (i as f32 + 0.5), at.center().y),
                vec2(step * 0.55, height),
            ),
            step,
            color,
        );
    }
}

fn pointer(painter: &egui::Painter, tip: Pos2, scale: f32) {
    let points: Vec<Pos2> = [
        (0.0, 0.0),
        (0.0, 15.5),
        (4.2, 11.8),
        (7.0, 17.6),
        (9.6, 16.4),
        (6.9, 10.8),
        (11.6, 10.6),
    ]
    .iter()
    .map(|(x, y)| tip + vec2(*x, *y) * scale)
    .collect();
    // The outline is concave, so it is filled in two convex halves.
    let white = Color32::WHITE;
    for part in [vec![0, 1, 2, 5, 6], vec![2, 3, 4, 5]] {
        let part = part.into_iter().map(|i: usize| points[i]).collect();
        painter.add(Shape::convex_polygon(part, white, Stroke::NONE));
    }
    let ink = Stroke::new(1.1 * scale, Color32::from_rgb(0x1c, 0x10, 0x15));
    painter.add(Shape::closed_line(points, ink));
}

fn laptop(painter: &egui::Painter, scene: Scene, p: &Palette, way: Way, m: Moment, text: &str, time: f32) {
    let shell = Color32::from_rgb(0x2a, 0x1f, 0x24);
    painter.rect_filled(scene.rect(0.0, 0.0, 460.0, 274.0), scene.len(14.0), shell);
    painter.rect_filled(
        scene.rect(-26.0, 272.0, 512.0, 14.0),
        egui::CornerRadius {
            nw: 3,
            ne: 3,
            sw: 12,
            se: 12,
        },
        if p.dark { Color32::from_rgb(0x4a, 0x3c, 0x42) } else { Color32::from_rgb(0xcf, 0xc5, 0xc8) },
    );
    let screen = scene.rect(9.0, 9.0, 442.0, 256.0);
    let painter = &painter.with_clip_rect(screen.intersect(painter.clip_rect()));
    gradient(
        painter,
        screen,
        Color32::from_rgb(0xe8, 0x5a, 0x32),
        Color32::from_rgb(0x4a, 0x0f, 0x2a),
    );
    // Two soft wings as wallpaper.
    widgets::mark(
        painter,
        scene.rect(210.0, -30.0, 330.0, 330.0),
        Color32::from_white_alpha(10),
        Color32::from_white_alpha(14),
        0.0,
    );

    // Taskbar.
    let bar = scene.rect(9.0, 243.0, 442.0, 22.0);
    painter.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(20, 8, 14, 190));
    for i in 0..4 {
        let on = i == (way == Way::Tap) as usize;
        let tone = Color32::from_white_alpha(if on { 210 } else { 80 });
        painter.rect_filled(
            scene.rect(192.0 + i as f32 * 18.0, 248.0, 12.0, 12.0),
            scene.len(3.5),
            tone,
        );
    }
    let lift = if m.listening { 0.5 + 0.5 * (time * 7.0).sin() } else { 0.0 };
    widgets::mark(
        painter,
        scene.rect(395.0, 247.0, 14.0, 14.0),
        Color32::WHITE,
        Color32::WHITE,
        lift,
    );
    painter.text(
        scene.at(443.0, 254.0),
        Align2::RIGHT_CENTER,
        "9:41",
        scene.font(8.5, true),
        Color32::WHITE,
    );

    // The app window.
    let window = scene.rect(62.0, 26.0, 336.0, 186.0);
    painter.add(
        egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(90),
        }
        .as_shape(window, scene.len(9.0)),
    );
    painter.rect_filled(window, scene.len(9.0), p.bg);
    painter.rect_filled(
        scene.rect(62.0, 26.0, 336.0, 22.0),
        egui::CornerRadius {
            nw: scene.len(9.0) as u8,
            ne: scene.len(9.0) as u8,
            sw: 0,
            se: 0,
        },
        p.alt,
    );
    let name = t(match way {
        Way::Hold => "onboarding.demo.apps.messages",
        Way::Tap => "onboarding.demo.apps.notes",
    });
    painter.text(
        scene.at(74.0, 37.0),
        Align2::LEFT_CENTER,
        name,
        scene.font(9.5, true),
        p.text,
    );
    for i in 0..3 {
        let x = 386.0 - i as f32 * 13.0;
        painter.circle_filled(scene.at(x, 37.0), scene.len(2.6), p.border);
    }

    let ink = Stroke::new(scene.len(1.0), p.border);
    let field = match way {
        Way::Hold => {
            let words = painter.layout(
                t("onboarding.demo.chat").to_owned(),
                scene.font(10.5, false),
                p.text,
                scene.len(190.0),
            );
            painter.circle_filled(scene.at(86.0, 80.0), scene.len(10.0), p.accent);
            let bubble = Rect::from_min_size(
                scene.at(102.0, 66.0),
                words.size() + vec2(20.0, 14.0) * scene.scale,
            );
            painter.rect_filled(bubble, scene.len(11.0), p.alt);
            painter.galley(bubble.min + vec2(10.0, 7.0) * scene.scale, words, p.text);
            scene.rect(76.0, 148.0, 308.0, 50.0)
        }
        Way::Tap => {
            painter.text(
                scene.at(80.0, 68.0),
                Align2::LEFT_CENTER,
                t("onboarding.demo.noteTitle"),
                FontId::new(scene.len(15.0), theme::display()),
                p.text,
            );
            scene.rect(76.0, 84.0, 308.0, 114.0)
        }
    };
    let edge = if m.focused {
        Stroke::new(scene.len(1.6), p.primary)
    } else {
        ink
    };
    painter.rect(field, scene.len(9.0), p.surface, edge, StrokeKind::Inside);
    let inside = field.min + vec2(11.0, 10.0) * scene.scale;
    let mut caret = inside;
    if m.landed > 0.0 {
        let words = painter.layout(
            text.to_owned(),
            scene.font(11.0, false),
            p.text,
            field.width() - scene.len(22.0),
        );
        let end = words.rect.right_bottom();
        if let Some(row) = words.rows.last() {
            caret = inside + vec2(row.rect().right(), row.rect().top());
        } else {
            caret = inside + end.to_vec2();
        }
        let rise = vec2(0.0, scene.len(5.0) * (1.0 - m.landed));
        let tint = p.text.gamma_multiply(m.landed);
        painter.galley_with_override_text_color(inside + rise, words, tint);
    }
    if m.focused && time % 1.06 < 0.6 {
        painter.line_segment(
            [caret + vec2(1.0, 0.0), caret + vec2(1.0, scene.len(13.0))],
            Stroke::new(scene.len(1.3), p.primary),
        );
    }

    // The recording pill.
    if m.listening || m.working {
        if m.preview > 0.0 {
            let count = (m.preview * text.chars().count() as f32).ceil() as usize;
            let draft = text.chars().take(count).collect::<String>();
            let color = if m.working { p.text } else { p.primary };
            let words = painter.layout(draft, scene.font(11.0, false), color, scene.len(264.0));
            let width = scene.len(288.0);
            let height = words.rect.height() + scene.len(14.0);
            let card = Rect::from_min_size(
                scene.at(86.0, 215.0) - vec2(0.0, height),
                vec2(width, height),
            );
            painter.rect(card, scene.len(9.0), p.surface, ink, StrokeKind::Inside);
            painter.galley(card.min + vec2(12.0, 7.0) * scene.scale, words, color);
        }
        let pill = scene.rect(192.0, 219.0, 76.0, 20.0);
        painter.rect_filled(pill, pill.height() / 2.0, Color32::from_rgb(0x1c, 0x10, 0x15));
        if m.listening {
            voice_bars(painter, pill.shrink2(vec2(13.0, 3.5) * scene.scale), time, Color32::WHITE);
        } else {
            for i in 0..3 {
                let on = 0.35 + 0.65 * (time * 8.0 - i as f32 * 0.9).sin().max(0.0);
                painter.circle_filled(
                    pill.center() + vec2((i as f32 - 1.0) * scene.len(8.0), 0.0),
                    scene.len(2.1),
                    Color32::WHITE.gamma_multiply(on),
                );
            }
        }
    }

    // The pointer, on a slightly bent path.
    let from = scene.at(420.0, 214.0);
    let to = field.min + vec2(field.width() * 0.4, field.height() * 0.5);
    let bend = vec2(0.0, -scene.len(26.0) * (m.pointer * std::f32::consts::PI).sin());
    let tip = from + (to - from) * m.pointer + bend;
    if m.ring > 0.0 {
        painter.circle_stroke(
            tip,
            scene.len(4.0 + 18.0 * ease_out(m.ring)),
            Stroke::new(scene.len(2.0), p.primary.gamma_multiply(1.0 - m.ring)),
        );
    }
    pointer(painter, tip, scene.scale);
}

pub struct Demo {
    way: Way,
    start: Instant,
    /// Set when the screen starts growing into the real one.
    leaving: Option<Instant>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            way: Way::Hold,
            start: Instant::now(),
            leaving: None,
        }
    }
}

impl Demo {
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    /// Starts the zoom towards the try-out.
    pub fn leave(&mut self) {
        self.leaving.get_or_insert_with(Instant::now);
    }

    /// True when the zoom is over.
    pub fn left(&self) -> bool {
        self.leaving
            .is_some_and(|at| !animations_on() || at.elapsed().as_millis() >= 560)
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        hub: &mut Hub,
        field: &mut ShortcutField,
        body: Rect,
        languages: &[String],
        script: ChineseScript,
    ) {
        let p = theme::of(ui);
        let moving = animations_on();
        let beats = match self.way {
            Way::Hold => &HOLD,
            Way::Tap => &TAP,
        };
        if field.is_recording() {
            // The story waits at its first frame while the keys change.
            self.start = Instant::now();
        }
        let elapsed = self.start.elapsed().as_secs_f32() * 1000.0;
        if elapsed >= if moving { beats.end } else { 5000.0 } && self.leaving.is_none() {
            self.way = match self.way {
                Way::Hold => Way::Tap,
                Way::Tap => Way::Hold,
            };
            self.start = Instant::now();
        }
        let now = if moving { elapsed } else { beats.still };
        let m = moment(self.way, now);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(if moving { 0 } else { 250 }));

        let grow = self
            .leaving
            .map_or(0.0, |at| ease_out(at.elapsed().as_secs_f32() / 0.56));
        let fade = 1.0 - ((grow - 0.5) * 2.0).clamp(0.0, 1.0);
        let title = t("onboarding.demo.title");
        ui.painter().text(
            pos2(body.center().x, body.top() + 18.0),
            Align2::CENTER_CENTER,
            title,
            theme::title(27.0),
            p.text.gamma_multiply(1.0 - grow),
        );

        let small = Rect::from_center_size(pos2(body.center().x, body.top() + 190.0), SIZE);
        let window = ui.ctx().content_rect();
        let scale = 1.0 + (window.width() / 442.0 - 1.0) * grow;
        let centre = small.center() + (window.center() - small.center()) * grow;
        let scene = Scene {
            origin: centre - SIZE * scale / 2.0,
            scale,
        };
        let text = line(languages, script, self.way);
        let mut painter = ui.painter().clone();
        painter.set_opacity(fade * painter.opacity());
        laptop(&painter, scene, p, self.way, m, &text, ui.input(|i| i.time) as f32);
        let response = ui.interact(small, ui.scope_id().with("laptop"), Sense::hover());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Image,
                true,
                t("onboarding.demo.screenLabel"),
            )
        });
        if grow > 0.0 {
            return;
        }

        // The keys, pressed in step with the drawing.
        let keys = hub
            .settings
            .bindings
            .get("transcribe")
            .map(|b| caps(&b.current_binding))
            .unwrap_or_default();
        let below = Rect::from_min_max(pos2(body.left() + 30.0, body.top() + 346.0), body.max);
        let mut below_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(below)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        let ui = &mut below_ui;
        if field.is_recording() {
            centred_row(ui, "demo keys", |ui| field.show(ui, hub, "transcribe"));
        } else {
            centred_row(ui, "demo keys", |ui| {
                ui.label(
                    RichText::new(t("onboarding.demo.yourShortcut"))
                        .font(theme::font(14.0))
                        .color(p.muted),
                );
                widgets::key_caps(ui, &keys, 17.0, m.keys);
                if widgets::link(ui, t("onboarding.demo.change")).clicked() {
                    field.start(hub, "transcribe");
                }
            });
        }
        ui.add_space(12.0);
        let sentence = t(match self.way {
            Way::Hold => "onboarding.demo.hold",
            Way::Tap => "onboarding.demo.tap",
        });
        let mut job = egui::text::LayoutJob::default();
        job.halign = egui::Align::Center;
        job.wrap.max_width = below.width();
        for (tag, words) in pieces(sentence) {
            let lit = tag.and_then(|t| t.parse::<usize>().ok()) == Some(m.phrase);
            job.append(
                &words,
                0.0,
                egui::TextFormat::simple(
                    theme::bold(16.0),
                    if lit { p.text } else { p.muted.gamma_multiply(0.65) },
                ),
            );
        }
        ui.label(job);
    }
}

/// A horizontal run of widgets centred by the width it had last frame.
pub fn centred_row<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let key = egui::Id::unique(("centred", id));
    let width = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0);
    let room = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(room, 34.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(((room - width) / 2.0).max(0.0));
            let start = ui.cursor().left();
            let out = add(ui);
            let used = ui.min_rect().right() - start;
            if (used - width).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(key, used));
                ui.ctx().request_repaint();
            }
            out
        },
    )
    .inner
}

/// A round spinner.
pub fn spinner(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::hover());
    let time = ui.input(|i| i.time) as f32;
    let turn = if animations_on() { time * 5.0 } else { 0.0 };
    let points = (0..=18)
        .map(|i| {
            let a = turn + i as f32 / 18.0 * 4.4;
            rect.center() + vec2(a.cos(), a.sin()) * (size / 2.0 - 1.0)
        })
        .collect();
    ui.painter().add(Shape::line(points, Stroke::new(2.0, color)));
    ui.ctx().request_repaint();
}

/// A tick inside a filled circle.
pub fn tick(ui: &mut Ui, size: f32) {
    let p = theme::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, p.success);
    icon(ui.painter(), rect.shrink(size * 0.22), Icon::Check, p.bg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_is_told_in_order() {
        let start = moment(Way::Hold, 0.0);
        assert!(!start.focused && !start.listening && start.landed == 0.0);
        let talking = moment(Way::Hold, 3400.0);
        assert!(talking.focused && talking.listening && talking.keys > 0.9);
        assert!((0.0..1.0).contains(&moment(Way::Hold, 3400.0).preview));
        assert_eq!(moment(Way::Tap, 5400.0).preview, 1.0);
        assert_eq!(talking.phrase, 1);
        let tapped = moment(Way::Tap, 4000.0);
        assert!(tapped.listening && tapped.keys < 0.01);
        assert!(moment(Way::Tap, 5800.0).working);
        assert_eq!(moment(Way::Hold, 7200.0).landed, 1.0);
    }

    #[test]
    fn each_way_speaks_its_language() {
        let both = ["es".to_owned(), "en".to_owned()];
        let script = ChineseScript::AsTranscribed;
        assert!(line(&both, script, Way::Hold).starts_with("Oye"));
        assert!(line(&both, script, Way::Tap).starts_with("Picnic"));
        let one = ["es".to_owned()];
        assert!(line(&one, script, Way::Tap).starts_with("Quiero"));
        assert!(!line(&["zh".to_owned()], script, Way::Hold).is_empty());
    }
}
