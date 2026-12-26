//! The commands that keep the player's data safe: backups, restoring one (FR-DAT-03, FR-DAT-04), and the way out when the
//! library can't be read (NFR-REL-08).
//!
//! The page never names a file. It gets the names of the backups that the app made, and for any other the system's file
//! dialog hands the path to Rust.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock},
    thread,
    time::Duration,
};

use chesson_backup::{Backup, BackupError, Contents, Kind, LibraryFile, Start, look_into};
use chesson_jobs::{Jobs, Work};
use chesson_store::StoreError;
use chesson_updates::Updates;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use time::OffsetDateTime;

use crate::{
    commands::{AppError, run_blocking},
    library::{Library, capitalized},
    store::SharedStore,
    watch::lock,
};

/// How often the app looks whether it is time for the backup of the day.
const LOOK_EVERY: Duration = Duration::from_hours(1);

/// What the player looks at before they agree to it, with a number of its own.
pub(crate) struct Offer<T>(Mutex<(u32, Option<T>)>);

impl<T> Default for Offer<T> {
    fn default() -> Self {
        Self(Mutex::new((0, None)))
    }
}

impl<T: Clone> Offer<T> {
    /// Replaces the last one.
    pub(crate) fn offer(&self, offered: T) -> u32 {
        let mut last = lock(&self.0);
        *last = (last.0 + 1, Some(offered));
        last.0
    }

    /// The last one, if that is its number.
    pub(crate) fn get(&self, id: u32) -> Option<T> {
        let last = lock(&self.0);
        last.1.clone().filter(|_| last.0 == id)
    }
}

/// Looks after the library's file.
pub(crate) struct Care {
    store: SharedStore,
    jobs: Jobs<Work>,
    /// What happened to the library when the app started. Not known until it is where it belongs.
    started: OnceLock<StartDto>,
    /// Whether the whole library was read.
    is_checked: Mutex<bool>,
    /// The backup that the player looks at.
    backups: Offer<PathBuf>,
    /// The folder for the library that they look at.
    pub(crate) folders: Offer<PathBuf>,
    /// Held while a file is written that the player chose, and while the end of the app is prepared.
    saving: Mutex<()>,
    /// Why the last backup of a day could not be made.
    trouble: Mutex<Option<String>>,
}

impl Care {
    /// Moves the library, or puts the one in place that was prepared, if the player asked for that before this start.
    /// Nothing may have opened one before. `erased` tells what became of deleting everything. After an update there are
    /// `updates`, and the library is backed up (UF-15).
    pub(crate) fn start(&self, erased: Option<StartDto>, updates: Option<&Updates>) {
        let moved = self.file().move_if_asked().map(StartDto::from);
        let started = Self::replace(self.file());
        if let Some(updates) = updates {
            // Without it, the library is still copied before its format changes.
            if let Err(e) = self.file().back_up_before_update(now()) {
                tracing::warn!("the library was not backed up after the update: {e}");
            }
            if let Err(e) = updates.use_library() {
                tracing::warn!("the update can't be noted: {e}");
            }
        }
        // Only one of them was asked for, because the last choice of the player counts.
        let _ = self.started.set(erased.or(moved).unwrap_or(started));
    }

    fn replace(file: &LibraryFile) -> StartDto {
        match file.start(now()) {
            Ok(Start::Same) => StartDto::Same,
            Ok(Start::Replaced) => StartDto::Replaced,
            Ok(Start::InUse) => StartDto::InUse,
            Err(e) => {
                tracing::warn!("another library could not take the place of this one: {e}");
                StartDto::Failed {
                    reason: capitalized(&e.to_string()),
                }
            }
        }
    }

    pub(crate) fn new(store: SharedStore, jobs: Jobs<Work>) -> Self {
        Self {
            store,
            jobs,
            started: OnceLock::new(),
            is_checked: Mutex::default(),
            backups: Offer::default(),
            folders: Offer::default(),
            saving: Mutex::default(),
            trouble: Mutex::default(),
        }
    }

    /// Whether the app has started again by itself.
    #[cfg(desktop)]
    pub(crate) fn has_restarted(&self) -> bool {
        self.started.get() != Some(&StartDto::Same)
    }

    pub(crate) fn file(&self) -> &LibraryFile {
        self.store.file()
    }

