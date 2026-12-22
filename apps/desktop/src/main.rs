//! Chesson desktop executable. All behaviour lives in `chesson_desktop_lib`.

// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    chesson_desktop_lib::run();
}
