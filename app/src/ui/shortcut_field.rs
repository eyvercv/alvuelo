//! Key caps that record a new shortcut when pressed.

use super::hub::Hub;
use super::i18n::{t, tf};
use super::{theme, widgets};
use crate::settings::KeyboardImplementation;
use crate::shortcut;
use eframe::egui::{self, Key, RichText, Ui};
use serde_json::Value;

fn base(key: &str) -> &str {
    key.strip_suffix("_left")
        .or_else(|| key.strip_suffix("_right"))
        .unwrap_or(key)
}

/// "ctrl_left+page_up" → ["Ctrl", "Page Up"].
pub fn caps(binding: &str) -> Vec<String> {
    binding
        .split('+')
        .map(|part| base(part.trim()))
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "ctrl" | "control" => "Ctrl".into(),
            "alt" | "option" => "Alt".into(),
            "meta" | "command" | "cmd" | "super" | "win" | "windows" => "Win".into(),
            "pageup" => "Page Up".into(),
            "pagedown" => "Page Down".into(),
            "capslock" => "Caps Lock".into(),
            other => other
                .split([' ', '_'])
                .map(|word| {
                    let mut letters = word.chars();
                    letters
                        .next()
                        .map(|c| c.to_uppercase().chain(letters).collect::<String>())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
                .join(" "),
        })
        .collect()
}

enum Source {
    /// The global hook reports the keys.
    Hook,
    /// The window's own keyboard events do.
    Window { down: Vec<String> },
}

#[derive(Default)]
pub struct ShortcutField {
    recording: Option<(String, Source)>,
    /// What is down now, to draw it.
    held: String,
    /// The fullest combination seen, saved on release.
    seen: String,
}

impl ShortcutField {
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn start(&mut self, hub: &mut Hub, id: &str) {
        self.stop(hub);
        let hook = hub.settings.keyboard_implementation == KeyboardImplementation::AlvueloKeys;
        let wanted = id.to_owned();
        let started = if hook {
            hub.run(|app| shortcut::hook_keys::start_hook_keys_recording(app, wanted))
        } else {
            hub.run(shortcut::suspend_all_bindings)
        };
        if started.is_some() {
            let source = if hook {
                Source::Hook
            } else {
                Source::Window { down: Vec::new() }
            };
            self.recording = Some((id.to_owned(), source));
            self.seen.clear();
        }
    }

    pub fn stop(&mut self, hub: &mut Hub) {
        match self.recording.take() {
            Some((_, Source::Hook)) => {
                hub.run(shortcut::hook_keys::stop_hook_keys_recording);
            }
            Some((_, Source::Window { .. })) => {
                hub.run(shortcut::resume_all_bindings);
            }
            None => {}
        }
        self.held.clear();
    }

    /// Follows the keys while recording; true when a new shortcut was saved.
    pub fn follow(&mut self, ui: &Ui, hub: &mut Hub) -> bool {
        let Some((id, source)) = &mut self.recording else {
            return false;
        };
        let id = id.clone();
        let mut finished = false;
        match source {
            Source::Hook => {
                for (_, value) in hub.events.iter().filter(|e| e.0 == "hook-keys-event") {
                    let text = value
                        .get("hotkey_string")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let down = value.get("is_key_down").and_then(Value::as_bool) == Some(true);
                    let has_key = value.get("key").is_some_and(|k| !k.is_null());
                    let empty = value
                        .get("modifiers")
                        .and_then(Value::as_array)
                        .is_none_or(|m| m.is_empty());
                    if down && !text.is_empty() {
                        self.held = text.to_owned();
                        self.seen = text.to_owned();
                    } else if !down && !self.seen.is_empty() && (has_key || empty) {
                        finished = true;
                        break;
                    }
                }
            }
            Source::Window { down } => {
                let (events, modifiers) = ui.input(|i| (i.events.clone(), i.modifiers));
                for event in events {
                    if let egui::Event::Key { key, pressed, .. } = event {
                        let Some(name) = key_name(key) else { continue };
                        down.retain(|k| *k != name);
                        if pressed {
                            down.push(name);
                        }
                    }
                }
                let mut held: Vec<String> = [
                    (modifiers.ctrl, "ctrl"),
                    (modifiers.alt, "alt"),
                    (modifiers.shift, "shift"),
                ]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, name)| name.to_owned())
                .collect();
                held.extend(down.iter().cloned());
                let before = self.seen.split('+').filter(|s| !s.is_empty()).count();
                if !held.is_empty() && held.len() >= before {
                    self.seen = held.join("+");
                    self.held = self.seen.clone();
                }
                finished = held.is_empty() && !self.seen.is_empty();
            }
        }
        if !finished {
            return false;
        }
        let binding = std::mem::take(&mut self.seen);
        self.stop(hub);
        let error = match shortcut::change_binding(hub.app.clone(), id, binding) {
            Ok(response) if response.success => None,
            Ok(response) => Some(response.error.unwrap_or_default()),
            Err(error) => Some(error),
        };
        hub.reload();
        if let Some(error) = &error {
            hub.fail(tf(
                "settings.general.shortcut.errors.set",
                &[("error", error)],
            ));
        }
        error.is_none()
    }

    /// The control itself: press the caps to record, press elsewhere to stop.
    pub fn show(&mut self, ui: &mut Ui, hub: &mut Hub, id: &str) {
        let Some(binding) = hub.settings.bindings.get(id).cloned() else {
            ui.label(t("settings.general.shortcut.notFound"));
            return;
        };
        let mine = self.recording.as_ref().is_some_and(|(r, _)| r == id);
        if !mine {
            if binding.current_binding != binding.default_binding {
                let name = t(&format!("settings.general.shortcut.bindings.{id}.name"));
                let label = tf("common.resetSetting", &[("setting", name)]);
                if widgets::icon_button(ui, widgets::Icon::Retry, &label).clicked() {
                    let id = id.to_owned();
                    hub.run(|app| shortcut::reset_binding(app, id));
                }
            }
            let response = widgets::key_caps(ui, &caps(&binding.current_binding), 12.5, 0.0)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                self.start(hub, id);
            }
            return;
        }
        let response = if self.held.is_empty() {
            let p = theme::of(ui);
            let pulse = 0.6 + 0.4 * (ui.input(|i| i.time) * 4.0).sin() as f32;
            ui.ctx().request_repaint();
            ui.add(
                egui::Label::new(
                    RichText::new(t("settings.general.shortcut.pressKeys"))
                        .color(p.primary.gamma_multiply(pulse)),
                )
                .sense(egui::Sense::click()),
            )
        } else {
            widgets::key_caps(ui, &caps(&self.held), 12.5, 1.0)
        };
        if !self.follow(ui, hub) && response.clicked_elsewhere() {
            self.stop(hub);
        }
    }
}

/// The shortcut plugin's name for a key.
fn key_name(key: Key) -> Option<String> {
    Some(match key {
        Key::ArrowUp => "up".into(),
        Key::ArrowDown => "down".into(),
        Key::ArrowLeft => "left".into(),
        Key::ArrowRight => "right".into(),
        Key::Escape => "esc".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::Slash => "/".into(),
        Key::Backslash => "\\".into(),
        Key::Semicolon => ";".into(),
        Key::Quote => "'".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        Key::Backtick => "`".into(),
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
        Key::Colon | Key::Pipe | Key::Questionmark | Key::Plus => return None,
        other => other.name().to_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_read_like_a_keyboard() {
        assert_eq!(caps("ctrl_left+shift+space"), ["Ctrl", "Shift", "Space"]);
        assert_eq!(caps("super+page_up"), ["Win", "Page Up"]);
    }
}
