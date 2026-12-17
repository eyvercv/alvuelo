//! The texts in `i18n/*.json`, looked up by dotted key.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

type Table = HashMap<String, &'static str>;

const SOURCES: &[(&str, &str)] = &[
    ("ar", include_str!("../../../i18n/ar.json")),
    ("bg", include_str!("../../../i18n/bg.json")),
    ("ca", include_str!("../../../i18n/ca.json")),
    ("cs", include_str!("../../../i18n/cs.json")),
    ("da", include_str!("../../../i18n/da.json")),
    ("de", include_str!("../../../i18n/de.json")),
    ("en", include_str!("../../../i18n/en.json")),
    ("es", include_str!("../../../i18n/es.json")),
    ("fr", include_str!("../../../i18n/fr.json")),
    ("he", include_str!("../../../i18n/he.json")),
    ("hi", include_str!("../../../i18n/hi.json")),
    ("hu", include_str!("../../../i18n/hu.json")),
    ("hy", include_str!("../../../i18n/hy.json")),
    ("id", include_str!("../../../i18n/id.json")),
    ("it", include_str!("../../../i18n/it.json")),
    ("ja", include_str!("../../../i18n/ja.json")),
    ("ko", include_str!("../../../i18n/ko.json")),
    ("ne", include_str!("../../../i18n/ne.json")),
    ("nl", include_str!("../../../i18n/nl.json")),
    ("pl", include_str!("../../../i18n/pl.json")),
    ("pt", include_str!("../../../i18n/pt.json")),
    ("ru", include_str!("../../../i18n/ru.json")),
    ("sv", include_str!("../../../i18n/sv.json")),
    ("th", include_str!("../../../i18n/th.json")),
    ("tr", include_str!("../../../i18n/tr.json")),
    ("uk", include_str!("../../../i18n/uk.json")),
    ("vi", include_str!("../../../i18n/vi.json")),
    ("zh-TW", include_str!("../../../i18n/zh-TW.json")),
    ("zh", include_str!("../../../i18n/zh.json")),
];

static TABLES: [OnceLock<Table>; SOURCES.len()] = [const { OnceLock::new() }; SOURCES.len()];
static CURRENT: RwLock<usize> = RwLock::new(usize::MAX);

fn flatten(prefix: &str, value: serde_json::Value, out: &mut Table) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(&path, value, out);
            }
        }
        // Leaked once per language: the tables live as long as the app.
        serde_json::Value::String(text) => {
            out.insert(prefix.to_string(), Box::leak(text.into_boxed_str()));
        }
        _ => {}
    }
}

fn table(index: usize) -> &'static Table {
    TABLES[index].get_or_init(|| {
        let mut out = Table::new();
        if let Ok(value) = serde_json::from_str(SOURCES[index].1) {
            flatten("", value, &mut out);
        }
        out
    })
}

fn index_of(code: &str) -> Option<usize> {
    SOURCES
        .iter()
        .position(|(l, _)| l.eq_ignore_ascii_case(code))
}

fn english() -> usize {
    index_of("en").expect("English is always there")
}

/// Uses `code`, its base language, or English.
pub fn set_language(code: &str) {
    let traditional = ["zh-TW", "zh-HK", "zh-Hant"]
        .iter()
        .any(|p| code.starts_with(p));
    let base = code.split(['-', '_']).next().unwrap_or(code);
    let index = index_of(code)
        .or_else(|| index_of(if traditional { "zh-TW" } else { base }))
        .unwrap_or_else(english);
    *CURRENT.write().unwrap() = index;
}

pub fn language() -> &'static str {
    let index = *CURRENT.read().unwrap();
    SOURCES.get(index).map_or("en", |(code, _)| code)
}

pub fn languages() -> impl Iterator<Item = &'static str> {
    SOURCES.iter().map(|(code, _)| *code)
}

pub fn is_rtl() -> bool {
    matches!(language(), "ar" | "he")
}

pub fn find(key: &str) -> Option<&'static str> {
    let index = *CURRENT.read().unwrap();
    let index = if index < SOURCES.len() { index } else { english() };
    table(index)
        .get(key)
        .or_else(|| table(english()).get(key))
        .copied()
}

