//! The welcome's try-out: a real dictation into a real note, first holding the
//! shortcut and then tapping it, with the wings in the corner as the guide.

use super::anim::{animations_on, ease_out};
use super::demo::{voice_bars, Way};
use super::hub::Hub;
use super::i18n::{find, pieces, t, tf};
use super::pages::device;
use super::shortcut_field::{caps, ShortcutField};
use super::{theme, widgets};
use crate::actions::{TranscriptionCompleteEvent, TranscriptionOutcome};
use crate::catalog::ranking::is_too_slow;
use crate::commands;
use crate::transcription_coordinator::{RecordingPhase, RecordingStateEvent};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    UiBuilder, Vec2,
};
use serde::de::DeserializeOwned;
use std::time::{Duration, Instant};

const GUIDE: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Idle,
    /// Recording, and it isn't known yet whether the keys will be held.
    Listening(Instant),
    Holding,
    Locked,
    Typing(Instant),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Trouble {
    Silent,
    NoWords(Instant),
    NothingTyped,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Try,
    Windup(Instant),
    Five(Instant),
    Fly(Instant),
    /// In the tray: the next screen takes over.
    Set,
}

pub struct TryIt {
    phase: Phase,
    trouble: Option<Trouble>,
    /// The lesson just learnt, while its message is up.
    learnt: Option<(Way, Instant)>,
    /// How this take was made.
    way: Way,
    note: String,
    before: String,
    /// When to check that the text reached the note.
    check: Option<Instant>,
    tried: bool,
    slow: Option<f64>,
    stage: Stage,
    focus: bool,
}

impl Default for TryIt {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            trouble: None,
            learnt: None,
            way: Way::Hold,
            note: String::new(),
            before: String::new(),
            check: None,
            tried: false,
            slow: None,
            stage: Stage::Try,
            focus: true,
        }
    }
}

fn read<T: DeserializeOwned>(hub: &Hub, name: &str) -> Vec<T> {
    hub.events
        .iter()
        .filter(|e| e.0 == name)
        .filter_map(|e| serde_json::from_value(e.1.clone()).ok())
        .collect()
}

impl TryIt {
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    pub fn is_set(&self) -> bool {
        self.stage == Stage::Set
    }

