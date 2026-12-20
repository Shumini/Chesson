//! Build script: Tauri's code generation, with the app's own commands declared in an app manifest.
//!
//! Declaring the commands makes Tauri check them against the capabilities in `capabilities/`: a
//! window may call only the commands its capabilities grant (NFR-SEC-01). Without a manifest,
//! Tauri lets every local window call every app command.

include!("src/command_names.rs");

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMAND_NAMES);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
    {
        // As `tauri_build::build()` does: print the whole error chain, which Cargo shows when a
        // build script fails.
        println!("{error:#}");
        std::process::exit(1);
    }
}
