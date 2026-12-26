//! The file with all of the player's data: opening it, its backups, putting one of them in its place (FR-DAT-03,
//! FR-DAT-04, NFR-REL-08), exporting it (FR-DAT-05) and deleting it (FR-DAT-06). ADR 0033 has the reasons.
//!
//! ```text
//! library.sqlite                              the library
//! library.lock                                held by every Chesson that runs
//! backup.lock                                 held by the one that makes the backup of the day
//! erase                                       has the next start delete everything
//! next-2026-12-26-093015.sqlite               takes the library's place at the next start
//! backups/library-2026-12-26.sqlite           made by itself, one a day
//! backups/before-restore-2026-12-26-093015.sqlite   the library that a backup took the place of
//! backups/set-aside-2026-12-26-093015.sqlite        the same, when it could not be read
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod erase;
mod files;
mod start;
#[cfg(test)]
mod tests;

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

pub use chesson_store::Contents;
use chesson_store::{Store, StoreError};
use thiserror::Error;
use tracing::{info, warn};

pub use erase::{Erased, PreparedErase};
pub use start::Start;

/// The name of the file with the library.
pub const FILE_NAME: &str = "library.sqlite";

/// How many of the backups that are made by themselves are kept (FR-DAT-03).
const DAILY: usize = 7;
/// How many libraries that something else took the place of are kept, of each kind.
const REPLACED: usize = 3;
/// How much room a backup that nobody asked for leaves on the disk (NFR-SAFE-02).
const ROOM: u64 = 1 << 30;

/// Why a backup could not be made or restored.
#[derive(Debug, Error)]
pub enum BackupError {
    /// A newer version of the app made it.
    #[error("this backup was made by a newer version of Chesson. Update Chesson first.")]
    Newer,
    /// A test version of the app made it, whose format is gone.
    #[error(
        "this backup was made by an older test version of Chesson, which this version can't read any more"
    )]
    Older,
    /// It is something else.
    #[error("this file is not a Chesson backup")]
    NotABackup,
    /// Parts of it can't be read.
    #[error("this backup is damaged. Choose another one.")]
    Damaged,
    /// There is no such backup any more.
    #[error("this backup is no longer there")]
    Gone,
    /// The player chose the folder of the library itself for a file.
    #[error("this folder belongs to Chesson. Choose another one for your file.")]
    OwnFolder,
    /// Another Chesson uses the library.
    #[error("Chesson is open twice. Close the other one and try again.")]
    OpenTwice,
    /// A backup that nobody asked for would fill the disk.
    #[error("there is not enough free space for the daily backup. Free some space.")]
    NoRoom,
    /// The library can't be read, or the copy not be written.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A file can't be read or written.
    #[error(transparent)]
    File(#[from] io::Error),
}

/// What the player can take out of the library (FR-DAT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    /// All games as PGN.
    Games,
    /// A row per game as CSV.
    GameStatistics,
    /// A row per attempt at a puzzle as CSV.
    PuzzleStatistics,
    /// All data as JSON.
    Everything,
}

impl Export {
    /// What the file is called by default.
    ///
    /// # Errors
    /// Fails if the time can't be told.
    pub fn suggested_name(self, now: i64) -> Result<String, BackupError> {
        let time = chesson_store::local_time(now)?;
        let day = &time[..files::DAY];
        let what = match self {
            Self::Games => "games",
            Self::GameStatistics => "game-statistics",
            Self::PuzzleStatistics => "puzzle-statistics",
            Self::Everything => "everything",
        };
        Ok(format!("chesson-{what}-{day}.{}", self.ending()))
    }

    /// What its name ends with.
    pub fn ending(self) -> &'static str {
        match self {
            Self::Games => "pgn",
            Self::GameStatistics | Self::PuzzleStatistics => "csv",
            Self::Everything => "json",
        }
    }
}

/// Why a backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It was time for the one of the day.
    Daily,
    /// Another backup took the place of the library.
    BeforeRestore,
    /// The latest one of a library that the player deleted.
    BeforeErase,
}

/// A backup that the app made by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    /// The name of its file.
    pub name: String,
    /// Why it was made.
    pub kind: Kind,
    /// What is in it.
    pub contents: Contents,
}

/// The library's file, and its backups. Cheap to clone.
#[derive(Debug, Clone)]
pub struct LibraryFile(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    folder: PathBuf,
    app_version: String,
    /// Held as long as the app runs, so that no other one replaces the library meanwhile.
    lock: Mutex<Option<File>>,
    is_damaged: AtomicBool,
}

impl LibraryFile {
    /// The library in this folder. It needn't exist yet, but the folder does.
    pub fn new(folder: &Path, app_version: &str) -> Self {
        Self(Arc::new(Inner {
            folder: folder.to_owned(),
            app_version: app_version.to_owned(),
            lock: Mutex::default(),
            is_damaged: AtomicBool::new(false),
        }))
    }

