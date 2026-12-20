//! Build script: generates the Tauri context (config, capabilities, icons) for the app.

// App commands are not declared in an app manifest yet, so Tauri allows them in every window.
// Per-window grants: https://github.com/Shumini/Chesson/issues/23
fn main() {
    tauri_build::build();
}
