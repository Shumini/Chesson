//! Puts another library in the place of the one that is there. That happens when the app starts, before anything opens
//! the library, because a file that is in use can't be replaced (ADR 0033).
//!
//! The other library is made while the app still runs, beside the one that it replaces, so at the start there are only
//! names to change. Whenever the app or the computer stops in between, the next start goes on where it was.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::PoisonError,
    thread,
    time::{Duration, Instant},
};

use chesson_store::StoreError;
use tracing::{info, warn};

use crate::{BackupError, LibraryFile, REPLACED, files, of_backup};

/// How long a start waits for the app that asked for it to be gone.
pub(crate) const PATIENCE: Duration = Duration::from_secs(10);
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(50);

/// Held by every Chesson that runs, so its name can't change and it can't be deleted.
pub(crate) const LOCK: &str = "library.lock";

/// What happened to the library at the start of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// It is the same as before.
    Same,
    /// The one that was prepared has taken its place.
    Replaced,
    /// Another one is prepared, but Chesson is open a second time and uses this one.
    InUse,
}

impl LibraryFile {
    /// Has a backup take the place of the library at the next start of the app. What is in the library then is kept as a
    /// backup too.
    ///
    /// # Errors
    /// Fails if this version of the app can't restore the backup, or if there is no room for it. Then nothing changes.
    pub fn prepare_restore(&self, backup: &Path, now: i64) -> Result<(), BackupError> {
        let current = self.path();
        self.prepare(now, |next| {
            chesson_store::unpack(backup, next, &current).map_err(of_backup)
        })
    }

    /// Has an empty library take its place at the next start. The one that is there is kept aside.
    ///
    /// # Errors
    /// Fails if the new one can't be written. Then nothing changes.
    pub fn prepare_empty(&self, now: i64) -> Result<(), BackupError> {
        let current = self.path();
        self.prepare(now, |next| Ok(chesson_store::empty(next, &current)?))
    }

    fn prepare(
        &self,
        now: i64,
        make: impl FnOnce(&Path) -> Result<(), BackupError>,
    ) -> Result<(), BackupError> {
        // The last choice counts.
        files::NEXT.remove_all(&self.0.folder);
        let time = chesson_store::local_time(now)?;
        make(&self.0.folder.join(files::NEXT.name(&time)))
    }

    /// Begins to use the library. Call it once, before anything opens it. Puts the library that was prepared in its
    /// place, if there is one.
    ///
    /// # Errors
    /// Fails if that isn't possible. Then the library is the one that was there, unless it is missing, which
    /// [`open`](Self::open) tells.
    pub fn start(&self, now: i64) -> Result<Start, BackupError> {
        self.start_with(now, PATIENCE)
    }

    pub(crate) fn start_with(&self, now: i64, patience: Duration) -> Result<Start, BackupError> {
        let started = if self.is_prepared() {
            self.replace_alone(now, patience)
        } else {
            Ok(Start::Same)
        };
        if started.is_err() && self.path().exists() {
            // The player hears of it, and can try again. Later, it could replace what they did meanwhile.
            files::NEXT.remove_all(&self.0.folder);
        }
        match self.hold() {
            Ok(lock) => {
                *self.0.lock.lock().unwrap_or_else(PoisonError::into_inner) = Some(lock);
            }
            // SQLite still refuses to seal a library that is in use.
            Err(e) => warn!("other Chessons can't see that this one uses the library: {e}"),
        }
        started
    }

    fn lock_path(&self) -> PathBuf {
        self.0.folder.join(LOCK)
    }

    /// Tells other Chessons that this one uses the library. Waits while one of them replaces it.
    fn hold(&self) -> io::Result<File> {
        let lock = files::lock_file(&self.lock_path())?;
        lock.lock_shared()?;
        Ok(lock)
    }

    /// Puts the library that was prepared in its place, once no other Chesson uses the one that is there.
    fn replace_alone(&self, now: i64, patience: Duration) -> Result<Start, BackupError> {
        let Some(_lock) = self.lock_alone(patience, || true)? else {
            warn!("another library is prepared, but this one is in use");
            return Ok(Start::InUse);
        };
        self.replace(now)
    }

    /// Waits until no other Chesson uses the library, and keeps them from it for as long as the lock is there. `None` if
    /// one still does after that time, or if that is no longer needed.
    pub(crate) fn lock_alone(
        &self,
        patience: Duration,
        is_needed: impl Fn() -> bool,
    ) -> io::Result<Option<File>> {
        let lock = files::lock_file(&self.lock_path())?;
        let until = Instant::now() + patience;
        while !files::try_lock(&lock)? {
            if Instant::now() >= until || !is_needed() {
                return Ok(None);
            }
            thread::sleep(LOOK_EVERY);
        }
        Ok(Some(lock))
    }

    /// Changes the names. Nothing else uses the library.
    fn replace(&self, now: i64) -> Result<Start, BackupError> {
        let folder = &self.0.folder;
        let prepared = files::NEXT.list(folder);
        let Some((next, time)) = prepared
            .first()
            .and_then(|next| Some((next, files::NEXT.time_of(next)?)))
        else {
            // The other Chesson has done it.
            return Ok(Start::Same);
        };
        let library = self.path();
        self.set_aside(&library, time, now)?;
        fs::rename(folder.join(next), &library)?;
        sync_folder(folder)?;
        info!("another library has taken the place of the one that was there");
        let backups = self.backups_folder();
        files::BEFORE_RESTORE.keep(&backups, REPLACED, time);
        files::SET_ASIDE.keep(&backups, REPLACED, time);
        files::NEXT.remove_all(folder);
        Ok(Start::Replaced)
    }

    /// Moves the library to the backups, with everything in it. `time` is that of what replaces it, so that a second try
    /// finds the same names.
    fn set_aside(&self, library: &Path, time: &str, now: i64) -> Result<(), BackupError> {
        let backups = self.backups_folder();
        fs::create_dir_all(&backups)?;
        if library.exists() {
            match chesson_store::seal(library, &self.0.app_version, now) {
                Ok(()) => {
                    let backup = files::BEFORE_RESTORE.name(time);
                    fs::rename(library, backups.join(backup))?;
                }
                // Nothing is wrong with it. It can stay where it is.
                Err(e @ (StoreError::InUse | StoreError::DiskFull)) => return Err(e.into()),
                Err(e) => {
                    warn!("the library is set aside as it is: {e}");
                    fs::rename(library, backups.join(files::SET_ASIDE.name(time)))?;
                }
            }
        }
        // Beside a new library, the changes of the old one would destroy it.
        let aside = backups.join(files::SET_ASIDE.name(time));
        for ending in files::BESIDE {
            let file = files::with_ending(library, ending);
            if ending == "-shm" {
                files::remove(&file)?;
            } else if file.exists() {
                fs::rename(file, files::with_ending(&aside, ending))?;
            }
        }
        sync_folder(&backups)?;
        Ok(())
    }
}

/// Has the new names reach the disk. Windows does that by itself.
pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    if cfg!(unix) {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}