    /// Waits until no file of the player is being written.
    pub(crate) fn saving(&self) -> MutexGuard<'_, ()> {
        lock(&self.saving)
    }

    fn state(&self) -> LibraryStateDto {
        let Some(start) = self.started.get() else {
            return LibraryStateDto {
                start: StartDto::Preparing,
                problem: None,
            };
        };
        let problem = self
            .store
            .with(|_| Ok(()))
            .err()
            .map(|e| LibraryProblemDto {
                kind: match e {
                    StoreError::Damaged | StoreError::NotAProfile => LibraryProblemKindDto::Damaged,
                    StoreError::Missing => LibraryProblemKindDto::Missing,
                    StoreError::TooNew { .. } => LibraryProblemKindDto::TooNew,
                    _ => LibraryProblemKindDto::Other,
                },
                reason: capitalized(&e.to_string()),
                moved_to: self
                    .file()
                    .is_moved()
                    .then(|| self.file().folder().display().to_string()),
                latest: self.file().backups().into_iter().next().map(Into::into),
            });
        LibraryStateDto {
            start: start.clone(),
            problem,
        }
    }

    /// Reads the whole library once, whoever asks first. The others wait. One that can't be opened yet is read later.
    fn check(&self) {
        let mut is_checked = lock(&self.is_checked);
        if *is_checked {
            return;
        }
        // Opening it makes the library of a new player, and tells what is wrong with one that can't be opened.
        let checked = self
            .store
            .with(|_| Ok(()))
            .and_then(|()| self.file().check());
        match checked {
            Ok(()) => *is_checked = true,
            Err(e) => tracing::warn!("the library was checked: {e}"),
        }
        if self.file().is_damaged() {
            *is_checked = true;
            // Nothing more is written to it.
            self.jobs.give_up();
        }
    }

    fn back_up_daily(&self) {
        let trouble = match self.file().back_up_daily(now()) {
            // What is wrong with the library itself has a screen of its own.
            Ok(_) | Err(BackupError::Store(StoreError::Damaged | StoreError::Missing)) => None,
            Err(e) => {
                tracing::warn!("the library was not backed up: {e}");
                Some(capitalized(&e.to_string()))
            }
        };
        *lock(&self.trouble) = trouble;
    }

    /// Lets the player look at a backup before they restore it.
    fn offer(&self, backup: PathBuf) -> Result<OfferedBackupDto, AppError> {
        let contents = look_into(&backup)?;
        Ok(OfferedBackupDto {
            id: self.backups.offer(backup),
            contents: contents.into(),
            // Not known if the library can't be read.
            games_now: self.file().games().ok(),
        })
    }

    /// Prepares the restart. Only for the backup that the player has looked at last.
    fn restore(&self, id: u32) -> Result<(), AppError> {
        let backup = self.backups.get(id).ok_or(BackupError::Gone)?;
        let _saving = self.saving();
        Ok(self.file().prepare_restore(&backup, now())?)
    }
}

/// Checks the library and backs it up every day, for as long as the app runs.
pub(crate) fn take_care(care: Arc<Care>) {
    thread::spawn(move || {
        care.check();
        loop {
            care.back_up_daily();
            thread::sleep(LOOK_EVERY);
        }
    });
}

/// In milliseconds of Unix time.
pub(crate) fn now() -> i64 {
    let now = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    now.try_into().unwrap_or(i64::MAX)
}

impl From<BackupError> for AppError {
    fn from(e: BackupError) -> Self {
        tracing::warn!("backup: {e}");
        let message = capitalized(&e.to_string());
        match e {
            BackupError::Store(_) | BackupError::File(_) => Self::Library(message),
            _ => Self::InvalidInput(message),
        }
    }
}

/// What happened to the library when the app started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum StartDto {
    /// It is the same as before.
    Same,
    /// The one that the player chose has taken its place.
    Replaced,
    /// The one that the player chose waits, because Chesson is open twice.
    InUse,
    /// The one that the player chose could not take its place.
    Failed { reason: String },
    /// Everything was deleted, except for these files and folders.
    Erased { left: Vec<String> },
    /// The library could not be deleted. It is the same as before.
    NotErased { reason: String },
    /// The library is being copied to where it belongs. Until that is done, nothing can be read.
    Preparing,
    /// The library was moved. The old file is left if it could not be removed.
    Moved { left: Option<String> },
    /// The library could not be moved. It is where it was.
    NotMoved { reason: String },
}

