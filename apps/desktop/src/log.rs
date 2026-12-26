//! The app's log, in the system's folder for logs (NFR-PRIV-04).

use chesson_identity::NAME;
use tauri::{
    AppHandle, Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};
use tracing::info;

/// Starts the log. A plugin, so that it is there for the ones after it.
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("log-file")
        .setup(|app, _| {
            start(app);
            Ok(())
        })
        .build()
}

/// Begins with what the app runs on. Without a log the app works as well.
fn start<R: Runtime>(app: &AppHandle<R>) {
    let folder = app.path().app_log_dir();
    let started = folder
        .map_err(|e| e.to_string())
        .and_then(|folder| chesson_logs::start(&folder).map_err(|e| e.to_string()));
    match started {
        Ok(()) => info!(
            version = env!("CARGO_PKG_VERSION"),
            system = std::env::consts::OS,
            processor = std::env::consts::ARCH,
            "the app starts"
        ),
        Err(e) => eprintln!("{NAME} runs without a log: {e}"),
    }
}
