//! The commands that move the library to another folder (FR-DAT-09). Like a backup, a folder is never named by the page: the
//! system's dialog hands it to Rust.

use std::{path::Path, sync::Arc};

use chesson_backup::{BackupError, Moved};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Runtime, State};
#[cfg(desktop)]
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_dialog::FilePath;

use crate::{
    backup::{Care, StartDto},
    commands::{AppError, run_blocking},
    library::{Library, capitalized},
};

/// A folder that the library can be moved to now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OfferedFolderDto {
    id: u32,
    path: String,
    /// It looks like one that a cloud service copies to other computers.
    is_synced: bool,
}

impl From<Result<Moved, BackupError>> for StartDto {
    fn from(moved: Result<Moved, BackupError>) -> Self {
        match moved {
            Ok(Moved { left }) => Self::Moved {
                left: left.map(|file| file.display().to_string()),
            },
            Err(e) => Self::NotMoved {
                reason: capitalized(&e.to_string()),
            },
        }
    }
}

impl Care {
    /// Lets the player look at what a move to this folder means.
    fn offer_folder(&self, folder: &Path) -> Result<OfferedFolderDto, AppError> {
        let folder = self.file().look_at_folder(folder)?;
        let (path, is_synced) = (folder.path.display().to_string(), folder.is_synced);
        Ok(OfferedFolderDto {
            id: self.folders.offer(folder.path),
            path,
            is_synced,
        })
    }

    /// Prepares the restart. Only for the folder that the player has looked at last.
    fn move_to(&self, id: u32) -> Result<(), AppError> {
        let folder = self.folders.get(id).ok_or_else(|| {
            AppError::InvalidInput("Choose the folder for your library again.".to_owned())
        })?;
        let _saving = self.saving();
        Ok(self.file().prepare_move(&folder)?)
    }
}

/// Lets the player choose a folder on a computer. Phones keep the library where it is.
#[cfg_attr(
    mobile,
    allow(unused_variables, reason = "there is no dialog for folders")
)]
fn choose<R: Runtime>(app: &AppHandle<R>) -> Option<FilePath> {
    #[cfg(desktop)]
    return app.dialog().file().blocking_pick_folder();
    #[cfg(mobile)]
    None
}

/// Lets the player choose a folder for the library, and look at it. `None` if they chose none.
#[tauri::command]
pub(crate) async fn choose_library_folder<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
) -> Result<Option<OfferedFolderDto>, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || {
        let folder = choose(&app).map(crate::backup::path).transpose()?;
        folder.map(|folder| care.offer_folder(&folder)).transpose()
    })
    .await?
}

/// Offers the folder that the library was in at first.
#[tauri::command]
pub(crate) async fn first_library_folder(
    library: State<'_, Library>,
) -> Result<OfferedFolderDto, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || care.offer_folder(care.file().first_folder())).await?
}

/// Has the next start move the library to the folder that the player looks at, and starts the app again.
#[tauri::command]
pub(crate) async fn move_library<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    id: u32,
) -> Result<(), AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || care.move_to(id)).await??;
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use chesson_identity::NAME;
    use std::path::PathBuf;

    use chesson_backup::FILE_NAME;
    use tauri::{Manager, async_runtime::block_on};
    use tempfile::tempdir;

    use super::*;
    use crate::{
        backup::{
            LibraryProblemKindDto, check_library, library_state,
            tests::{care, end, insert, start},
        },
        library::data_file,
    };

    // Verifies: FR-DAT-09
    #[test]
    fn the_next_start_moves_the_library_to_the_folder_that_the_player_saw() {
        let folder = tempdir().unwrap();
        let other = tempdir().unwrap();
        let app = start(folder.path());
        insert(&app, "1. e4 *");
        assert!(!block_on(data_file(app.state())).unwrap().is_moved);
        // It is there already.
        assert!(block_on(first_library_folder(app.state())).is_err());
        let offered = care(&app).offer_folder(other.path()).unwrap();
        assert_eq!(offered.path, other.path().to_string_lossy());
        assert!(care(&app).move_to(offered.id + 1).is_err());
        care(&app).move_to(offered.id).unwrap();
        let folder = end(app, &folder);

        let app = start(folder.path());
        // This waits until the library is there.
        let moved = block_on(check_library(app.state())).unwrap();
        assert_eq!(moved.start, StartDto::Moved { left: None });
        assert!(moved.problem.is_none());
        let file = block_on(data_file(app.state())).unwrap();
        assert!(file.is_moved);
        assert_eq!(file.path, other.path().join(FILE_NAME).to_string_lossy());
        assert_eq!(care(&app).file().games().unwrap(), 1);
        let home = block_on(first_library_folder(app.state())).unwrap();
        assert_eq!(home.path, folder.path().to_string_lossy());
    }

    // Verifies: FR-DAT-09, NFR-REL-08
    #[test]
    fn the_player_hears_where_a_moved_library_should_be() {
        let folder = tempdir().unwrap();
        let gone = tempdir().unwrap().path().display().to_string();
        std::fs::write(folder.path().join("library-folder"), &gone).unwrap();
        let app = start(folder.path());
        let problem = block_on(library_state(app.state())).unwrap().problem;
        let problem = problem.unwrap();
        assert_eq!(problem.kind, LibraryProblemKindDto::Missing);
        assert_eq!(problem.moved_to, Some(gone));
    }

    #[test]
    fn the_player_hears_what_became_of_the_move() {
        let left = Some(PathBuf::from("library.sqlite"));
        assert_eq!(
            StartDto::from(Ok(Moved { left })),
            StartDto::Moved {
                left: Some("library.sqlite".to_owned())
            }
        );
        assert_eq!(
            StartDto::from(Err::<Moved, _>(BackupError::OpenTwice)),
            StartDto::NotMoved {
                reason: format!("{NAME} is open twice. Close the other one and try again.")
            }
        );
    }
}
