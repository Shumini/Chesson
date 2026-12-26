//! Deletes everything that the app keeps on this computer (FR-DAT-06): the token at once, and the files when the app
//! starts again, because files in use can't be deleted (ADR 0033).

use std::{path::PathBuf, sync::Mutex};

use chesson_backup::{BackupError, Erased, LibraryFile};
use chesson_online::LichessToken;
use serde::Serialize;
use specta::Type;
use tauri::{
    AppHandle, Manager, Runtime, State,
    plugin::{Builder, TauriPlugin},
};

use crate::{
    backup::{StartDto, now},
    commands::{AppError, run_blocking},
    library::{Library, capitalized},
    watch::lock,
};

/// What became of deleting everything, until the page can tell the player.
pub(crate) struct Erasure(Mutex<Option<StartDto>>);

impl Erasure {
    pub(crate) fn take(&self) -> Option<StartDto> {
        lock(&self.0).take()
    }
}

/// Deletes the files, if the player asked for that before this start. A plugin, because Tauri runs those before it opens
/// the window: its web view has files of its own.
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("erase")
        .setup(|app, _| {
            let file =
                LibraryFile::new(&app.path().app_local_data_dir()?, env!("CARGO_PKG_VERSION"));
            let erased = file.erase_if_asked(&folders(app), now());
            app.manage(Erasure(Mutex::new(erased.map(Into::into))));
            Ok(())
        })
        .build()
}

/// Where the app, its web view and the system keep files for this app, besides the folder of the library.
fn folders<R: Runtime>(app: &AppHandle<R>) -> Vec<PathBuf> {
    let paths = app.path();
    let mut folders = vec![
        paths.app_data_dir(),
        paths.app_config_dir(),
        paths.app_cache_dir(),
        paths.app_log_dir(),
    ];
    if cfg!(target_os = "macos") {
        for kind in ["WebKit", "HTTPStorages"] {
            let library = paths.home_dir().map(|home| home.join("Library"));
            folders.push(library.map(|library| library.join(kind).join(&app.config().identifier)));
        }
    }
    folders.into_iter().flatten().collect()
}

impl From<Result<Erased, BackupError>> for StartDto {
    fn from(erased: Result<Erased, BackupError>) -> Self {
        match erased {
            Ok(Erased { left }) => Self::Erased {
                left: left.iter().map(|path| path.display().to_string()).collect(),
            },
            Err(e) => Self::NotErased {
                reason: capitalized(&e.to_string()),
            },
        }
    }
}

/// How far deleting everything got before the app starts again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum EraseDto {
    /// The app starts again now, and deletes everything.
    Restarting,
    /// Nothing is deleted yet, because the system doesn't let the app delete the Lichess token.
    TokenStays { reason: String },
}

/// Deletes the token, and has the next start delete everything else.
fn prepare(library: &Library, keep_backups: bool, leave_token: bool) -> Result<EraseDto, AppError> {
    // The app ends after this, so a file that is being saved has to be complete.
    let _saving = library.care.saving();
    // First, because then hardly anything can go wrong once the token is gone.
    let prepared = library.care.file().prepare_erase(keep_backups)?;
    // The keychain is asked in any case, so that no token is forgotten there.
    if let Err(e) = library.accounts.token.remove() {
        // A computer without a keychain is no problem if there never was a token. A library that can't be read doesn't say.
        let had_none = matches!(
            library.store.with(|store| LichessToken::is_noted(store)),
            Ok(false)
        );
        tracing::warn!("the Lichess token was not deleted: {e}");
        if !had_none && !leave_token {
            return Ok(EraseDto::TokenStays {
                reason: capitalized(&e.to_string()),
            });
        }
    }
    prepared.confirm()?;
    Ok(EraseDto::Restarting)
}

/// Deletes everything that the app keeps on this computer, and starts it again. The page has the player confirm it first.
/// `leave_token` goes on if the token can't be deleted.
#[tauri::command]
pub(crate) async fn erase_everything<R: Runtime>(
    app: AppHandle<R>,
    keep_backups: bool,
    leave_token: bool,
) -> Result<EraseDto, AppError> {
    let handle = app.clone();
    let erased = run_blocking(move || {
        let library: State<'_, Library> = handle.state();
        prepare(&library, keep_backups, leave_token)
    })
    .await??;
    if erased == EraseDto::Restarting {
        app.request_restart();
    }
    Ok(erased)
}

#[cfg(test)]
mod tests {
    use chesson_identity::NAME;
    use chesson_net::Client;
    use chesson_secrets::Keychain;
    use tempfile::TempDir;

    use super::*;

    /// A library of a player who gave a token, or didn't.
    fn library(has_token: bool) -> (TempDir, Library, Keychain) {
        let folder = tempfile::tempdir().unwrap();
        let keychain = Keychain::in_memory();
        let library = Library::for_test(folder.path(), Client::new(), keychain.clone());
        if has_token {
            keychain.set("lichess-token", "lip_secret").unwrap();
            library
                .store
                .with(|store| LichessToken::note(store, true))
                .unwrap();
        }
        (folder, library, keychain)
    }

    fn is_prepared(folder: &TempDir) -> bool {
        folder.path().join("erase").exists()
    }

    // Verifies: FR-DAT-06
    #[test]
    fn the_token_is_deleted_before_everything_else() {
        let (folder, library, keychain) = library(true);
        assert_eq!(
            prepare(&library, false, false).unwrap(),
            EraseDto::Restarting
        );
        assert_eq!(keychain.get("lichess-token"), Ok(None));
        assert!(is_prepared(&folder));
    }

    // Verifies: FR-DAT-06
    #[test]
    fn the_player_decides_what_happens_if_the_token_stays() {
        let (folder, library, keychain) = library(true);
        keychain.set_broken(true);
        let stays = prepare(&library, false, false).unwrap();
        assert!(matches!(stays, EraseDto::TokenStays { .. }), "{stays:?}");
        assert!(!is_prepared(&folder));
        assert_eq!(
            prepare(&library, false, true).unwrap(),
            EraseDto::Restarting
        );
        assert!(is_prepared(&folder));
    }

    #[test]
    fn a_computer_without_a_keychain_is_no_problem_without_a_token() {
        let (folder, library, keychain) = library(false);
        keychain.set_broken(true);
        assert_eq!(
            prepare(&library, true, false).unwrap(),
            EraseDto::Restarting
        );
        assert!(is_prepared(&folder));
    }

    #[test]
    fn the_player_hears_what_is_left() {
        let left = vec![PathBuf::from("logs")];
        assert_eq!(
            StartDto::from(Ok(Erased { left })),
            StartDto::Erased {
                left: vec!["logs".to_owned()]
            }
        );
        assert_eq!(
            StartDto::from(Err::<Erased, _>(BackupError::OpenTwice)),
            StartDto::NotErased {
                reason: format!("{NAME} is open twice. Close the other one and try again.")
            }
        );
    }
}
