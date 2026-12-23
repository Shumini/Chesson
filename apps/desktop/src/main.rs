//! Chesson desktop executable. All behaviour lives in `chesson_desktop_lib`.

// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    // The app starts itself a second time to look after the engine (ADR 0021).
    if let Some(code) = chesson_desktop_lib::guard_if_asked() {
        return code;
    }
    chesson_desktop_lib::run();
    ExitCode::SUCCESS
}
