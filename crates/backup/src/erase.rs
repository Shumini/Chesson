//! Deletes everything that the app keeps on this computer (FR-DAT-06). Like replacing the library, that happens when the
//! app starts, before anything opens a file (ADR 0033).

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use chesson_store::Store;
use tracing::warn;

use crate::{
    BackupError, FILE_NAME, LibraryFile, files,
    start::{LOCK, LOOK_EVERY, PATIENCE, patiently, sync_folder},
};

/// Its presence has the next start delete everything.
const MARKER: &str = "erase";
/// What is in it if the backups go too. Anything else keeps them.
const WITH_BACKUPS: &str = "everything, with the backups";
const WITHOUT_BACKUPS: &str = "everything but the backups";

/// What was deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erased {
    /// What could not be deleted, for example because another program uses it.
    pub left: Vec<PathBuf>,
}

/// A deletion that only has to be confirmed.
#[derive(Debug)]
#[must_use = "nothing is deleted until it is confirmed"]
pub struct PreparedErase {
    folder: PathBuf,
}

impl PreparedErase {
    /// Has the next start of the app delete everything.
    ///
    /// # Errors
    /// Fails if that can't be noted. Then nothing is deleted.
    pub fn confirm(self) -> Result<(), BackupError> {
        let marker = self.folder.join(MARKER);
        fs::rename(files::with_ending(&marker, ".part"), marker)?;
        Ok(sync_folder(&self.folder)?)
    }
}

