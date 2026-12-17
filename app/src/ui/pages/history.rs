//! History: every transcription with its recording, newest first.

use crate::commands;
use crate::managers::history::{HistoryEntry, HistoryManager, HistoryUpdatePayload, PaginatedHistory};
use crate::managers::transcription_jobs::TranscriptionJobStatus;
use crate::ui::{
    app::transcribe_file,
    hub::Hub,
    i18n::{self, t, tf},
    theme,
    widgets::{self, Icon, Kind},
};
use eframe::egui::{
    self, vec2, Align, CornerRadius, Layout, Rect, RichText, Sense, Ui, WidgetInfo,
};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;

const PAGE: usize = 30;
const LINES_FOLDED: usize = 4;
const MEDIA: [&str; 14] = [
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "oga", "opus", "aif", "aiff", "mp4", "m4v", "mov",
    "webm",
];

#[derive(Default)]
pub struct State {
    entries: Vec<HistoryEntry>,
    started: bool,
    has_more: bool,
    asking: bool,
    /// Files being read before they become entries, newest first.
    reading: Vec<String>,
    open: HashSet<i64>,
    copied: Option<(i64, f64)>,
    /// Pressed cancel, waiting for the job to stop.
    cancelling: HashSet<i64>,
    playing: Option<Playing>,
    lengths: HashMap<String, f32>,
}

struct Playing {
    id: i64,
    length: f32,
    player: rodio::Player,
    // Sound stops when this is dropped.
    _output: MixerDeviceSink,
}

impl Playing {
    fn open(id: i64, path: &Path, from: f32) -> Result<Self, Box<dyn std::error::Error>> {
        let output = DeviceSinkBuilder::from_default_device()?
            .with_buffer_size(rodio::cpal::BufferSize::Default)
            .open_stream()?;
        let player = rodio::Player::connect_new(output.mixer());
        let sound = Decoder::try_from(std::fs::File::open(path)?)?;
        let length = sound.total_duration().unwrap_or_default().as_secs_f32();
        player.append(sound);
        if from > 0.0 {
            player.try_seek(Duration::from_secs_f32(from))?;
        }
        Ok(Self {
            id,
            length,
            player,
            _output: output,
        })
    }
}

impl State {
    /// Takes in what happened, also while another page is open.
    pub fn follow(&mut self, hub: &mut Hub) {
        for (name, value) in hub.events.clone() {
            match name.as_str() {
                "reading-file" => {
                    if let Some(file) = value.as_str() {
                        self.reading.insert(0, file.to_owned());
                    }
                }
                "file-read" => {
                    let read = self.reading.iter().rposition(|r| Some(r.as_str()) == value.as_str());
                    if let Some(i) = read {
                        self.reading.remove(i);
                    }
                }
                "history-update-payload" => match serde_json::from_value(value) {
                    Ok(HistoryUpdatePayload::Added { entry }) => {
                        self.entries.retain(|e| e.id != entry.id);
                        self.entries.insert(0, entry);
                    }
                    Ok(HistoryUpdatePayload::Updated { entry }) => {
                        if let Some(old) = self.entries.iter_mut().find(|e| e.id == entry.id) {
                            *old = entry;
                        }
                    }
                    // Both are already on screen: the page made them.
                    _ => {}
                },
                "history-reload" => self.restart(hub),
                _ => {}
            }
        }
        let running = &hub.jobs;
        self.cancelling.retain(|id| is_active(running.get(id)));
        if self.asking {
            if let Some(page) = hub.answer::<PaginatedHistory>("history") {
                hub.forget("history");
                self.asking = false;
                self.started = true;
                self.has_more = page.has_more;
                let known: HashSet<i64> = self.entries.iter().map(|e| e.id).collect();
                let new = page.entries.into_iter().filter(|e| !known.contains(&e.id));
                self.entries.extend(new);
            }
        }
        if self.playing.as_ref().is_some_and(|p| p.player.empty()) {
            self.playing = None;
        }
    }

    fn restart(&mut self, hub: &mut Hub) {
        self.entries.clear();
        self.started = false;
        self.asking = false;
        hub.forget("history");
    }

    fn more(&mut self, hub: &mut Hub) {
        if self.asking {
            return;
        }
        self.asking = true;
        let cursor = self.entries.last().map(|e| e.id);
        hub.ask("history", move |app| async move {
            let history = Arc::clone(&app.state::<Arc<HistoryManager>>());
            history
                .get_history_entries(cursor, Some(PAGE))
                .await
                .map_err(|e| e.to_string())
        });
    }

