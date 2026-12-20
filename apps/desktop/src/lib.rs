//! Tauri shell. Commands here are thin adapters: they validate input, call a
//! core crate, and map results into the DTOs the UI receives. No chess logic
//! lives in this crate.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod commands;

use tauri_specta::{Builder, collect_commands};

/// Command registry shared by the app and the bindings exporter.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::app_info,
        commands::legal_moves,
        commands::play_move,
        commands::preview_pgn,
    ])
}

/// Start the desktop (or mobile) app.
///
/// # Panics
/// Panics if Tauri cannot create the main window, which leaves nothing to recover.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();
    #[allow(clippy::expect_used)]
    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Chesson");
}

#[cfg(test)]
mod tests {
    /// Regenerates the TypeScript bindings. CI fails if the committed file is stale.
    #[test]
    fn export_typescript_bindings() {
        super::specta_builder()
            .export(
                specta_typescript::Typescript::default()
                    .header("// @ts-nocheck\n/* eslint-disable */"),
                concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/lib/bindings.ts"),
            )
            .unwrap();
    }
}