    /// The file that holds the library.
    pub fn path(&self) -> PathBuf {
        self.0.folder.join(FILE_NAME)
    }

    /// The folder with the backups that are made by themselves. It exists once there is one.
    pub fn backups_folder(&self) -> PathBuf {
        self.0.folder.join("backups")
    }

    /// Opens the library, and makes a new one if the player never had one.
    ///
    /// # Errors
    /// Fails if it can't be read. [`StoreError::Missing`] if there is none, but backups of one: something else than the
    /// app has removed it then, and an empty library would look as if all was lost.
    pub fn open(&self) -> Result<Store, StoreError> {
        if self.is_damaged() {
            return Err(StoreError::Damaged);
        }
        let path = self.path();
        let is_there = fs::metadata(&path).is_ok_and(|file| file.len() > 0);
        if !is_there && (self.is_prepared() || self.had_one()) {
            return Err(StoreError::Missing);
        }
        Store::open(path)
    }

    /// Whether [`check`](Self::check) has found damage.
    pub fn is_damaged(&self) -> bool {
        self.0.is_damaged.load(Ordering::Relaxed)
    }

    /// Whether there was a library before, as its backups show. They needn't be of use to this version of the app.
    fn had_one(&self) -> bool {
        files::names_in(&self.backups_folder()).any(|name| name.ends_with(".sqlite"))
    }

    /// Whether another library waits to take the place of this one.
    fn is_prepared(&self) -> bool {
        !files::NEXT.list(&self.0.folder).is_empty()
    }

    /// Reads the whole library and looks for damage. Once there is some, the library can't be opened any more, so that
    /// nothing makes it worse.
    ///
    /// # Errors
    /// Fails with [`StoreError::Damaged`] if there is any.
    pub fn check(&self) -> Result<(), StoreError> {
        let checked = chesson_store::check(&self.path());
        if let Err(StoreError::Damaged) = checked {
            self.0.is_damaged.store(true, Ordering::Relaxed);
        }
        checked
    }

    /// Makes the backup of the day, unless there is one, or nothing to back up. Returns whether it made one. `now` is in
    /// milliseconds of Unix time, here and below.
    ///
    /// # Errors
    /// Fails if the library can't be read, or there is no room for the copy.
    pub fn back_up_daily(&self, now: i64) -> Result<bool, BackupError> {
        self.back_up_daily_with(now, |folder| fs4::available_space(folder))
    }

    fn back_up_daily_with(
        &self,
        now: i64,
        room: impl Fn(&Path) -> io::Result<u64>,
    ) -> Result<bool, BackupError> {
        let day = chesson_store::local_time(now)?;
        let folder = self.backups_folder();
        let day = &day[..files::DAY];
        let backup = folder.join(files::DAILY.name(day));
        let library = self.path();
        if backup.exists() || chesson_store::holds_nothing(&library)? {
            return Ok(false);
        }
        fs::create_dir_all(&folder)?;
        let lock = files::lock_file(&self.0.folder.join("backup.lock"))?;
        if !files::try_lock(&lock)? || backup.exists() {
            // Another Chesson makes it.
            return Ok(false);
        }
        if room(&folder)? < chesson_store::size_on_disk(&library)?.saturating_add(ROOM) {
            return Err(BackupError::NoRoom);
        }
        chesson_store::back_up(&library, &backup, &self.0.app_version, now)?;
        files::DAILY.keep(&folder, DAILY, day);
        info!("backed up the library");
        Ok(true)
    }

    /// Copies the library to a file that the player chose. One that is there is replaced.
    ///
    /// # Errors
    /// Fails if the library can't be read or the file not be written, and for a file in the folder of the library.
    pub fn back_up_to(&self, file: &Path, now: i64) -> Result<(), BackupError> {
        self.refuse_own_folder(file)?;
        Ok(chesson_store::back_up(
            &self.path(),
            file,
            &self.0.app_version,
            now,
        )?)
    }

    /// What such a file is called by default, with the date and the number of games (UF-16).
    ///
    /// # Errors
    /// Fails if the library can't be read.
    pub fn suggested_name(&self, now: i64) -> Result<String, BackupError> {
        let time = chesson_store::local_time(now)?;
        let games = self.games()?;
        Ok(format!(
            "chesson-{}-{games}-games.sqlite",
            &time[..files::DAY]
        ))
    }

    /// How many games the library has.
    ///
    /// # Errors
    /// Fails if the library can't be read.
    pub fn games(&self) -> Result<u32, BackupError> {
        Ok(self.open()?.game_count()?)
    }