/// Whether the library can be used.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryStateDto {
    pub(crate) start: StartDto,
    /// Why it can't be used.
    pub(crate) problem: Option<LibraryProblemDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryProblemDto {
    pub(crate) kind: LibraryProblemKindDto,
    reason: String,
    /// The folder that the library is in or should be, if the player has moved it out of that of the app.
    pub(crate) moved_to: Option<String>,
    /// The newest backup that can be restored.
    latest: Option<BackupDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LibraryProblemKindDto {
    /// Parts of the file can't be read.
    Damaged,
    /// The file is gone.
    Missing,
    /// A newer version of the app has used it.
    TooNew,
    /// Anything else, such as a folder that can't be read.
    Other,
}

/// What is in a backup.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ContentsDto {
    /// When it was made, in milliseconds of Unix time.
    #[specta(type = Option<specta_typescript::Number>)]
    made_at: Option<i64>,
    /// By which version of the app.
    app_version: Option<String>,
    games: u32,
}

impl From<Contents> for ContentsDto {
    fn from(contents: Contents) -> Self {
        Self {
            made_at: contents.made_at,
            app_version: contents.app_version,
            games: contents.games,
        }
    }
}

/// A backup that the app made by itself.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupDto {
    name: BackupName,
    kind: BackupKindDto,
    contents: ContentsDto,
}

/// Stands for a backup that the app made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct BackupName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BackupKindDto {
    /// The one of the day.
    Daily,
    /// What a backup took the place of.
    BeforeRestore,
    /// The latest one of what the player deleted.
    BeforeErase,
    /// The library before the app was updated.
    BeforeUpdate,
}

impl From<Backup> for BackupDto {
    fn from(backup: Backup) -> Self {
        Self {
            name: BackupName(backup.name),
            kind: match backup.kind {
                Kind::Daily => BackupKindDto::Daily,
                Kind::BeforeRestore => BackupKindDto::BeforeRestore,
                Kind::BeforeErase => BackupKindDto::BeforeErase,
                Kind::BeforeUpdate => BackupKindDto::BeforeUpdate,
            },
            contents: backup.contents.into(),
        }
    }
}

/// The backups that the app makes by itself.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupsDto {
    /// Newest first.
    backups: Vec<BackupDto>,
    /// Why the last one could not be made.
    trouble: Option<String>,
}

/// A backup that the player can restore now.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OfferedBackupDto {
    id: u32,
    contents: ContentsDto,
    /// How many games the library has now, if it can be read.
    games_now: Option<u32>,
}

/// Whether the library can be used, and what happened to it when the app started.
#[tauri::command]
pub(crate) async fn library_state(
    library: State<'_, Library>,
) -> Result<LibraryStateDto, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || care.state()).await
}

/// The same, once the whole library was read.
#[tauri::command]
pub(crate) async fn check_library(
    library: State<'_, Library>,
) -> Result<LibraryStateDto, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || {
        care.check();
        care.state()
    })
    .await
}

/// The backups that the app makes by itself.
#[tauri::command]
pub(crate) async fn backups(library: State<'_, Library>) -> Result<BackupsDto, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || BackupsDto {
        backups: care.file().backups().into_iter().map(Into::into).collect(),
        trouble: lock(&care.trouble).clone(),
    })
    .await
}

/// Backs up everything to a file that the player chooses. Returns whether they chose one.
#[tauri::command]
pub(crate) async fn back_up_now<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
) -> Result<bool, AppError> {
    let care = Arc::clone(&library.care);
    let dialog = app.dialog().file();
    run_blocking(move || {
        let name = care.file().suggested_name(now())?;
        let dialog = dialog.add_filter("SQLite", &["sqlite"]).set_file_name(name);
        let Some(file) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let _saving = care.saving();
        care.file().back_up_to(&path(file)?, now())?;
        Ok(true)
    })
    .await?
}

/// Lets the player choose a backup, and look at it. `None` if they chose none.
#[tauri::command]
pub(crate) async fn choose_backup<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
) -> Result<Option<OfferedBackupDto>, AppError> {
    let care = Arc::clone(&library.care);
    let dialog = app.dialog().file();
    run_blocking(move || {
        let chosen = dialog
            .add_filter("SQLite", &["sqlite"])
            .blocking_pick_file();
        chosen.map(|file| care.offer(path(file)?)).transpose()
    })
    .await?
}

/// Lets the player look at a backup that the app made.
#[tauri::command]
pub(crate) async fn look_at_backup(
    library: State<'_, Library>,
    name: BackupName,
) -> Result<OfferedBackupDto, AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || care.offer(care.file().backup(&name.0)?)).await?
}

