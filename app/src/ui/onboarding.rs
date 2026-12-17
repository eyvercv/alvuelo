//! The first run: languages, microphone, speech model, a demo, a real try-out
//! and where Alvuelo lives afterwards. Progress is kept in a small file, so
//! closing the window halfway picks up at the same step.

use super::anim::{animations_on, ease_out};
use super::demo::{centred_row, spinner, tick, Demo};
use super::hub::Hub;
use super::i18n::{language, languages as app_languages, t, tf, tn};
use super::pages::general::chinese_options;
use super::pages::models::{grade_mark, role_name, speed_bars};
use super::shortcut_field::{caps, ShortcutField};
use super::theme::{self, Palette};
use super::try_it::{self, TryIt};
use super::widgets::{self, icon, Icon, Kind};
use super::{languages, set_language};
use crate::catalog::language_identity;
use crate::catalog::ranking::{self, Facts, Role};
use crate::commands;
use crate::commands::audio::PermissionAccess;
use crate::managers::model::DownloadProgress;
use crate::settings::{ChineseScript, ShortcutActivation, TranscribeAcceleratorSetting};
use crate::shortcut;
use crate::system_languages::{suggested_chinese_script, suggested_languages, system_languages};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Layout, Rect, RichText, Sense, Stroke, Ui,
    UiBuilder, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Welcome,
    Permissions,
    Model,
    Demo,
    Try,
    Done,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::Welcome,
        Step::Permissions,
        Step::Model,
        Step::Demo,
        Step::Try,
        Step::Done,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Permissions => "permissions",
            Step::Model => "model",
            Step::Demo => "demo",
            Step::Try => "try",
            Step::Done => "done",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Progress {
    step: Step,
    languages: Vec<String>,
    script: ChineseScript,
    /// The model the person chose; `None` follows the recommendation.
    model: Option<String>,
    /// One chosen from the whole list, shown as a fourth card.
    extra: Option<String>,
    /// The model this run is downloading or using.
    download: Option<String>,
    /// Holding and tapping, once learnt.
    lessons: [bool; 2],
    /// Where a detour from a later step goes back to.
    back_to: Option<Step>,
    at_login: bool,
}

impl Default for Progress {
    fn default() -> Self {
        let tags = || system_languages().iter().map(String::as_str);
        Self {
            step: Step::Welcome,
            languages: suggested_languages(tags()),
            script: suggested_chinese_script(tags()).unwrap_or(ChineseScript::AsTranscribed),
            model: None,
            extra: None,
            download: None,
            lessons: [false; 2],
            back_to: None,
            at_login: true,
        }
    }
}

/// The step after `now`, or the one a detour came from.
fn next_step(steps: &[Step], now: Step, back_to: Option<Step>) -> Option<Step> {
    if let Some(step) = back_to.filter(|s| *s != now) {
        return Some(step);
    }
    let i = steps.iter().position(|s| *s == now)?;
    steps.get(i + 1).copied()
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    /// From the debug page: shows everything and changes nothing.
    Preview,
    /// Only the microphone, for someone who set Alvuelo up before.
    Microphone,
}

pub struct Onboarding {
    mode: Mode,
    progress: Progress,
    saved: Progress,
    steps: Vec<Step>,
    entered: Instant,
    started: Instant,
    /// Suggested languages go first in the grid, and stay there.
    first: Vec<String>,
    query: String,
    microphone: bool,
    asked: Option<Instant>,
    checked: Instant,
    facts: HashMap<String, Facts>,
    facts_for: Vec<String>,
    all_models: bool,
    model_query: String,
    demo: Demo,
    try_it: TryIt,
    field: ShortcutField,
    input_started: bool,
    /// The download was seen running, so its end is worth telling.
    seen_loading: bool,
}

fn microphone_allowed() -> bool {
    let status = commands::audio::get_windows_microphone_permission_status();
    !status.supported || status.overall_access != PermissionAccess::Denied
}

fn progress_file(hub: &Hub) -> Option<PathBuf> {
    let dir = crate::portable::app_data_dir(&hub.app).ok()?;
    Some(dir.join("onboarding.json"))
}

fn time_left(progress: &DownloadProgress) -> Option<String> {
    let speed = progress.bytes_per_sec.filter(|s| *s > 1.0)?;
    let left = progress.total.saturating_sub(progress.downloaded) as f64 / speed;
    Some(clock(left))
}

fn clock(seconds: f64) -> String {
    let s = seconds.ceil().max(1.0) as u64;
    if s >= 60 {
        format!("{} min", s.div_ceil(60))
    } else {
        format!("{s} s")
    }
}

impl Onboarding {
    /// What has to be shown before the app itself, if anything.
    pub fn needed(hub: &mut Hub) -> Option<Self> {
        if hub.settings.onboarding_completed {
            return (!microphone_allowed()).then(|| Self::new(Mode::Microphone, Progress::default()));
        }
        Some(Self::open(hub, None))
    }