    fn play(&mut self, hub: &mut Hub, entry: &HistoryEntry, from: f32) {
        self.playing = None;
        let manager = Arc::clone(&hub.app.state::<Arc<HistoryManager>>());
        let path = manager.get_audio_file_path(&entry.file_name);
        match Playing::open(entry.id, &path, from) {
            Ok(playing) => self.playing = Some(playing),
            Err(error) => hub.fail(error.to_string()),
        }
    }
}

fn is_active(job: Option<&TranscriptionJobStatus>) -> bool {
    matches!(
        job,
        Some(TranscriptionJobStatus::Queued | TranscriptionJobStatus::Running { .. })
    )
}

pub fn show(ui: &mut Ui, hub: &mut Hub, state: &mut State) {
    let p = theme::of(ui);
    if !state.started {
        state.more(hub);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(t("settings.history.title")).font(theme::title(22.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let folder = t("settings.history.openFolder");
            if widgets::icon_button(ui, Icon::Folder, folder).clicked() {
                hub.run(commands::open_recordings_folder);
            }
            let label = t("settings.history.transcribeFile");
            if widgets::button(ui, Kind::Primary, label).clicked() {
                pick_files();
            }
        });
    });
    ui.add_space(8.0);
    // The picker runs on its own thread so the window keeps moving.
    if let Some(files) = hub.event("picked-files").cloned() {
        let paths: Vec<std::path::PathBuf> = serde_json::from_value(files).unwrap_or_default();
        for path in paths {
            transcribe_file(hub, path);
        }
    }

    if state.entries.is_empty() && state.reading.is_empty() {
        let text = if state.started {
            t("settings.history.empty")
        } else {
            t("settings.history.loading")
        };
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            widgets::icon(
                &ui.painter().clone(),
                ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover()).0,
                Icon::History,
                p.border,
            );
            ui.add_space(8.0);
            ui.label(RichText::new(text).color(p.muted));
        });
        return;
    }

    for name in &state.reading {
        widgets::card(ui, "", |ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(name).font(theme::bold(13.0)));
            pulse(ui, t("settings.history.readingFile"));
            ui.add_space(12.0);
        });
    }
    let entries = state.entries.clone();
    for entry in &entries {
        ui.push_id(entry.id, |ui| {
            widgets::card(ui, "", |ui| card(ui, hub, state, entry));
        });
    }
    if state.has_more {
        let (end, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        if ui.clip_rect().expand(400.0).intersects(end) {
            state.more(hub);
        }
    }
    if state.playing.is_some() {
        ui.ctx().request_repaint();
    }
}

fn pick_files() {
    std::thread::spawn(|| {
        let picked = rfd::FileDialog::new()
            .add_filter(t("settings.history.mediaFiles"), &MEDIA)
            .pick_files();
        if let Some(paths) = picked {
            crate::ui::post("picked-files", serde_json::json!(paths).to_string());
        }
    });
}

fn pulse(ui: &mut Ui, text: &str) {
    let p = theme::of(ui);
    let wave = if crate::ui::anim::animations_on() {
        ui.ctx().request_repaint();
        (ui.input(|i| i.time) * std::f64::consts::TAU / 3.0).sin() as f32 * 0.5 + 0.5
    } else {
        0.5
    };
    ui.label(RichText::new(text).color(p.muted.lerp_to_gamma(p.text, wave)));
}