    /// The backups that the app made by itself and that can be restored, newest first.
    pub fn backups(&self) -> Vec<Backup> {
        let folder = self.backups_folder();
        let kinds = [
            (Kind::Daily, files::DAILY),
            (Kind::BeforeRestore, files::BEFORE_RESTORE),
            (Kind::BeforeErase, files::BEFORE_ERASE),
        ];
        let mut backups = Vec::new();
        for (kind, files) in kinds {
            for name in files.list(&folder) {
                match chesson_store::contents(&folder.join(&name)) {
                    Ok(contents) => backups.push(Backup {
                        name,
                        kind,
                        contents,
                    }),
                    Err(e) => warn!("a backup can't be read: {e}"),
                }
            }
        }
        backups.sort_by_key(|backup| std::cmp::Reverse(backup.contents.made_at));
        backups
    }

    /// The file of the backup with this name, if the app made one that is called so.
    ///
    /// # Errors
    /// Fails if there is none.
    pub fn backup(&self, name: &str) -> Result<PathBuf, BackupError> {
        let folder = self.backups_folder();
        let is_ours = [files::DAILY, files::BEFORE_RESTORE, files::BEFORE_ERASE]
            .iter()
            .any(|files| files.list(&folder).iter().any(|file| file == name));
        is_ours.then(|| folder.join(name)).ok_or(BackupError::Gone)
    }

    /// Copies the games of a damaged library that can still be read to a PGN file, and says how many there were. Without
    /// any there is no file.
    ///
    /// # Errors
    /// Fails if nothing can be read or the file not be written, and for a file in the folder of the library.
    pub fn rescue_games(&self, file: &Path) -> Result<u32, BackupError> {
        self.save(file, |pgn| {
            chesson_store::rescue_games(&self.path(), |game| writeln!(pgn, "{}\n", game.trim_end()))
        })
    }

    /// Writes a part of the library, or everything, to a file that the player chose (FR-DAT-05). Returns how many games,
    /// attempts or, for everything, files that is. Without any there is no file.
    ///
    /// # Errors
    /// Fails if the library can't be read or the file not be written, and for a file in the folder of the library.
    pub fn export(&self, what: Export, file: &Path, now: i64) -> Result<u32, BackupError> {
        let library = self.open()?;
        self.save(file, |out| match what {
            Export::Games => library.export_pgn(out),
            Export::GameStatistics => library.export_game_statistics(out),
            Export::PuzzleStatistics => library.export_puzzle_statistics(out),
            Export::Everything => library
                .export_json(&self.0.app_version, now, out)
                .map(|()| 1),
        })
    }

    /// Writes a file that the player chose. It gets its name once all is in it.
    fn save(
        &self,
        file: &Path,
        write: impl FnOnce(&mut io::BufWriter<File>) -> Result<u32, StoreError>,
    ) -> Result<u32, BackupError> {
        self.refuse_own_folder(file)?;
        let unfinished = files::with_ending(file, ".part");
        let write = || {
            let mut out = io::BufWriter::new(File::create(&unfinished)?);
            let count = write(&mut out)?;
            out.into_inner()
                .map_err(io::IntoInnerError::into_error)?
                .sync_all()?;
            if count > 0 {
                fs::rename(&unfinished, file)?;
            }
            Ok(count)
        };
        let count = write();
        if !matches!(count, Ok(1..)) {
            // It is of no use to anyone. If it can't be removed, the player sees it.
            let _ = fs::remove_file(&unfinished);
        }
        count
    }

    /// A file that the player saves must not take the place of the library or of a backup.
    fn refuse_own_folder(&self, file: &Path) -> Result<(), BackupError> {
        let folder = fs::canonicalize(file.parent().unwrap_or(file))?;
        if folder.starts_with(fs::canonicalize(&self.0.folder)?) {
            return Err(BackupError::OwnFolder);
        }
        Ok(())
    }
}

/// What is in a backup, for the player to look at before it takes the place of their library. A library that wasn't made
/// as a backup is from the last time that something was written to it.
///
/// # Errors
/// Fails if this version of the app can't restore it.
pub fn look_into(backup: &Path) -> Result<Contents, BackupError> {
    let mut contents = chesson_store::contents(backup).map_err(of_backup)?;
    if contents.made_at.is_none() {
        let changed = fs::metadata(backup)?.modified()?;
        let since_1970 = changed.duration_since(SystemTime::UNIX_EPOCH);
        contents.made_at = since_1970
            .ok()
            .and_then(|time| time.as_millis().try_into().ok());
    }
    Ok(contents)
}

/// What is wrong with a backup, when it was the backup that couldn't be read.
fn of_backup(e: StoreError) -> BackupError {
    match e {
        StoreError::TooNew { .. } => BackupError::Newer,
        StoreError::TooOld { .. } => BackupError::Older,
        StoreError::NotAProfile => BackupError::NotABackup,
        StoreError::Damaged => BackupError::Damaged,
        e => BackupError::Store(e),
    }
}