impl LibraryFile {
    /// Notes what the next start of the app has to delete, once the player has [confirmed](PreparedErase::confirm) it.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn prepare_erase(&self, keep_backups: bool) -> Result<PreparedErase, BackupError> {
        let folder = self.0.folder.clone();
        let asked = if keep_backups {
            WITHOUT_BACKUPS
        } else {
            WITH_BACKUPS
        };
        let mut note = File::create(files::with_ending(&folder.join(MARKER), ".part"))?;
        note.write_all(asked.as_bytes())?;
        note.sync_all()?;
        Ok(PreparedErase { folder })
    }

    /// Deletes everything, if the player asked for that: all that is in the folder of the library and in `others`. Call it
    /// before anything uses a file there. `None` if they didn't ask. `now` is in milliseconds of Unix time.
    ///
    /// If the app or the computer stops meanwhile, the next start goes on.
    ///
    /// # Errors
    /// Fails if the library can't be deleted. Then it is the same as before, and the player has to ask again.
    pub fn erase_if_asked(
        &self,
        others: &[PathBuf],
        now: i64,
    ) -> Option<Result<Erased, BackupError>> {
        self.erase_with(others, now, PATIENCE)
    }

    pub(crate) fn erase_with(
        &self,
        others: &[PathBuf],
        now: i64,
        patience: Duration,
    ) -> Option<Result<Erased, BackupError>> {
        let marker = self.0.folder.join(MARKER);
        let asked = match fs::read(&marker) {
            Ok(asked) => asked,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => return Some(Err(e.into())),
        };
        let keep_backups = asked != WITH_BACKUPS.as_bytes();
        let erased = self
            .erase(others, keep_backups, now, patience)
            .transpose()?;
        // Whatever happened, a later start must not delete what the player does from now on.
        Some(files::remove(&marker).map_err(Into::into).and(erased))
    }

    /// `None` if another start of the app has done it meanwhile.
    fn erase(
        &self,
        others: &[PathBuf],
        keep_backups: bool,
        now: i64,
        patience: Duration,
    ) -> Result<Option<Erased>, BackupError> {
        let folder = &self.0.folder;
        let until = Instant::now() + patience;
        let is_asked = || folder.join(MARKER).exists();
        let lock = self.lock_alone(patience, is_asked)?;
        if !is_asked() {
            return Ok(None);
        }
        let Some(_lock) = lock else {
            return Err(BackupError::OpenTwice);
        };
        let mut kept = vec![folder.join(MARKER), folder.join(LOCK)];
        // Without a library but with backups, it would look as if the library had been lost. So a new one is made, before
        // the old one is touched.
        let new = folder.join("new.sqlite");
        let time = chesson_store::local_time(now)?;
        if keep_backups {
            files::remove_with_all_beside(&new)?;
            drop(Store::open(&new)?);
        }
        if self.is_moved() {
            // An old one that could not be removed when the player moved the library.
            let old = folder.join(FILE_NAME);
            patiently(until, || files::remove_library_first(&old))?;
        }
        let mut left_elsewhere = Vec::new();
        if let Err(copy) = self.remove_copy() {
            left_elsewhere.push(copy);
        }
        let library = self.path();
        let old = library.with_file_name("erased.sqlite");
        // The folder can be there without its drive.
        let is_there = library.exists() || old.exists();
        patiently(until, || rename_with_all_beside(&library, &old))?;
        // From here on the library counts as deleted.
        if self.is_moved() {
            if is_there {
                files::NEXT.remove_all(&self.folder());
                if patiently(until, || files::remove_with_all_beside(&old)).is_err() {
                    left_elsewhere.push(old);
                }
            } else {
                left_elsewhere.push(library);
            }
            self.come_home()?;
        }
        if keep_backups {
            self.keep_latest_backup(&time);
            if let Err(e) = patiently(until, || fs::rename(&new, self.path())) {
                warn!("the new library can't take its place: {e}");
            }
            kept.extend([self.path(), self.backups_folder()]);
        }
        let folders: Vec<&Path> = std::iter::once(folder.as_path())
            .chain(others.iter().map(PathBuf::as_path))
            .collect();
        // Programs that the app had started may still be ending, and Windows doesn't delete what they use.
        let mut left = loop {
            let left: Vec<PathBuf> = folders.iter().flat_map(|f| clear(f, &kept)).collect();
            if left.is_empty() || Instant::now() >= until {
                break left;
            }
            thread::sleep(LOOK_EVERY);
        };
        left.extend(left_elsewhere);
        sync_folder(folder)?;
        Ok(Some(Erased { left }))
    }

    /// Gives the latest daily backup another name, or those of the new library would take its place within a week.
    fn keep_latest_backup(&self, time: &str) {
        let folder = self.backups_folder();
        if let Some(latest) = files::DAILY.list(&folder).first() {
            let kept = files::BEFORE_ERASE.name(time);
            if let Err(e) = fs::rename(folder.join(latest), folder.join(kept)) {
                warn!("the latest backup stays one of the daily ones: {e}");
            }
        }
    }
}

/// Renames a library, if there is one, and what SQLite keeps beside it: all of it or nothing, because the changes in
/// there belong to the library.
fn rename_with_all_beside(library: &Path, to: &Path) -> io::Result<()> {
    files::remove_with_all_beside(to)?;
    let mut renamed = Vec::new();
    for ending in std::iter::once("").chain(files::BESIDE) {
        let names = (
            files::with_ending(library, ending),
            files::with_ending(to, ending),
        );
        match fs::rename(&names.0, &names.1) {
            Ok(()) => renamed.push(names),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                for (before, now) in renamed {
                    fs::rename(now, before)?;
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

/// Deletes everything in the folder that isn't kept, and returns what can't be deleted. One of the folders may be in
/// another one. A link is deleted, and not what it leads to.
fn clear(folder: &Path, kept: &[PathBuf]) -> Vec<PathBuf> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            warn!("a folder can't be read: {e}");
            return vec![folder.to_owned()];
        }
    };
    let mut left = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        if kept.contains(&path) {
            continue;
        }
        let is_folder = file.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && kept.iter().any(|kept| kept.starts_with(&path)) {
            left.extend(clear(&path, kept));
            continue;
        }
        let deleted = if is_folder {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(e) = deleted
            && e.kind() != io::ErrorKind::NotFound
        {
            warn!("something can't be deleted: {e}");
            left.push(path);
        }
    }
    left
}
