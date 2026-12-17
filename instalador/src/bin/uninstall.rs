#![windows_subsystem = "windows"]

use instalador::{run, tarea, Mode};

fn main() {
    if let Some(folder) = tarea::from_a_copy() {
        let _ = run(Mode::Uninstall, &[], folder);
        tarea::delete_self();
    }
}
