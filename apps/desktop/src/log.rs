//! The app's log, in the system's folder for logs (NFR-PRIV-04).

use chesson_identity::NAME;
use tauri::{App, Manager, Runtime};
use tracing::info;

/// Begins with what the app runs on. Without a log the app works as well.
pub(crate) fn start<R: Runtime>(app: &App<R>) {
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
