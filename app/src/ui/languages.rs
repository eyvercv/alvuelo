//! Language names in every interface language, the search over them, and the
//! menus that pick them.

use super::{i18n, theme, widgets};
use eframe::egui::{self, pos2, vec2, Align2, Rect, RichText, Ui};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Data {
    order: Vec<String>,
    native: Vec<String>,
    names: HashMap<String, Vec<String>>,
    list: HashMap<String, [String; 3]>,
}

static DATA: LazyLock<Data> =
    LazyLock::new(|| serde_json::from_str(include_str!("idiomas.json")).expect("idiomas.json"));

const ALIASES: &[(&str, &[&str])] = &[
    (
        "zh",
        &[
            "chinese", "mandarin", "putonghua", "guoyu", "普通话", "國語", "汉语", "華語", "中文",
        ],
    ),
    ("yue", &["cantonese", "广东话", "廣東話", "粤语", "粵語"]),
    ("fa", &["farsi"]),
    ("fil", &["tagalog", "pilipino"]),
    ("nb", &["norwegian", "bokmål", "bokmal"]),
    ("ms", &["malaysian", "melayu"]),
    ("id", &["indonesian", "bahasa"]),
    ("he", &["ivrit"]),
    ("hi", &["hindustani"]),
    ("ja", &["nihongo"]),
    ("ko", &["hangul", "hangugeo"]),
];

pub fn all_codes() -> Vec<&'static str> {
    DATA.order.iter().map(String::as_str).collect()
}

fn position(code: &str) -> Option<usize> {
    let code = crate::catalog::language_identity(code);
    DATA.order.iter().position(|c| *c == code)
}

pub fn native(code: &str) -> String {
    position(code).map_or_else(|| code.to_owned(), |i| DATA.native[i].clone())
}

fn name_in(ui: &str, code: &str) -> String {
    position(code)
        .and_then(|i| DATA.names.get(ui)?.get(i).cloned())
        .unwrap_or_else(|| code.to_owned())
}

/// The language's name in the app's language.
pub fn name(code: &str) -> String {
    name_in(i18n::language(), code)
}

/// "Spanish, French and English", the way the app's language writes it.
pub fn join(codes: &[String]) -> String {
    let names: Vec<String> = codes.iter().map(|c| name(c)).collect();
    let [two, middle, last] = DATA
        .list
        .get(i18n::language())
        .or_else(|| DATA.list.get("en"))
        .expect("English list rules");
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a}{two}{b}"),
        [start @ .., end] => format!("{}{last}{end}", start.join(middle)),
    }
}

/// Languages that match `query`: names that start with it come first.
pub fn search(query: &str) -> Vec<&'static str> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return DATA.order.iter().map(String::as_str).collect();
    }
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for code in &DATA.order {
        let mut words = vec![
            native(code).to_lowercase(),
            name(code).to_lowercase(),
            name_in("en", code).to_lowercase(),
            code.clone(),
        ];
        if let Some((_, aliases)) = ALIASES.iter().find(|(c, _)| c == code) {
            words.extend(aliases.iter().map(|a| a.to_string()));
        }
        if words.iter().any(|w| w.starts_with(&query)) {
            starts.push(code.as_str());
        } else if words.iter().any(|w| w.contains(&query)) {
            contains.push(code.as_str());
        }
    }
    starts.append(&mut contains);
    starts
}

/// A searchable list of languages with a tick on the chosen ones. Returns the
/// one pressed. Enter takes the first result.
pub fn list(
    ui: &mut Ui,
    query: &mut String,
    codes: &[&str],
    chosen: &dyn Fn(&str) -> bool,
    height: f32,
) -> Option<String> {
    let p = theme::of(ui);
    let width = ui.available_width();
    let field = widgets::search_field(ui, query, i18n::t("languagePicker.search"), width);
    // The menu just opened: typing should search at once.
    let seen = ui.scope_id().with("seen");
    let frame = ui.ctx().cumulative_frame_nr();
    let before = ui.data(|d| d.get_temp::<u64>(seen));
    if before.is_none_or(|b| b + 2 < frame) {
        field.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(seen, frame));
    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let matches: Vec<&str>;
    // Without a search, keep the caller's order.
    let shown: &[&str] = if query.trim().is_empty() {
        codes
    } else {
        matches = search(query)
            .into_iter()
            .filter(|c| codes.contains(c))
            .collect();
        &matches
    };
    if enter {
        if let Some(first) = shown.first() {
            return Some(first.to_string());
        }
    }
    ui.add_space(4.0);
    if shown.is_empty() {
        ui.label(RichText::new(i18n::t("common.noOptionsFound")).color(p.muted));
        return None;
    }
    let mut pressed = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .max_height(height)
        .auto_shrink([false, true])
        .show_rows(ui, 32.0, shown.len(), |ui, range| {
            for code in &shown[range] {
                if option(ui, &native(code), &name(code), chosen(code)).clicked() {
                    pressed = Some(code.to_string());
                }
            }
        });
    pressed
}

/// A menu line: main text, a quieter one beside it, and a tick.
pub fn option(ui: &mut Ui, main: &str, beside: &str, on: bool) -> egui::Response {
    let p = theme::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 32.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, main)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 8.0, p.alt);
    }
    let painter = ui
        .painter()
        .with_clip_rect(rect.with_max_x(rect.right() - 26.0).intersect(ui.clip_rect()));
    let text = painter.text(
        rect.left_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        main,
        theme::bold(13.5),
        if on { p.primary } else { p.text },
    );
    if beside != main {
        painter.text(
            pos2(text.right() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            beside,
            theme::font(12.5),
            p.muted,
        );
    }
    if on {
        widgets::icon(
            ui.painter(),
            Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), vec2(14.0, 14.0)),
            widgets::Icon::Check,
            p.primary,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_interface_language_names_every_language() {
        for code in i18n::languages() {
            assert_eq!(DATA.names[code].len(), DATA.order.len(), "{code}");
            assert!(DATA.list.contains_key(code), "{code}");
        }
        for code in &DATA.order {
            assert!(crate::catalog::offers_language(code), "{code}");
        }
    }

    #[test]
    fn search_puts_prefixes_first_and_knows_aliases() {
        assert_eq!(search("farsi"), ["fa"]);
        assert_eq!(search("span").first(), Some(&"es"));
        assert_eq!(search("español").first(), Some(&"es"));
        assert_eq!(search("mandarin").first(), Some(&"zh"));
        assert!(search("zzzz").is_empty());
    }
}