fn card(ui: &mut Ui, hub: &mut Hub, state: &mut State, entry: &HistoryEntry) {
    let p = theme::of(ui);
    let job = hub.jobs.get(&entry.id).cloned();
    let active = is_active(job.as_ref());
    let text = entry
        .post_processed_text
        .as_deref()
        .filter(|t| !t.is_empty())
        .unwrap_or(&entry.transcription_text);
    let has_text = !text.trim().is_empty();

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n::date(entry.timestamp)).font(theme::bold(13.0)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let remove = t("settings.history.delete");
            if widgets::icon_button(ui, Icon::Trash, remove).clicked() {
                delete(hub, state, entry.id);
            }
            if active {
                let waiting = state.cancelling.contains(&entry.id);
                let stop = t("settings.history.cancelTranscription");
                let pressed = ui
                    .add_enabled_ui(!waiting, |ui| widgets::icon_button(ui, Icon::Close, stop))
                    .inner
                    .clicked();
                if pressed {
                    state.cancelling.insert(entry.id);
                    let id = entry.id;
                    hub.run(|app| {
                        commands::history::cancel_history_entry_transcription(app.state(), id);
                        Ok(())
                    });
                }
            } else {
                let again = t("settings.history.retranscribe");
                if widgets::icon_button(ui, Icon::Retry, again).clicked() {
                    let id = entry.id;
                    hub.run(|app| {
                        commands::history::retry_history_entry_transcription(app.state(), id);
                        Ok(())
                    });
                }
            }
            let (star, label, color) = if entry.saved {
                (Icon::StarFilled, "settings.history.unsave", p.accent)
            } else {
                (Icon::Star, "settings.history.save", p.muted)
            };
            if widgets::icon_button_colored(ui, star, t(label), color).clicked() {
                star_entry(hub, state, entry);
            }
            copy_button(ui, state, entry.id, text, has_text && !active);
            if let Some(name) = &entry.source_name {
                let name = RichText::new(name).font(theme::font(12.0)).color(p.muted);
                ui.add(egui::Label::new(name).truncate());
            }
        });
    });
    ui.add_space(2.0);

    match job {
        Some(TranscriptionJobStatus::Queued) => pulse(ui, t("settings.history.waiting")),
        Some(TranscriptionJobStatus::Running { percent }) if percent > 0 => {
            let text = tf(
                "settings.history.transcribingPercent",
                &[("percent", &percent.to_string())],
            );
            pulse(ui, &text);
            widgets::progress(ui, ui.available_width(), Some(percent as f32 / 100.0));
        }
        Some(TranscriptionJobStatus::Running { .. }) => {
            pulse(ui, t("settings.history.transcribing"))
        }
        _ if has_text => words(ui, state, entry.id, text),
        _ => {
            let key = if entry.source_name.is_some() {
                "settings.history.notTranscribed"
            } else {
                "settings.history.transcriptionFailed"
            };
            ui.label(RichText::new(t(key)).italics().color(p.muted));
        }
    }
    ui.add_space(8.0);
    player(ui, hub, state, entry);
    ui.add_space(12.0);
}

fn copy_button(ui: &mut Ui, state: &mut State, id: i64, text: &str, on: bool) {
    let now = ui.input(|i| i.time);
    let done = state.copied.is_some_and(|(i, at)| i == id && now - at < 2.0);
    let (shape, color) = if done {
        ui.ctx().request_repaint_after_secs(0.3);
        (Icon::Check, theme::of(ui).success)
    } else {
        (Icon::Copy, theme::of(ui).muted)
    };
    let label = t("settings.history.copyToClipboard");
    let pressed = ui
        .add_enabled_ui(on, |ui| widgets::icon_button_colored(ui, shape, label, color))
        .inner
        .clicked();
    if pressed {
        ui.ctx().copy_text(text.to_owned());
        state.copied = Some((id, now));
    }
}

/// The text, folded when it is long.
fn words(ui: &mut Ui, state: &mut State, id: i64, text: &str) {
    let p = theme::of(ui);
    let open = state.open.contains(&id);
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        theme::font(14.0),
        p.text,
        ui.available_width(),
    );
    let whole = ui.fonts_mut(|f| f.layout_job(job.clone()));
    let long = whole.rows.len() > LINES_FOLDED;
    let shown = if long && !open {
        job.wrap.max_rows = LINES_FOLDED;
        ui.fonts_mut(|f| f.layout_job(job))
    } else {
        whole
    };
    ui.add(egui::Label::new(shown).selectable(true));
    if long {
        let label = if open {
            t("settings.history.showLess")
        } else {
            t("settings.history.showMore")
        };
        if widgets::link(ui, label).clicked() && !state.open.remove(&id) {
            state.open.insert(id);
        }
    }
}

fn star_entry(hub: &mut Hub, state: &mut State, entry: &HistoryEntry) {
    let id = entry.id;
    if let Some(e) = state.entries.iter_mut().find(|e| e.id == id) {
        e.saved = !e.saved;
    }
    hub.later(move |app| async move {
        let done =
            commands::history::toggle_history_entry_saved(app.clone(), app.state(), id).await;
        if done.is_err() {
            crate::ui::post("history-reload", "null".into());
        }
        done
    });
}

