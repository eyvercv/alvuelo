#![windows_subsystem = "windows"]

use instalador::{run, tarea, Mode};

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));

fn main() {
    let update = std::env::args().any(|a| a == "--update");
    let mode = if update { Mode::Update } else { Mode::Install };
    let _ = run(mode, PAYLOAD, tarea::folder());
}