/// Has the backup that the player looks at take the place of the library, and starts the app again.
#[tauri::command]
pub(crate) async fn restore_backup<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
    id: u32,
) -> Result<(), AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || care.restore(id)).await??;
    app.request_restart();
    Ok(())
}

/// Has an empty library take the place of one that can't be used, and starts the app again. The old file is kept.
#[tauri::command]
pub(crate) async fn start_with_empty_library<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
) -> Result<(), AppError> {
    let care = Arc::clone(&library.care);
    run_blocking(move || {
        let _saving = care.saving();
        care.file().prepare_empty(now())
    })
    .await??;
    app.request_restart();
    Ok(())
}

/// Saves the games that can still be read to a PGN file that the player chooses. Returns how many there were, or `None`
/// if they chose no file.
#[tauri::command]
pub(crate) async fn rescue_games<R: Runtime>(
    app: AppHandle<R>,
    library: State<'_, Library>,
) -> Result<Option<u32>, AppError> {
    let care = Arc::clone(&library.care);
    let dialog = app.dialog().file();
    run_blocking(move || {
        let dialog = dialog
            .add_filter("PGN", &["pgn"])
            .set_file_name("chesson-games.pgn");
        let Some(file) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let _saving = care.saving();
        Ok(Some(care.file().rescue_games(&path(file)?)?))
    })
    .await?
}