fn delete(hub: &mut Hub, state: &mut State, id: i64) {
    if state.playing.as_ref().is_some_and(|p| p.id == id) {
        // Windows can't delete a file that is still open.
        state.playing = None;
    }
    state.entries.retain(|e| e.id != id);
    hub.later(move |app| async move {
        commands::history::delete_history_entry(app.clone(), app.state(), app.state(), id)
            .await
            .map_err(|error| {
                log::error!("Could not delete a history entry: {error}");
                crate::ui::post("history-reload", "null".into());
                t("settings.history.deleteError").to_owned()
            })
    });
}

fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn player(ui: &mut Ui, hub: &mut Hub, state: &mut State, entry: &HistoryEntry) {
    let p = theme::of(ui);
    let mine = state.playing.as_ref().filter(|x| x.id == entry.id);
    let length = match mine {
        Some(playing) => playing.length,
        None => *state
            .lengths
            .entry(entry.file_name.clone())
            .or_insert_with(|| {
                let manager = Arc::clone(&hub.app.state::<Arc<HistoryManager>>());
                wav_seconds(&manager.get_audio_file_path(&entry.file_name)).unwrap_or(0.0)
            }),
    };
    let at = mine.map_or(0.0, |x| x.player.get_pos().as_secs_f32().min(length));
    let going = mine.is_some_and(|x| !x.player.is_paused());

    ui.horizontal(|ui| {
        let (shape, label) = if going {
            (Icon::Pause, "settings.debug.liveLogs.pause")
        } else {
            (Icon::Play, "settings.debug.liveLogs.resume")
        };
        if widgets::icon_button_colored(ui, shape, t(label), p.primary).clicked() {
            match &state.playing {
                Some(x) if x.id == entry.id && going => x.player.pause(),
                Some(x) if x.id == entry.id => x.player.play(),
                _ => state.play(hub, entry, 0.0),
            }
        }
        let small = |text: String| RichText::new(text).font(theme::font(12.0)).color(p.muted);
        ui.label(small(clock(at)));
        let width = (ui.available_width() - 48.0).max(60.0);
        let (rect, bar) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
        bar.widget_info(|| {
            WidgetInfo::slider(true, f64::from(at), t("common.playbackPosition"))
        });
        let mut track = Rect::from_center_size(rect.center(), vec2(width, 4.0));
        ui.painter()
            .rect_filled(track, CornerRadius::same(2), p.border);
        let mut part = if length > 0.0 { at / length } else { 0.0 };
        let held = bar.dragged() || bar.drag_stopped() || bar.clicked();
        if let (true, Some(pointer)) = (held, bar.interact_pointer_pos()) {
            part = ((pointer.x - rect.left()) / width).clamp(0.0, 1.0);
        }
        let knob = egui::pos2(rect.left() + width * part, rect.center().y);
        track.set_right(knob.x);
        ui.painter()
            .rect_filled(track, CornerRadius::same(2), p.primary);
        let grow = ui
            .ctx()
            .animate_bool(bar.id, bar.hovered() || bar.dragged() || bar.has_focus());
        ui.painter().circle_filled(knob, 4.0 + 2.5 * grow, p.primary);

        let mut to = (bar.drag_stopped() || bar.clicked()).then_some(part * length);
        if bar.has_focus() {
            let step = ui.input(|i| {
                f32::from(i.num_presses(egui::Key::ArrowRight) as u8)
                    - f32::from(i.num_presses(egui::Key::ArrowLeft) as u8)
            });
            if step != 0.0 {
                to = Some((at + step * 5.0).clamp(0.0, length));
            }
        }
        if let Some(to) = to {
            let moved = state
                .playing
                .as_ref()
                .filter(|x| x.id == entry.id)
                .is_some_and(|x| x.player.try_seek(Duration::from_secs_f32(to)).is_ok());
            if !moved {
                state.play(hub, entry, to);
            }
        }
        ui.label(small(clock(length)));
    });
}

/// A recording's length from its header, without decoding it.
fn wav_seconds(path: &Path) -> Option<f32> {
    let reader = hound::WavReader::open(path).ok()?;
    Some(reader.duration() as f32 / reader.spec().sample_rate.max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn clocks_read_like_a_player() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(65.9), "1:05");
        assert_eq!(clock(-3.0), "0:00");
    }
}