    /// The footer button's text, if it has one now.
    pub fn button(&self, lessons: &[bool; 2]) -> Option<&'static str> {
        (self.stage == Stage::Try).then(|| {
            if lessons[0] && lessons[1] {
                t("onboarding.try.highFive")
            } else if self.tried {
                t("onboarding.try.finish")
            } else {
                t("onboarding.try.skip")
            }
        })
    }

    /// The footer button was pressed.
    pub fn onward(&mut self) {
        self.stage = if !animations_on() {
            Stage::Set
        } else if self.tried {
            Stage::Windup(Instant::now())
        } else {
            Stage::Five(Instant::now())
        };
    }

    fn follow(&mut self, hub: &Hub, lessons: &mut [bool; 2]) {
        for event in read::<RecordingStateEvent>(hub, "recording-state-event") {
            match event.phase {
                RecordingPhase::Started => {
                    self.phase = Phase::Listening(Instant::now());
                    self.trouble = None;
                    self.learnt = None;
                    self.slow = None;
                    self.way = Way::Hold;
                    self.before = self.note.clone();
                }
                RecordingPhase::Locked => {
                    self.phase = Phase::Locked;
                    self.way = Way::Tap;
                }
                RecordingPhase::Stopped => self.phase = Phase::Typing(Instant::now()),
                RecordingPhase::Cancelled => self.phase = Phase::Idle,
            }
        }
        if let Phase::Listening(since) = self.phase {
            let threshold = Duration::from_millis(hub.settings.hold_threshold_ms + 150);
            if since.elapsed() > threshold {
                self.phase = Phase::Holding;
            }
        }
        for done in read::<TranscriptionCompleteEvent>(hub, "transcription-complete-event") {
            self.phase = Phase::Idle;
            match done.outcome {
                TranscriptionOutcome::Failed => {}
                TranscriptionOutcome::Silent => self.trouble = Some(Trouble::Silent),
                TranscriptionOutcome::Empty => {
                    self.trouble = Some(Trouble::NoWords(Instant::now()))
                }
                TranscriptionOutcome::Typed => {
                    self.tried = true;
                    if is_too_slow(done.audio_seconds, done.wait_seconds) {
                        self.slow = Some(done.wait_seconds);
                    }
                    self.check = Some(Instant::now());
                }
            }
        }
        // The paste lands a moment after the event.
        if let Some(at) = self.check {
            if self.note != self.before {
                self.check = None;
                let lesson = &mut lessons[(self.way == Way::Tap) as usize];
                if !*lesson {
                    *lesson = true;
                    self.learnt = Some((self.way, Instant::now()));
                }
            } else if at.elapsed() > Duration::from_millis(900) {
                self.check = None;
                self.trouble = Some(Trouble::NothingTyped);
            }
        }
        if matches!(self.trouble, Some(Trouble::NoWords(at)) if at.elapsed().as_secs() >= 5) {
            self.trouble = None;
        }
        if matches!(self.learnt, Some((_, at)) if at.elapsed().as_secs_f32() > 2.4) {
            self.learnt = None;
        }
        self.stage = match self.stage {
            Stage::Windup(at) if at.elapsed().as_millis() >= 950 => Stage::Five(Instant::now()),
            Stage::Five(at) if at.elapsed().as_millis() >= 320 => Stage::Fly(Instant::now()),
            Stage::Fly(at) if at.elapsed().as_millis() >= 560 => Stage::Set,
            stage => stage,
        };
    }

    /// True when the person asks for a faster model.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        hub: &mut Hub,
        field: &mut ShortcutField,
        body: Rect,
        lessons: &mut [bool; 2],
    ) -> bool {
        self.follow(hub, lessons);
        let p = theme::of(ui);
        let busy = self.phase != Phase::Idle
            || self.check.is_some()
            || self.learnt.is_some()
            || self.stage != Stage::Try;
        if busy && animations_on() {
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }

        let leaving = match self.stage {
            Stage::Try => 0.0,
            Stage::Windup(at) => (at.elapsed().as_secs_f32() / 0.3).min(1.0),
            _ => 1.0,
        };
        let mut faster = false;
        if leaving < 1.0 {
            let mut page = ui.new_child(
                UiBuilder::new()
                    .max_rect(body)
                    .layout(Layout::top_down(Align::Center)),
            );
            page.multiply_opacity(1.0 - leaving);
            let ui = &mut page;
            ui.add_space(6.0);
            ui.label(RichText::new(t("onboarding.try.title")).font(theme::title(28.0)));
            ui.label(
                RichText::new(t("onboarding.try.subtitle"))
                    .font(theme::font(15.0))
                    .color(p.muted),
            );
            ui.add_space(14.0);
            self.note(ui);
            let bubble = Rect::from_min_max(
                pos2(body.left() + 132.0, body.bottom() - 104.0),
                pos2(body.right() - 44.0, body.bottom() - 8.0),
            );
            faster = self.bubble(ui, hub, field, bubble, lessons);
        }
        self.guide(ui, body);
        faster
    }

    fn note(&mut self, ui: &mut Ui) {
        let p = theme::of(ui);
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(14)
            .shadow(ui.visuals().popup_shadow)
            .show(ui, |ui| {
                ui.set_width(520.0);
                let (bar, _) = ui.allocate_exact_size(vec2(520.0, 30.0), Sense::hover());
                ui.painter().text(
                    bar.left_center() + vec2(16.0, 0.0),
                    Align2::LEFT_CENTER,
                    t("onboarding.try.noteLabel"),
                    theme::bold(13.0),
                    p.muted,
                );
                ui.painter()
                    .hline(bar.x_range(), bar.bottom(), Stroke::new(1.0, p.border));
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(150.0)
                            .min_scrolled_height(150.0)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                let edit = egui::TextEdit::multiline(&mut self.note)
                                    .id(Id::unique("try note"))
                                    .frame(egui::Frame::NONE)
                                    .font(theme::font(17.0))
                                    .desired_width(488.0)
                                    .desired_rows(6)
                                    .hint_text(t("onboarding.try.placeholder"));
                                let response = ui.add(edit);
                                if std::mem::take(&mut self.focus) {
                                    response.request_focus();
                                }
                                if response.gained_focus()
                                    && self.trouble == Some(Trouble::NothingTyped)
                                {
                                    self.trouble = None;
                                }
                            });
                    });
            });
    }

    /// What the guide says now.
    fn bubble(
        &mut self,
        ui: &mut Ui,
        hub: &mut Hub,
        field: &mut ShortcutField,
        rect: Rect,
        lessons: &[bool; 2],
    ) -> bool {
        let p = theme::of(ui);
        ui.painter().rect(
            rect,
            16.0,
            p.alt,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let tail = pos2(rect.left() + 1.0, rect.center().y);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                tail + vec2(0.0, -9.0),
                tail + vec2(-11.0, 2.0),
                tail + vec2(0.0, 9.0),
            ],
            p.alt,
            Stroke::NONE,
        ));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(20.0, 12.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        let ui = &mut inner;
        let keys = hub
            .settings
            .bindings
            .get("transcribe")
            .map(|b| caps(&b.current_binding))
            .unwrap_or_default();

        if field.is_recording() {
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                field.show(ui, hub, "transcribe");
                if widgets::link(ui, t("onboarding.demo.cancel")).clicked() {
                    field.stop(hub);
                }
            });
            return false;
        }

        let say = |ui: &mut Ui, main: &str, sub: &str| {
            ui.add_space(if sub.is_empty() { 22.0 } else { 10.0 });
            ui.label(RichText::new(main).font(theme::bold(18.0)));
            if !sub.is_empty() {
                ui.label(RichText::new(sub).font(theme::font(14.0)).color(p.muted));
            }
        };
        if let Some((way, _)) = self.learnt {
            let both = lessons[0] && lessons[1];
            match way {
                Way::Hold => say(
                    ui,
                    t("onboarding.try.doneHold"),
                    if both { "" } else { t("onboarding.try.doneHoldNext") },
                ),
                Way::Tap => say(
                    ui,
                    t("onboarding.try.doneTap"),
                    if both { "" } else { t("onboarding.try.doneTapNext") },
                ),
            }
            return false;
        }
        match self.phase {
            Phase::Typing(at) if at.elapsed().as_millis() > 400 => {
                say(ui, t("onboarding.try.watch"), "");
                return false;
            }
            Phase::Listening(_) | Phase::Holding | Phase::Locked => {
                let key = if self.phase == Phase::Locked {
                    "onboarding.try.tapAgain"
                } else {
                    "onboarding.try.letGo"
                };
                ui.add_space(20.0);
                self.line_with_keys(ui, hub, field, key, &keys, false);
                let time = ui.input(|i| i.time) as f32;
                let at = Rect::from_center_size(
                    pos2(rect.right() - 46.0, rect.center().y),
                    vec2(52.0, 22.0),
                );
                voice_bars(ui.painter(), at, time, p.primary);
                return false;
            }
            _ => {}
        }
        match self.trouble {
            Some(Trouble::Silent) => {
                ui.label(RichText::new(t("onboarding.try.silent")).font(theme::bold(16.0)));
                ui.label(
                    RichText::new(t("onboarding.try.silentSub"))
                        .font(theme::font(13.0))
                        .color(p.muted),
                );
                let chosen = hub.settings.selected_microphone.clone();
                if let Some(name) = device(ui, hub, "try microphone", chosen.as_deref(), true) {
                    hub.later(|app| commands::audio::set_selected_microphone(app, name));
                    self.trouble = None;
                }
                return false;
            }
            Some(Trouble::NoWords(_)) => {
                say(ui, t("onboarding.try.noWords"), t("onboarding.try.noWordsSub"));
                return false;
            }
            Some(Trouble::NothingTyped) => {
                say(
                    ui,
                    t("onboarding.try.nothingTyped"),
                    t("onboarding.try.nothingTypedSub"),
                );
                return false;
            }
            None => {}
        }
        if lessons[0] && lessons[1] {
            say(ui, t("onboarding.try.giveFive"), "");
            return false;
        }
        let mut faster = false;
        ui.add_space(if self.slow.is_some() { 8.0 } else { 20.0 });
        let key = if lessons[0] {
            "onboarding.try.tapNext"
        } else {
            "onboarding.try.hold"
        };
        self.line_with_keys(ui, hub, field, key, &keys, true);
        if let Some(wait) = self.slow {
            let name = hub.current_model().map_or(String::new(), |m| m.name.clone());
            let wait = tf("onboarding.try.seconds", &[("value", &format!("{wait:.1}"))]);
            let text = tf(
                "onboarding.try.slowLine",
                &[("name", &name), ("wait", &wait)],
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (tag, words) in pieces(&text) {
                    if tag.is_some() {
                        faster |= widgets::link(ui, &words).clicked();
                    } else {
                        let words = RichText::new(words).font(theme::font(13.5));
                        ui.label(words.color(p.muted));
                    }
                }
            });
        }
        faster
    }

    fn line_with_keys(
        &self,
        ui: &mut Ui,
        hub: &mut Hub,
        field: &mut ShortcutField,
        key: &str,
        keys: &[String],
        changeable: bool,
    ) {
        let text = find(key).unwrap_or(key);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(7.0, 6.0);
            for (tag, words) in pieces(text) {
                if tag.as_deref() == Some("keys") {
                    let down = if self.phase == Phase::Holding { 1.0 } else { 0.0 };
                    let response = widgets::key_caps(ui, keys, 15.0, down);
                    if changeable {
                        let label = tf(
                            "onboarding.try.changeKeys",
                            &[("keys", &keys.join("+"))],
                        );
                        let response = response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(label);
                        if response.clicked() {
                            field.start(hub, "transcribe");
                        }
                    }
                } else if !words.trim().is_empty() {
                    ui.label(RichText::new(words.trim()).font(theme::bold(17.0)));
                }
            }
        });
    }

    /// The wings: waiting, listening, high-fiving, and off to the tray.
    fn guide(&self, ui: &mut Ui, body: Rect) {
        let p = theme::of(ui);
        let time = ui.input(|i| i.time) as f32;
        let home = pos2(body.left() + 76.0, body.bottom() - 56.0);
        let middle = body.center() - vec2(0.0, 10.0);
        let (mut at, mut size, mut lift) = (home, GUIDE, 0.0);
        let mut burst = None;
        let mut seen = 1.0;
        match self.stage {
            Stage::Try => {
                lift = match self.phase {
                    Phase::Listening(_) | Phase::Holding | Phase::Locked => {
                        0.35 + 0.35 * (time * 7.0).sin()
                    }
                    Phase::Typing(_) => 0.5 + 0.5 * (time * 16.0).sin(),
                    Phase::Idle => 0.0,
                };
                if let Some((_, since)) = self.learnt {
                    let s = since.elapsed().as_secs_f32();
                    let hop = (s * 9.0).sin().abs() * (1.0 - s / 1.1).max(0.0);
                    at.y -= 16.0 * hop;
                    lift = hop;
                }
            }
            Stage::Windup(since) => {
                let k = ease_out(since.elapsed().as_secs_f32() / 0.95);
                at = home + (middle - home) * k;
                size = GUIDE + 130.0 * k;
                // Opens wide, ready to clap.
                lift = k;
            }
            Stage::Five(since) => {
                let k = (since.elapsed().as_secs_f32() / 0.32).min(1.0);
                if self.tried {
                    at = middle;
                    size = GUIDE + 130.0;
                    lift = 1.0 - ease_out((k * 2.2).min(1.0)) * 1.25;
                    burst = Some(k);
                } else {
                    let k = ease_out(k);
                    at = home + (middle - home) * k;
                    size = GUIDE + 60.0 * k;
                }
            }
            Stage::Fly(since) => {
                let k = (since.elapsed().as_secs_f32() / 0.56).min(1.0);
                let start = GUIDE + if self.tried { 130.0 } else { 60.0 };
                let target = tray_icon(body).center();
                at = middle + (target - middle) * k;
                at.y -= (k * std::f32::consts::PI).sin() * 90.0;
                size = start + (18.0 - start) * ease_out(k);
                lift = (k * 30.0).sin().abs();
                seen = 1.0 - ((k - 0.85) / 0.15).clamp(0.0, 1.0) * 0.4;
            }
            Stage::Set => return,
        }
        if !animations_on() {
            lift = 0.0;
        }
        if let Some(k) = burst {
            rays(ui, at, size, k, p.accent);
        }
        widgets::mark(
            ui.painter(),
            Rect::from_center_size(at, Vec2::splat(size)),
            p.accent.gamma_multiply(seen),
            p.primary.gamma_multiply(seen),
            lift,
        );
    }
}

fn rays(ui: &Ui, at: Pos2, size: f32, k: f32, color: Color32) {
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU + 0.3;
        let way = vec2(a.cos(), a.sin());
        let from = size * (0.58 + 0.2 * ease_out(k));
        let to = from + size * 0.16 * (1.0 - k);
        ui.painter().line_segment(
            [at + way * from, at + way * to],
            Stroke::new(5.0 * (1.0 - k) + 0.5, color),
        );
    }
}

/// The drawn taskbar of the last screen, where the wings end up.
pub fn taskbar(body: Rect) -> Rect {
    Rect::from_min_max(
        pos2(body.left() + 24.0, body.bottom() - 44.0),
        pos2(body.right() - 24.0, body.bottom() - 4.0),
    )
}

pub fn tray_icon(body: Rect) -> Rect {
    let bar = taskbar(body);
    Rect::from_center_size(pos2(bar.right() - 92.0, bar.center().y), Vec2::splat(20.0))
}