    /// A real run, or a preview that starts at `step` and changes nothing.
    pub fn open(hub: &mut Hub, step: Option<Step>) -> Self {
        if let Some(step) = step {
            let progress = Progress {
                step,
                ..Progress::default()
            };
            return Self::new(Mode::Preview, progress);
        }
        let saved = progress_file(hub)
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Progress>(&bytes).ok())
            .unwrap_or_default();
        let mut this = Self::new(Mode::Full, saved);
        // A model already on disk needs no choosing.
        if this.progress.download.is_none() {
            let selected = &hub.settings.selected_model;
            this.progress.download = hub
                .models
                .iter()
                .filter(|m| m.is_downloaded)
                .max_by_key(|m| m.id == *selected)
                .map(|m| m.id.clone());
        }
        if hub.settings.shortcut_activation != ShortcutActivation::HoldOrToggle {
            hub.run(|app| {
                shortcut::change_shortcut_activation_setting(app, ShortcutActivation::HoldOrToggle)
            });
        }
        this
    }

    fn new(mode: Mode, mut progress: Progress) -> Self {
        let microphone = mode != Mode::Preview && microphone_allowed();
        let steps: Vec<Step> = match mode {
            Mode::Microphone => vec![Step::Permissions],
            _ => Step::ALL
                .into_iter()
                .filter(|s| *s != Step::Permissions || !microphone)
                .collect(),
        };
        if !steps.contains(&progress.step) {
            progress.step = steps[0];
        }
        let first = progress.languages.clone();
        Self {
            mode,
            saved: progress.clone(),
            steps,
            entered: Instant::now(),
            started: Instant::now(),
            first,
            query: String::new(),
            microphone,
            asked: None,
            checked: Instant::now(),
            facts: HashMap::new(),
            facts_for: Vec::new(),
            all_models: false,
            model_query: String::new(),
            demo: Demo::default(),
            try_it: TryIt::default(),
            field: ShortcutField::default(),
            input_started: false,
            seen_loading: false,
            progress,
        }
    }

    fn preview(&self) -> bool {
        self.mode == Mode::Preview
    }

    fn go(&mut self, hub: &mut Hub, step: Step) {
        self.field.stop(hub);
        if self.progress.back_to == Some(step) {
            self.progress.back_to = None;
        }
        self.progress.step = step;
        self.entered = Instant::now();
        self.all_models = false;
        match step {
            Step::Demo => self.demo.restart(),
            Step::Try => self.try_it.restart(),
            _ => {}
        }
    }

    fn detour(&mut self, hub: &mut Hub, step: Step, back_to: Step) {
        self.go(hub, step);
        self.progress.back_to = Some(back_to);
    }

    fn onward(&mut self, hub: &mut Hub) {
        if let Some(step) = next_step(&self.steps, self.progress.step, self.progress.back_to) {
            self.go(hub, step);
        }
    }

    fn back(&mut self, hub: &mut Hub) {
        if let Some(step) = self.progress.back_to {
            self.go(hub, step);
            return;
        }
        let i = self.steps.iter().position(|s| *s == self.progress.step);
        if let Some(i) = i.filter(|i| *i > 0) {
            self.go(hub, self.steps[i - 1]);
        }
    }

    fn read_facts(&mut self, hub: &Hub) {
        let codes: Vec<String> = self
            .progress
            .languages
            .iter()
            .map(|l| language_identity(l).to_string())
            .collect();
        if self.facts.is_empty() || self.facts_for != codes {
            let cpu = hub.settings.transcribe_accelerator == TranscribeAcceleratorSetting::Cpu;
            self.facts = ranking::facts(&codes, cpu);
            self.facts_for = codes;
        }
    }

    /// The recommended, faster and more accurate models, in that order.
    fn picks(&self, hub: &Hub) -> Vec<(String, Role)> {
        let mut picks = Vec::new();
        for role in [Role::Recommended, Role::Faster, Role::Accurate] {
            let found = self.facts.iter().find(|(id, f)| {
                f.role == Some(role) && hub.model(id).is_some()
            });
            if let Some((id, _)) = found {
                picks.push((id.clone(), role));
            }
        }
        picks
    }

    fn chosen(&self, hub: &Hub) -> Option<String> {
        let p = &self.progress;
        p.model
            .clone()
            .or_else(|| p.download.clone())
            .filter(|id| hub.model(id).is_some())
            .or_else(|| self.picks(hub).first().map(|(id, _)| id.clone()))
    }

    /// Starts (or goes on with) the chosen model and puts it in use when ready.
    fn take_model(&mut self, hub: &mut Hub, id: String) {
        if !self.preview() {
            if let Some(old) = self.progress.download.clone() {
                let on_disk = hub.model(&old).is_some_and(|m| m.is_downloaded);
                if old != id && !on_disk && hub.is_downloading(&old) {
                    hub.stop_download(&old);
                }
            }
            hub.pick_model(&id);
        }
        self.progress.model = Some(id.clone());
        self.progress.download = Some(id);
        self.seen_loading = false;
    }

    /// Leaves the welcome, saving what the last screen decided.
    fn finish(&mut self, hub: &mut Hub) {
        if self.preview() {
            return;
        }
        let at_login = self.progress.at_login;
        hub.run(|app| shortcut::change_autostart_setting(app, at_login));
        hub.run(commands::complete_onboarding);
        super::whats_new::seen(hub);
        if let Some(path) = progress_file(hub) {
            let _ = std::fs::remove_file(path);
        }
        self.saved = self.progress.clone();
    }

    /// Draws the current step; true when there is nothing left to show.
    pub fn show(&mut self, ui: &mut Ui, hub: &mut Hub) -> bool {
        self.field.follow(ui, hub);
        self.read_facts(hub);
        if self.progress.download.as_deref().is_some_and(|id| hub.is_downloading(id)) {
            self.seen_loading = true;
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        // Typing and shortcuts are needed from the demo on: its keys can change.
        let live = matches!(self.progress.step, Step::Demo | Step::Try | Step::Done);
        if live && !self.input_started && !self.preview() {
            self.input_started = true;
            let app = hub.app.clone();
            std::thread::spawn(move || super::start_input(&app));
        }

        let full = ui.max_rect();
        let p = theme::of(ui);
        ui.painter().rect_filled(full, 0.0, p.bg);
        let top = full.with_max_y(full.top() + 48.0);
        let foot = full.with_min_y(full.bottom() - 76.0);
        let body = Rect::from_min_max(top.left_bottom(), foot.right_top());

        if self.steps.len() > 1 {
            self.dashes(ui, top);
        }
        let mut leave = self.corner(ui, hub, top);

        let since = self.entered.elapsed().as_secs_f32();
        let enter = if animations_on() && since < 0.34 {
            ui.ctx().request_repaint();
            ease_out(since / 0.34)
        } else {
            1.0
        };
        let placed = body.translate(vec2(0.0, 12.0 * (1.0 - enter)));
        let mut page = ui.new_child(
            UiBuilder::new()
                .id_salt(self.progress.step.name())
                .max_rect(placed)
                .layout(Layout::top_down(Align::Center)),
        );
        page.set_opacity(enter);
        let step = self.progress.step;
        let mut ahead = match step {
            Step::Welcome => {
                self.welcome(&mut page, hub);
                false
            }
            Step::Permissions => {
                self.permissions(&mut page, hub);
                false
            }
            Step::Model => {
                self.models(&mut page, hub);
                false
            }
            Step::Demo => {
                let (languages, script) = (&self.progress.languages, self.progress.script);
                self.demo
                    .show(&mut page, hub, &mut self.field, placed, languages, script);
                self.demo.left()
            }
            Step::Try => {
                let lessons = &mut self.progress.lessons;
                if self
                    .try_it
                    .show(&mut page, hub, &mut self.field, placed, lessons)
                {
                    self.detour(hub, Step::Model, Step::Try);
                }
                self.try_it.is_set()
            }
            Step::Done => {
                self.done(&mut page, hub, placed);
                false
            }
        };
        if self.progress.step == step && !ahead {
            let (back, next) = self.foot(ui, hub, foot);
            if back {
                if self.all_models {
                    self.all_models = false;
                } else {
                    self.back(hub);
                }
            }
            if next {
                match step {
                    Step::Welcome => {
                        self.save_languages(hub);
                        ahead = true;
                    }
                    Step::Permissions => {
                        leave |= self.mode == Mode::Microphone;
                        ahead = true;
                    }
                    Step::Model => {
                        if let Some(id) = self.chosen(hub) {
                            self.take_model(hub, id);
                        }
                        ahead = true;
                    }
                    Step::Demo => self.demo.leave(),
                    Step::Try => self.try_it.onward(),
                    Step::Done => {
                        self.finish(hub);
                        leave = true;
                    }
                }
            }
        }
        if ahead && self.progress.step == step {
            self.onward(hub);
        }
        if self.mode == Mode::Full && !leave && self.saved != self.progress {
            self.save(hub);
        }
        if leave {
            self.field.stop(hub);
            if self.preview() {
                set_language(&hub.settings.app_language);
            }
            ui.ctx().request_repaint();
        }
        leave
    }

    fn save(&mut self, hub: &Hub) {
        self.saved = self.progress.clone();
        let Some(path) = progress_file(hub) else { return };
        let bytes = serde_json::to_vec_pretty(&self.saved).expect("plain data");
        if let Err(error) = std::fs::write(&path, bytes) {
            log::warn!("Could not keep the welcome's progress: {error}");
        }
    }

    fn save_languages(&mut self, hub: &mut Hub) {
        if self.preview() {
            return;
        }
        let spoken = self.progress.languages.clone();
        hub.run(|app| shortcut::change_spoken_languages_setting(app, spoken));
        if self.progress.languages.iter().any(|l| is_chinese(l)) {
            let script = self.progress.script;
            hub.run(|app| shortcut::change_chinese_script_setting(app, script));
        }
    }

    fn dashes(&self, ui: &mut Ui, top: Rect) {
        let p = theme::of(ui);
        let now = self.steps.iter().position(|s| *s == self.progress.step).unwrap_or(0);
        let count = self.steps.len();
        let time = if animations_on() { 0.3 } else { 0.0 };
        let wide: Vec<f32> = (0..count)
            .map(|i| {
                let id = Id::unique(("dash", i));
                14.0 + 14.0 * ui.ctx().animate_bool_with_time(id, i == now, time)
            })
            .collect();
        let width = wide.iter().sum::<f32>() + 6.0 * (count - 1) as f32;
        let mut x = top.center().x - width / 2.0;
        for (i, w) in wide.iter().enumerate() {
            let dash = Rect::from_min_size(pos2(x, top.center().y - 2.0), vec2(*w, 4.0));
            let color = if i <= now { p.primary } else { p.border };
            ui.painter().rect_filled(dash, 2.0, color);
            x += w + 6.0;
        }
        let label = tf(
            "onboarding.shell.progress",
            &[("step", &(now + 1).to_string()), ("count", &count.to_string())],
        );
        ui.interact(top.shrink2(vec2(260.0, 12.0)), Id::unique("dashes"), Sense::hover())
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, &label)
            });
    }

    /// The app's language, or the way out of a preview. True to leave.
    fn corner(&mut self, ui: &mut Ui, hub: &mut Hub, top: Rect) -> bool {
        let place = top.shrink2(vec2(14.0, 6.0));
        let preview = self.preview();
        let welcome = self.progress.step == Step::Welcome;
        if !preview && !welcome {
            return false;
        }
        let mut leave = false;
        let mut chosen = None;
        widgets::inside(ui, place, Layout::right_to_left(Align::Center), |ui| {
            if preview {
                let text = t("settings.debug.onboardingPreview.exitButton");
                leave = widgets::button(ui, Kind::Plain, text).clicked();
            }
            if welcome {
                let options: Vec<(String, String)> = app_languages()
                    .map(|code| (code.to_owned(), languages::native(code)))
                    .collect();
                let now = language().to_owned();
                chosen = widgets::select(ui, "app language", &now, &options);
            }
        });
        if let Some(code) = chosen {
            set_language(&code);
            if !preview {
                hub.run(|app| shortcut::change_app_language_setting(app, code));
            }
        }
        leave
    }

    /// Back, a hint and the main button. Returns (back, next).
    fn foot(&mut self, ui: &mut Ui, hub: &mut Hub, rect: Rect) -> (bool, bool) {
        let p = theme::of(ui);
        let onward = t("onboarding.shell.continue").to_owned();
        let mut hint: Option<(String, Color32)> = None;
        let mut enabled = true;
        let mut label = Some(onward);
        match self.progress.step {
            Step::Welcome => {
                let spoken = &self.progress.languages;
                enabled = !spoken.is_empty();
                let weak: Vec<String> = spoken
                    .iter()
                    .filter(|l| ranking::is_weak_language(&language_identity(l)))
                    .cloned()
                    .collect();
                if !enabled {
                    hint = Some((t("onboarding.welcome.hint.pickOne").to_owned(), p.muted));
                } else if !weak.is_empty() {
                    let names = languages::join(&weak);
                    let text = tn(
                        "onboarding.welcome.hint.weak",
                        weak.len(),
                        &[("languages", &names)],
                    );
                    hint = Some((text, p.warning));
                }
            }
            Step::Permissions => {
                enabled = self.microphone;
                if !enabled {
                    let text = t("onboarding.permissions.hintMicrophone");
                    hint = Some((text.to_owned(), p.muted));
                }
            }
            Step::Model => {
                let id = self.chosen(hub);
                let model = id.as_deref().and_then(|id| hub.model(id)).cloned();
                enabled = model.is_some();
                if let Some(model) = model.filter(|m| {
                    !m.is_downloaded && (self.preview() || !hub.is_downloading(&m.id))
                }) {
                    let size = widgets::megabytes(model.size_mb * 1024 * 1024);
                    let other = self
                        .progress
                        .download
                        .clone()
                        .filter(|old| *old != model.id)
                        .and_then(|old| Some((hub.model(&old)?.name.clone(), hub.progress.get(&old)?)));
                    if let Some((name, progress)) = other {
                        let percent = format!("{:.0}", progress.percentage);
                        let values = [("name", name.as_str()), ("percent", percent.as_str())];
                        hint = Some((tf("onboarding.model.pauses", &values), p.muted));
                        label = Some(tf("onboarding.model.downloadInstead", &[("size", &size)]));
                    } else {
                        hint = Some((t("onboarding.model.hint").to_owned(), p.muted));
                        label = Some(tf("onboarding.model.download", &[("size", &size)]));
                    }
                }
            }
            Step::Demo => label = Some(t("onboarding.demo.tryIt").to_owned()),
            Step::Try => {
                label = self.try_it.button(&self.progress.lessons).map(str::to_owned);
                if label.is_none() {
                    return (false, false);
                }
            }
            Step::Done => {
                label = Some(t("onboarding.done.finish").to_owned());
                hint = Some((t("onboarding.done.hint").to_owned(), p.muted));
            }
        }

        let first = self.steps.first() == Some(&self.progress.step);
        let place = rect.shrink2(vec2(24.0, 16.0));
        let mut back = false;
        let mut next = false;
        ui.painter()
            .hline(rect.x_range(), rect.top(), Stroke::new(1.0, p.border));
        widgets::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
            if !first {
                back = widgets::button(ui, Kind::Ghost, t("onboarding.shell.back")).clicked();
            }
            if matches!(self.progress.step, Step::Demo | Step::Try) {
                self.download_line(ui, hub);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(label) = &label {
                    ui.add_enabled_ui(enabled, |ui| {
                        next = widgets::big_button(ui, label).clicked();
                    });
                }
                if let Some((text, color)) = &hint {
                    ui.add_space(8.0);
                    let text = RichText::new(text).font(theme::font(13.5)).color(*color);
                    ui.add(egui::Label::new(text).wrap().halign(Align::Max));
                }
            });
        });
        let free = ui.ctx().memory(|m| m.focused().is_none());
        if enabled && free && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            next = true;
        }
        if !first && ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.all_models {
            back = true;
        }
        (back, next)
    }

    /// How the model's download goes, in one or two short lines.
    fn download_line(&mut self, ui: &mut Ui, hub: &mut Hub) {
        let p = theme::of(ui);
        let Some(id) = self.progress.download.clone().filter(|_| !self.preview()) else {
            return;
        };
        let Some(model) = hub.model(&id).cloned() else { return };
        let name = [("name", model.name.as_str())];
        let lines = |ui: &mut Ui, main: &str, sub: &str| {
            if sub.is_empty() {
                ui.label(RichText::new(main).font(theme::bold(13.0)));
                return;
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(4.0);
                ui.label(RichText::new(main).font(theme::bold(13.0)));
                ui.label(RichText::new(sub).font(theme::font(12.0)).color(p.muted));
            });
        };
        if self.progress.step != Step::Done {
            ui.add_space(10.0);
        }
        if hub.verifying.contains(&id) {
            spinner(ui, 18.0, p.primary);
            lines(
                ui,
                &tf("onboarding.download.checkingName", &name),
                t("onboarding.download.checkingDetail"),
            );
        } else if let Some(progress) = hub.progress.get(&id).cloned() {
            ring(ui, progress.percentage as f32 / 100.0, p);
            let done = widgets::megabytes(progress.downloaded);
            let total = widgets::megabytes(progress.total);
            let sub = match time_left(&progress) {
                Some(time) => tf(
                    "onboarding.download.progressLeft",
                    &[("done", &done), ("total", &total), ("time", &time)],
                ),
                None => tf(
                    "onboarding.download.progress",
                    &[("done", &done), ("total", &total)],
                ),
            };
            lines(ui, &tf("onboarding.download.downloading", &name), &sub);
        } else if model.is_downloaded {
            if self.seen_loading {
                tick(ui, 18.0);
                lines(ui, &tf("onboarding.download.ready", &name), "");
            }
        } else if !model.is_downloading {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            icon(ui.painter(), rect, Icon::Alert, p.danger);
            lines(
                ui,
                &tf("onboarding.download.stopped", &name),
                t("onboarding.download.retryDetail"),
            );
            let retry = t("onboarding.download.retryDownload");
            if widgets::button(ui, Kind::Plain, retry).clicked() {
                hub.pick_model(&id);
            }
        }
    }

    fn welcome(&mut self, ui: &mut Ui, hub: &mut Hub) {
        let p = theme::of(ui);
        let since = self.started.elapsed().as_secs_f32();
        let beat = if animations_on() && since < 1.6 {
            ui.ctx().request_repaint();
            (since * 8.0).sin().abs() * (1.0 - since / 1.6)
        } else {
            0.0
        };
        let (place, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
        widgets::mark(ui.painter(), place, p.accent, p.primary, beat);
        ui.add_space(2.0);
        ui.label(RichText::new(t("onboarding.welcome.title")).font(theme::title(27.0)));
        ui.label(
            RichText::new(t("onboarding.welcome.subtitle"))
                .font(theme::font(15.0))
                .color(p.muted),
        );
        ui.add_space(10.0);
        let search = widgets::search_field(
            ui,
            &mut self.query,
            t("onboarding.welcome.languagesLabel"),
            600.0,
        );
        if self.entered.elapsed().as_millis() < 50 {
            search.request_focus();
        }
        ui.add_space(8.0);

        let chinese = self.progress.languages.iter().any(|l| is_chinese(l));
        let mut codes: Vec<&str> = languages::search(&self.query);
        if self.query.trim().is_empty() {
            codes.sort_by_key(|c| !self.first.iter().any(|f| f == c));
        }
        let height = ui.available_height() - if chinese { 70.0 } else { 6.0 };
        let mut pressed = None;
        ui.allocate_ui(vec2(600.0, height), |ui| {
            if codes.is_empty() {
                let query = self.query.trim().to_owned();
                let text = tf("onboarding.welcome.noMatch", &[("query", &query)]);
                ui.label(RichText::new(text).color(p.muted));
            }
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            let rows = codes.len().div_ceil(3);
            egui::ScrollArea::vertical()
                .id_salt("languages")
                .auto_shrink(false)
                .show_rows(ui, 38.0, rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            for code in codes.iter().skip(row * 3).take(3) {
                                let on = self.progress.languages.iter().any(|l| l == code);
                                if language_card(ui, code, on).clicked() {
                                    pressed = Some(code.to_string());
                                }
                            }
                        });
                    }
                });
        });
        if let Some(code) = pressed {
            let spoken = &mut self.progress.languages;
            match spoken.iter().position(|l| *l == code) {
                Some(i) => drop(spoken.remove(i)),
                None => spoken.push(code),
            }
            self.read_facts(hub);
            // A model that misses one of the languages is no longer the choice.
            let misses = |id: &String| self.facts.get(id).is_some_and(|f| !f.missing.is_empty());
            if self.progress.model.as_ref().is_some_and(misses) {
                self.progress.model = None;
            }
        }
        if chinese {
            ui.add_space(4.0);
            let spoken: Vec<String> = self
                .progress
                .languages
                .iter()
                .filter(|l| is_chinese(l))
                .cloned()
                .collect();
            let names = languages::join(&spoken);
            let text = tf(
                "onboarding.welcome.chinese.question",
                &[("languages", &names)],
            );
            ui.label(RichText::new(text).font(theme::font(13.5)).color(p.muted));
            centred_row(ui, "chinese", |ui| {
                for (script, name) in chinese_options() {
                    let on = self.progress.script == script;
                    let kind = if on { Kind::Primary } else { Kind::Plain };
                    if widgets::button(ui, kind, &name).clicked() {
                        self.progress.script = script;
                    }
                }
            });
        }
    }

    fn permissions(&mut self, ui: &mut Ui, hub: &mut Hub) {
        let p = theme::of(ui);
        if !self.preview() && self.checked.elapsed() >= Duration::from_secs(1) {
            self.checked = Instant::now();
            self.microphone = microphone_allowed();
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        if self.microphone {
            self.asked = None;
        }
        // Back from Settings without having turned it on.
        let focused = ui.input(|i| i.focused);
        if focused && self.asked.is_some_and(|at| at.elapsed() > Duration::from_secs(15)) {
            self.asked = None;
        }
        ui.add_space(50.0);
        if self.mode == Mode::Microphone {
            let text = t("onboarding.permissions.welcomeBack");
            ui.label(RichText::new(text).font(theme::font(14.0)).color(p.primary));
        }
        ui.label(RichText::new(t("onboarding.permissions.titleWindows")).font(theme::title(28.0)));
        ui.label(
            RichText::new(t("onboarding.permissions.subtitleWindows"))
                .font(theme::font(15.0))
                .color(p.muted),
        );
        ui.add_space(26.0);
        let mut allow = false;
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(16)
            .inner_margin(18)
            .show(ui, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                    ui.painter().rect_filled(rect, 13.0, p.primary);
                    icon(ui.painter(), rect.shrink(11.0), Icon::Mic, p.on_primary);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.set_width(320.0);
                        ui.label(
                            RichText::new(t("onboarding.permissions.microphone.name"))
                                .font(theme::bold(16.0)),
                        );
                        let why = if self.asked.is_some() {
                            "onboarding.permissions.turnOnWindows"
                        } else {
                            "onboarding.permissions.microphone.why"
                        };
                        let why = RichText::new(t(why)).font(theme::font(13.5)).color(p.muted);
                        ui.add(egui::Label::new(why).wrap());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.microphone {
                            ui.label(t("onboarding.permissions.allowed"));
                            tick(ui, 20.0);
                        } else if self.asked.is_some() {
                            ui.label(
                                RichText::new(t("onboarding.permissions.waiting")).color(p.muted),
                            );
                            spinner(ui, 18.0, p.primary);
                        } else {
                            let text = t("onboarding.permissions.allow");
                            allow = widgets::button(ui, Kind::Primary, text).clicked();
                        }
                    });
                });
            });
        if allow {
            if self.preview() {
                self.microphone = true;
            } else {
                self.asked = Some(Instant::now());
                hub.run(|_| commands::audio::open_microphone_privacy_settings());
            }
        }
    }

    fn models(&mut self, ui: &mut Ui, hub: &mut Hub) {
        let p = theme::of(ui);
        ui.label(RichText::new(t("onboarding.model.title")).font(theme::title(27.0)));
        ui.label(
            RichText::new(t("onboarding.model.subtitle"))
                .font(theme::font(14.5))
                .color(p.muted),
        );
        ui.add_space(12.0);
        if self.all_models {
            self.every_model(ui, hub);
            return;
        }
        let typed: String = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect()
        });
        if !typed.trim().is_empty() {
            self.all_models = true;
            self.model_query = typed;
            return;
        }
        let mut cards: Vec<(String, Option<Role>)> = self
            .picks(hub)
            .into_iter()
            .map(|(id, role)| (id, Some(role)))
            .collect();
        let chosen = self.chosen(hub);
        for id in [&self.progress.extra, &chosen].into_iter().flatten() {
            if hub.model(id).is_some() && !cards.iter().any(|(c, _)| c == id) {
                cards.push((id.clone(), None));
            }
        }
        let count = hub.models.len();
        egui::ScrollArea::vertical()
            .id_salt("cards")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 9.0;
                    for (id, role) in &cards {
                        let on = chosen.as_ref() == Some(id);
                        if self.model_card(ui, hub, id, *role, on) && !on {
                            self.progress.model = Some(id.clone());
                        }
                    }
                    let text = tf("onboarding.model.showAll", &[("count", &count.to_string())]);
                    if widgets::button(ui, Kind::Ghost, &text).clicked() {
                        self.all_models = true;
                        self.model_query.clear();
                    }
                });
            });
    }

    fn model_card(
        &self,
        ui: &mut Ui,
        hub: &Hub,
        id: &str,
        role: Option<Role>,
        on: bool,
    ) -> bool {
        let p = theme::of(ui);
        let Some(model) = hub.model(id) else { return false };
        let facts = self.facts.get(id);
        let key = ui.scope_id().with(("model", id));
        let hovered = ui.ctx().read_response(key).is_some_and(|r| r.hovered() || r.has_focus());
        let edge = if on {
            Stroke::new(2.0, p.primary)
        } else if hovered {
            Stroke::new(1.0, p.muted)
        } else {
            Stroke::new(1.0, p.border)
        };
        let frame = egui::Frame::new()
            .fill(if on { p.surface } else { p.bg })
            .stroke(edge)
            .corner_radius(14)
            .inner_margin(egui::Margin::symmetric(18, if on { 14 } else { 10 }));
        let shown = frame.show(ui, |ui| {
            ui.set_width(540.0);
            ui.style_mut().interaction.selectable_labels = false;
            ui.spacing_mut().item_spacing.y = 4.0;
            let title = role.map_or(t("modelTable.roles.fromAll"), role_name);
            let quiet = |text: &str| RichText::new(text).font(theme::font(13.0)).color(p.muted);
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                let ring = Stroke::new(if on { 5.5 } else { 1.5 }, if on { p.primary } else { p.muted });
                ui.painter()
                    .circle_stroke(dot.center(), if on { 6.0 } else { 8.0 }, ring);
                ui.label(RichText::new(title).font(theme::bold(15.5)));
                ui.label(quiet(&model.name));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(quiet(&widgets::megabytes(model.size_mb * 1024 * 1024)));
                    if let Some(facts) = facts {
                        speed_bars(ui, ranking::speed_level(facts.wait));
                        grade_mark(ui, facts);
                    }
                });
            });
            let line = role.map(|role| {
                let name = match role {
                    Role::Recommended => "recommended",
                    Role::Faster => "faster",
                    Role::Accurate => "accurate",
                };
                let set = if on { "lines" } else { "shorts" };
                t(&format!("onboarding.model.{set}.{name}"))
            });
            if let Some(line) = line {
                ui.horizontal(|ui| {
                    ui.add_space(26.0);
                    ui.label(quiet(line));
                });
            }
            if !on {
                return;
            }
            ui.horizontal(|ui| {
                ui.add_space(26.0);
                if model.supports_streaming {
                    widgets::pill(ui, t("modelTable.tags.preview"), p.success);
                }
                if model.supports_translation {
                    widgets::pill(ui, t("modelTable.tags.translate"), p.muted);
                }
                if let Some(facts) = facts {
                    let level = ranking::speed_level(facts.wait);
                    let set = if model.supports_streaming { "speedWordsPreview" } else { "speedWords" };
                    ui.label(quiet(t(&format!("modelTable.{set}.{level}"))));
                }
            });
            self.card_download(ui, hub, id, model.is_downloaded);
        });
        let rect = shown.response.rect;
        let response = ui
            .interact(rect, key, Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &model.name)
        });
        response.clicked()
    }

    fn card_download(&self, ui: &mut Ui, hub: &Hub, id: &str, on_disk: bool) {
        let p = theme::of(ui);
        if on_disk || self.preview() {
            return;
        }
        if let Some(progress) = hub.progress.get(id) {
            let percent = format!("{:.0}", progress.percentage);
            let done = widgets::megabytes(progress.downloaded);
            let total = widgets::megabytes(progress.total);
            let text = tf(
                "onboarding.download.cardProgress",
                &[("percent", &percent), ("done", &done), ("total", &total)],
            );
            ui.add_space(4.0);
            widgets::progress(ui, 540.0, Some(progress.percentage as f32 / 100.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new(text).font(theme::font(12.5)).color(p.muted));
                if let Some(time) = time_left(progress) {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = tf("onboarding.download.timeLeft", &[("time", &time)]);
                        ui.label(RichText::new(text).font(theme::font(12.5)).color(p.muted));
                    });
                }
            });
        } else if hub.failed.contains_key(id) {
            let text = t("onboarding.download.failed");
            ui.label(RichText::new(text).font(theme::bold(13.0)).color(p.danger));
        }
    }

    /// The whole catalogue: those that hear every language first.
    fn every_model(&mut self, ui: &mut Ui, hub: &mut Hub) {
        let p = theme::of(ui);
        let hint = t("onboarding.model.label");
        let search = widgets::search_field(ui, &mut self.model_query, hint, 560.0);
        if !search.has_focus() && ui.ctx().memory(|m| m.focused().is_none()) {
            search.request_focus();
            // Keep typing after the letter that opened the list.
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), search.id) {
                let end = egui::text::CCursor::new(self.model_query.chars().count());
                let range = egui::text::CCursorRange::one(end);
                state.cursor.set_char_range(Some(range));
                state.store(ui.ctx(), search.id);
            }
        }
        ui.add_space(8.0);
        let query = self.model_query.trim().to_lowercase();
        let rank = |id: &str| {
            self.facts
                .get(id)
                .map_or((true, f64::MAX), |f| (!f.missing.is_empty(), f.rank))
        };
        let mut list: Vec<_> = hub
            .models
            .iter()
            .filter(|m| m.name.to_lowercase().contains(&query))
            .collect();
        list.sort_by(|a, b| {
            let ((am, ar), (bm, br)) = (rank(&a.id), rank(&b.id));
            am.cmp(&bm).then(ar.total_cmp(&br))
        });
        let chosen = self.chosen(hub);
        let mut pressed = None;
        ui.allocate_ui(vec2(560.0, ui.available_height()), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("every model")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let mut partial = false;
                    for model in list {
                        if rank(&model.id).0 && !partial {
                            partial = true;
                            ui.add_space(8.0);
                            let text = t("modelTable.missingLanguage");
                            ui.label(RichText::new(text).font(theme::bold(13.0)).color(p.muted));
                        }
                        let size = widgets::megabytes(model.size_mb * 1024 * 1024);
                        let on = chosen.as_ref() == Some(&model.id);
                        if languages::option(ui, &model.name, &size, on).clicked() {
                            pressed = Some(model.id.clone());
                        }
                    }
                });
        });
        if let Some(id) = pressed {
            self.progress.extra = Some(id.clone());
            self.progress.model = Some(id);
            self.all_models = false;
        }
    }

    /// The drawn tray, with Alvuelo's panel open over it.
    fn done(&mut self, ui: &mut Ui, hub: &mut Hub, body: Rect) {
        let p = theme::of(ui);
        let keys = hub
            .settings
            .bindings
            .get("transcribe")
            .map(|b| caps(&b.current_binding))
            .unwrap_or_default();
        let left = Rect::from_min_max(
            pos2(body.left() + 40.0, body.top() + 92.0),
            pos2(body.left() + 318.0, body.bottom() - 60.0),
        );
        widgets::inside(ui, left, Layout::top_down(Align::Min), |ui| {
            ui.label(RichText::new(t("onboarding.done.title")).font(theme::title(34.0)));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (tag, words) in super::i18n::pieces(t("onboarding.done.subTray")) {
                    if tag.is_some() {
                        widgets::key_caps(ui, &keys, 13.0, 0.0);
                    } else {
                        let words = RichText::new(words.trim()).font(theme::font(15.5));
                        ui.label(words.color(p.muted));
                    }
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| self.download_line(ui, hub));
        });

        // The taskbar.
        let bar = try_it::taskbar(body);
        ui.painter().rect_filled(bar, 12.0, Color32::from_rgb(0x2a, 0x10, 0x1c));
        for i in 0..5 {
            let at = pos2(bar.left() + 26.0 + i as f32 * 30.0, bar.center().y);
            let tone = Color32::from_white_alpha(if i == 0 { 150 } else { 50 });
            ui.painter()
                .rect_filled(Rect::from_center_size(at, Vec2::splat(18.0)), 5.0, tone);
        }
        let tray = try_it::tray_icon(body);
        ui.painter()
            .rect_filled(tray.expand(7.0), 8.0, Color32::from_white_alpha(40));
        widgets::mark(ui.painter(), tray, Color32::WHITE, Color32::WHITE, 0.0);
        ui.painter().text(
            pos2(bar.right() - 16.0, bar.center().y),
            Align2::RIGHT_CENTER,
            "9:41",
            theme::bold(13.0),
            Color32::WHITE,
        );

        // The panel grows out of the icon.
        let k = if animations_on() {
            let k = self.entered.elapsed().as_secs_f32() / 0.32;
            if k < 1.0 {
                ui.ctx().request_repaint();
            }
            ease_out(k)
        } else {
            1.0
        };
        let size = vec2(336.0, 254.0);
        let place = Rect::from_min_size(
            pos2(bar.right() - size.x, bar.top() - 12.0 - size.y + 14.0 * (1.0 - k)),
            size,
        );
        let mut panel = ui.new_child(UiBuilder::new().max_rect(place));
        panel.multiply_opacity(k);
        let ui = &mut panel;
        ui.painter().add(
            ui.visuals()
                .popup_shadow
                .as_shape(place, egui::CornerRadius::same(16)),
        );
        ui.painter().rect(
            place,
            16.0,
            p.surface,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let mut detour = None;
        widgets::inside(ui, place.shrink(16.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                widgets::mark(ui.painter(), rect, p.accent, p.primary, 0.0);
                ui.label(RichText::new(t("onboarding.done.panel.name")).font(theme::bold(16.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let id = self.progress.download.as_deref();
                    let ready = self.preview()
                        || id.and_then(|id| hub.model(id)).is_some_and(|m| m.is_downloaded);
                    if ready {
                        widgets::pill(ui, t("onboarding.done.panel.ready"), p.success);
                    } else {
                        let percent = id
                            .and_then(|id| hub.progress.get(id))
                            .map_or("…".to_owned(), |d| format!("{:.0} %", d.percentage));
                        widgets::pill(ui, &percent, p.warning);
                    }
                });
            });
            widgets::divider(ui);
            let spoken = languages::join(&self.progress.languages);
            if panel_row(ui, t("onboarding.done.panel.languages"), &spoken) {
                detour = Some(Step::Welcome);
            }
            let model = self
                .chosen(hub)
                .and_then(|id| hub.model(&id).map(|m| m.name.clone()))
                .unwrap_or_default();
            if panel_row(ui, t("onboarding.done.panel.model"), &model) {
                detour = Some(Step::Model);
            }
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 38.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let text = t("onboarding.done.panel.shortcut");
                    ui.label(RichText::new(text).font(theme::font(13.5)).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.field.show(ui, hub, "transcribe");
                    });
                },
            );
            widgets::divider(ui);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 38.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let text = t("onboarding.done.atLogin");
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width() - 56.0, 36.0),
                        Layout::left_to_right(Align::Center).with_main_wrap(true),
                        |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(RichText::new(text).font(theme::font(13.5)));
                        },
                    );
                    if widgets::toggle(ui, self.progress.at_login, text).clicked() {
                        self.progress.at_login = !self.progress.at_login;
                    }
                },
            );
        });
        if let Some(step) = detour {
            self.detour(hub, step, Step::Done);
        }
    }
}

