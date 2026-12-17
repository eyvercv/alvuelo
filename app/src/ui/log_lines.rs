//! The last log lines, for the live viewer in the debug panel.

use std::collections::VecDeque;
use std::sync::Mutex;

const KEPT: usize = 500;

static LINES: Mutex<VecDeque<(log::Level, String)>> = Mutex::new(VecDeque::new());

pub fn push(record: &log::Record) {
    let Ok(mut lines) = LINES.lock() else { return };
    if lines.len() == KEPT {
        lines.pop_front();
    }
    lines.push_back((record.level(), record.args().to_string()));
}

pub fn snapshot() -> Vec<(log::Level, String)> {
    LINES
        .lock()
        .map(|lines| lines.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn clear() {
    if let Ok(mut lines) = LINES.lock() {
        lines.clear();
    }
}