pub(crate) fn path(file: FilePath) -> Result<PathBuf, AppError> {
    file.into_path()
        .map_err(|e| AppError::InvalidInput(e.to_string()))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use chesson_backup::FILE_NAME;
    use chesson_net::Client;
    use chesson_secrets::Keychain;
    use tauri::{App, Manager, async_runtime::block_on, test::MockRuntime, test::mock_app};
    use tempfile::TempDir;

    use super::*;
    use crate::choices::{ChoiceNameDto, choices, keep_choice};

    pub(crate) fn start(folder: &Path) -> App<MockRuntime> {
        let app = mock_app();
        app.manage(Library::for_test(
            folder,
            Client::new(),
            Keychain::in_memory(),
        ));
        app
    }

    /// The same files as if the app had ended. In a test its threads go on, and the library stays in use.
    pub(crate) fn end(app: App<MockRuntime>, folder: &TempDir) -> TempDir {
        let after = tempfile::tempdir().unwrap();
        std::fs::create_dir(after.path().join("backups")).unwrap();
        for place in ["", "backups"] {
            let files = std::fs::read_dir(folder.path().join(place));
            for file in files.into_iter().flatten().map(Result::unwrap) {
                if file.file_type().unwrap().is_file() {
                    let to = after.path().join(place).join(file.file_name());
                    std::fs::copy(file.path(), to).unwrap();
                }
            }
        }
        drop(app);
        after
    }

    pub(crate) fn care(app: &App<MockRuntime>) -> Arc<Care> {
        Arc::clone(&app.state::<Library>().care)
    }

    pub(crate) fn insert(app: &App<MockRuntime>, pgn: &str) {
        let parsed = chesson_core::PgnGames::new(pgn.as_bytes())
            .next()
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        let game = chesson_store::NewGame {
            source: "pgn",
            pgn,
            parsed: &parsed,
        };
        let store = &app.state::<Library>().store;
        store.with(|store| store.insert_games(&[game])).unwrap();
    }

    fn state(app: &App<MockRuntime>) -> LibraryStateDto {
        block_on(library_state(app.state())).unwrap()
    }

    fn choice(app: &App<MockRuntime>) -> Vec<String> {
        let choices = block_on(choices(app.state())).unwrap();
        choices.into_iter().map(|choice| choice.value).collect()
    }

    // Verifies: FR-DAT-03, FR-DAT-04, UF-16
    #[test]
    fn a_backup_is_looked_at_and_restored_by_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        assert_eq!(state(&app).start, StartDto::Same);
        insert(&app, "1. e4 *");
        let keep = |value: &str| {
            let kept = keep_choice(app.state(), ChoiceNameDto::Board, value.to_owned());
            block_on(kept).unwrap();
        };
        keep("maple");
        care(&app).back_up_daily();
        insert(&app, "1. d4 *");
        keep("slate");

        let made = block_on(backups(app.state())).unwrap();
        assert_eq!((made.backups.len(), made.trouble), (1, None));
        let daily = &made.backups[0];
        assert_eq!(daily.kind, BackupKindDto::Daily);
        let offered = block_on(look_at_backup(app.state(), daily.name.clone())).unwrap();
        assert_eq!((offered.contents.games, offered.games_now), (1, Some(2)));
        assert_eq!(offered.contents.app_version.as_deref(), Some("1.2.3"));
        assert!(offered.contents.made_at.is_some());
        assert!(block_on(look_at_backup(app.state(), BackupName(FILE_NAME.into()))).is_err());

        // Only what the player has seen is restored.
        assert!(care(&app).restore(offered.id + 1).is_err());
        care(&app).restore(offered.id).unwrap();
        assert_eq!(choice(&app), ["slate"]);
        let folder = end(app, &folder);

        let app = start(folder.path());
        assert_eq!(state(&app).start, StartDto::Replaced);
        assert!(state(&app).problem.is_none());
        assert_eq!(choice(&app), ["maple"]);
        let made = block_on(backups(app.state())).unwrap().backups;
        assert_eq!(made[0].kind, BackupKindDto::BeforeRestore);
        assert_eq!(made[0].contents.games, 2);
    }

    // Verifies: NFR-REL-08, UF-16
    #[test]
    fn a_library_that_cannot_be_read_is_named_with_the_latest_backup() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        insert(&app, "1. e4 *");
        care(&app).back_up_daily();
        let folder = end(app, &folder);

        let file = folder.path().join(FILE_NAME);
        let library = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        let app = start(folder.path());
        let problem = state(&app).problem.unwrap();
        assert_eq!(problem.kind, LibraryProblemKindDto::Missing);
        assert_eq!(problem.moved_to, None);
        let latest = problem.latest.unwrap();
        assert_eq!(latest.contents.games, 1);
        assert!(block_on(choices(app.state())).is_err());
        // It is back, for example on a drive that was connected again.
        std::fs::write(&file, &library).unwrap();
        assert!(state(&app).problem.is_none());
        let folder = end(app, &folder);

        std::fs::write(folder.path().join(FILE_NAME), "not a library").unwrap();
        let app = start(folder.path());
        assert_eq!(
            state(&app).problem.unwrap().kind,
            LibraryProblemKindDto::Damaged
        );
        let offered = block_on(look_at_backup(app.state(), latest.name)).unwrap();
        assert_eq!((offered.contents.games, offered.games_now), (1, None));
        care(&app).restore(offered.id).unwrap();
        let folder = end(app, &folder);
        let app = start(folder.path());
        assert!(state(&app).problem.is_none());
        assert_eq!(care(&app).file().games().unwrap(), 1);
    }

    /// Has the app end, and destroys a part of its library that isn't read at a start.
    fn end_with_damage(app: App<MockRuntime>, folder: &TempDir) -> TempDir {
        for number in 0..200 {
            insert(&app, &format!("[Round \"{number}\"]\n\n1. e4 *"));
        }
        let folder = end(app, folder);
        let file = folder.path().join(FILE_NAME);
        let mut library = std::fs::read(&file).unwrap();
        let middle = library.len() / 2;
        library[middle..middle + 8_192].fill(0xA5);
        std::fs::write(&file, library).unwrap();
        folder
    }

    // Verifies: NFR-REL-08
    #[test]
    fn damage_that_only_a_check_finds_closes_the_library() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        let folder = end_with_damage(app, &folder);

        let app = start(folder.path());
        assert!(state(&app).problem.is_none());
        let checked = block_on(check_library(app.state())).unwrap();
        let problem = checked.problem.unwrap();
        assert_eq!(problem.kind, LibraryProblemKindDto::Damaged);
        assert!(problem.latest.is_none());
        assert_eq!(
            state(&app).problem.unwrap().kind,
            LibraryProblemKindDto::Damaged
        );
        assert!(block_on(choices(app.state())).is_err());
    }

    // Verifies: NFR-REL-08
    #[test]
    fn a_library_that_comes_back_later_is_checked_too() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        insert(&app, "1. d4 *");
        care(&app).back_up_daily();
        let folder = end_with_damage(app, &folder);
        let file = folder.path().join(FILE_NAME);
        let away = folder.path().join("away");
        std::fs::rename(&file, &away).unwrap();

        let app = start(folder.path());
        let problem = |state: LibraryStateDto| state.problem.map(|problem| problem.kind);
        let missing = block_on(check_library(app.state())).unwrap();
        assert_eq!(problem(missing), Some(LibraryProblemKindDto::Missing));
        std::fs::rename(&away, &file).unwrap();
        assert_eq!(problem(state(&app)), None);
        let checked = block_on(check_library(app.state())).unwrap();
        assert_eq!(problem(checked), Some(LibraryProblemKindDto::Damaged));
    }
}
