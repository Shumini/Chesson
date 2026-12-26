//! The command that lets the player take their data out of the app (FR-DAT-05).

use std::sync::Arc;

use chesson_backup::Export;
use serde::Deserialize;
use specta::Type;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    backup::{now, path},
    commands::{AppError, run_blocking},
    library::Library,
};

/// What the player can take out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ExportDto {
    /// All games as PGN.
    Games,
    /// A row per game as CSV.
    GameStatistics,
    /// A row per attempt at a puzzle as CSV.
    PuzzleStatistics,
    /// All data as JSON.
    Everything,
}

impl From<ExportDto> for Export {
    fn from(what: ExportDto) -> Self {
        match what {
            ExportDto::Games => Self::Games,
            ExportDto::GameStatistics => Self::GameStatistics,
            ExportDto::PuzzleStatistics => Self::PuzzleStatistics,
            ExportDto::Everything => Self::Everything,
        }
    }
}

/// Writes it to a file that the player chooses. Returns how many games or attempts are in it, or `None` if they chose no
/// file. Without any there is no file.
#[tauri::command]
pub(crate) async fn export_data<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    what: ExportDto,
) -> Result<Option<u32>, AppError> {
    let care = Arc::clone(&library.care);
    let what = Export::from(what);
    let dialog = app.dialog().file();
    run_blocking(move || {
        let ending = what.ending();
        let dialog = dialog
            .add_filter(ending.to_uppercase(), &[ending])
            .set_file_name(what.suggested_name(now())?);
        let Some(file) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let _saving = care.saving();
        Ok(Some(care.file().export(what, &path(file)?, now())?))
    })
    .await?
}