fn is_chinese(code: &str) -> bool {
    matches!(code.split('-').next(), Some("zh" | "yue"))
}

fn language_card(ui: &mut Ui, code: &str, on: bool) -> egui::Response {
    let p = theme::of(ui);
    let width = (600.0 - 2.0 * 8.0 - 12.0) / 3.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());
    let (native, name) = (languages::native(code), languages::name(code));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &native)
    });
    let edge = if on || response.has_focus() {
        Stroke::new(1.6, p.primary)
    } else if response.hovered() {
        Stroke::new(1.0, p.muted)
    } else {
        Stroke::new(1.0, p.border)
    };
    let fill = if on { p.primary.gamma_multiply(0.09) } else { p.surface };
    ui.painter()
        .rect(rect, 10.0, fill, edge, egui::StrokeKind::Inside);
    let painter = ui
        .painter()
        .with_clip_rect(rect.with_max_x(rect.right() - 28.0).intersect(ui.clip_rect()));
    let main = painter.text(
        rect.left_center() + vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        &native,
        theme::bold(13.5),
        p.text,
    );
    if name != native {
        painter.text(
            pos2(main.right() + 7.0, rect.center().y),
            Align2::LEFT_CENTER,
            &name,
            theme::font(12.0),
            p.muted,
        );
    }
    if on {
        let at = Rect::from_center_size(rect.right_center() - vec2(17.0, 0.0), Vec2::splat(14.0));
        icon(ui.painter(), at, Icon::Check, p.primary);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A line of the tray panel that leads back to its step.
fn panel_row(ui: &mut Ui, label: &str, value: &str) -> bool {
    let p = theme::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    response.widget_info(|| {
        let text = format!("{label}: {value}");
        egui::WidgetInfo::labeled(egui::Role::Button, true, text)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), 8.0, p.alt);
    }
    let label = ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        theme::font(13.5),
        p.muted,
    );
    let mut job = egui::text::LayoutJob::simple_singleline(value.to_owned(), theme::bold(13.5), p.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - label.right() - 30.0);
    let galley = ui.painter().layout_job(job);
    let at = pos2(
        rect.right() - 16.0 - galley.size().x,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, p.text);
    let x = rect.right() - 6.0;
    let y = rect.center().y;
    ui.painter().add(egui::Shape::line(
        vec![pos2(x - 2.0, y - 4.0), pos2(x + 2.0, y), pos2(x - 2.0, y + 4.0)],
        Stroke::new(1.5, p.muted),
    ));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// A small round progress.
fn ring(ui: &mut Ui, fraction: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    ui.painter()
        .circle_stroke(rect.center(), 8.0, Stroke::new(2.5, p.border));
    let turn = std::f32::consts::TAU * fraction.clamp(0.02, 0.99);
    let points = (0..=32)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + turn * i as f32 / 32.0;
            rect.center() + vec2(a.cos(), a.sin()) * 8.0
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(2.5, p.primary)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detour_returns_where_it_started() {
        let steps = Step::ALL;
        assert_eq!(next_step(&steps, Step::Welcome, None), Some(Step::Permissions));
        assert_eq!(next_step(&steps, Step::Welcome, Some(Step::Done)), Some(Step::Done));
        assert_eq!(next_step(&steps, Step::Done, None), None);
    }

    #[test]
    fn old_or_broken_progress_still_loads() {
        let read: Progress = serde_json::from_str(r#"{"step":"demo","new_thing":1}"#).unwrap();
        assert_eq!(read.step, Step::Demo);
        assert!(read.at_login && !read.languages.is_empty());
    }

    #[test]
    fn clocks_round_up() {
        assert_eq!(clock(0.2), "1 s");
        assert_eq!(clock(61.0), "2 min");
    }
}