/// The text for `key`, in the app's language or in English.
pub fn t(key: &str) -> &'static str {
    find(key).unwrap_or_else(|| {
        log::error!("Missing text: {key}");
        ""
    })
}

/// [`t`] with each `{{name}}` filled in.
pub fn tf(key: &str, values: &[(&str, &str)]) -> String {
    let mut text = t(key).to_string();
    for (name, value) in values {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
    }
    text
}

/// [`tf`] for a key with `_one` and `_other` forms.
pub fn tn(key: &str, count: usize, values: &[(&str, &str)]) -> String {
    let number = count.to_string();
    let mut all = vec![("count", number.as_str())];
    all.extend_from_slice(values);
    tf(
        &format!("{key}_{}", if count == 1 { "one" } else { "other" }),
        &all,
    )
}

/// Splits `a <0>b</0> <keys/>` into text runs with the tag that wraps each.
/// A self-closing tag gives an empty run.
pub fn pieces(text: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    let mut tag: Option<String> = None;
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>').map(|i| i + open) else {
            break;
        };
        if open > 0 {
            out.push((tag.clone(), rest[..open].to_string()));
        }
        let name = &rest[open + 1..close];
        if let Some(single) = name.strip_suffix('/') {
            out.push((Some(single.trim().to_string()), String::new()));
        } else if name.starts_with('/') {
            tag = None;
        } else {
            tag = Some(name.to_string());
        }
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        out.push((tag, rest.to_string()));
    }
    out
}

/// A moment as Windows writes it in the app's language: long date and time.
pub fn date(timestamp: i64) -> String {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::Globalization::{
        GetDateFormatEx, GetTimeFormatEx, DATE_LONGDATE, TIME_NOSECONDS,
    };
    let Some(at) = Local.timestamp_opt(timestamp, 0).single() else {
        return String::new();
    };
    let time = SYSTEMTIME {
        wYear: at.year() as u16,
        wMonth: at.month() as u16,
        wDayOfWeek: at.weekday().num_days_from_sunday() as u16,
        wDay: at.day() as u16,
        wHour: at.hour() as u16,
        wMinute: at.minute() as u16,
        wSecond: at.second() as u16,
        wMilliseconds: 0,
    };
    let locale = HSTRING::from(language());
    let (mut day, mut hour) = ([0u16; 128], [0u16; 64]);
    // SAFETY: both calls write at most the length of the buffer they get.
    let (days, hours) = unsafe {
        (
            GetDateFormatEx(
                &locale,
                DATE_LONGDATE,
                Some(&time),
                PCWSTR::null(),
                Some(&mut day),
                PCWSTR::null(),
            ),
            GetTimeFormatEx(
                &locale,
                TIME_NOSECONDS,
                Some(&time),
                PCWSTR::null(),
                Some(&mut hour),
            ),
        )
    };
    let text = |buffer: &[u16], len: i32| {
        String::from_utf16_lossy(&buffer[..(len.max(1) - 1) as usize])
    };
    format!("{}, {}", text(&day, days), text(&hour, hours))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_parses() {
        for index in 0..SOURCES.len() {
            assert!(table(index).len() > 500, "{}", SOURCES[index].0);
        }
    }

    #[test]
    fn dates_are_written_out() {
        assert!(date(1_766_000_000).contains("2025"));
    }

    #[test]
    fn splits_tags() {
        assert_eq!(
            pieces("a <0>b</0><keys/>"),
            vec![
                (None, "a ".into()),
                (Some("0".into()), "b".into()),
                (Some("keys".into()), String::new()),
            ]
        );
    }

    /// Every literal key in the interface has an English text.
    #[test]
    fn literal_keys_exist() {
        let call = regex::Regex::new(r#"\bt[f]?\(\s*"([A-Za-z0-9_.-]+)""#).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut folders = vec![root];
        let mut missing = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let source = std::fs::read_to_string(&path).unwrap();
                    for found in call.captures_iter(&source) {
                        if !table(english()).contains_key(&found[1]) {
                            missing.push(found[1].to_string());
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}
