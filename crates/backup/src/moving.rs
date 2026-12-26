//! Where the library is, and moving it to another folder (FR-DAT-09).
//!
//! The library is in the app's folder, unless a file there names another one. Like everything that replaces the library, a
//! move happens when the app starts, before anything opens it (ADR 0033). These files are in the app's folder too:
//!
//! 1. `move-to` names the folder that the player chose.
//! 2. The library is copied there, under a name of its own, and the copy is read through.
//! 3. `move-from` names the old folder. Then `library-folder` names the new one: from here on it counts.
//! 4. The copy gets the library's name, and the old library is removed.
//!
//! Whenever the app or the computer stops in between, the next start goes on, or begins again. `move-copy` names the folder
//! with the copy meanwhile, so that no part of one is forgotten on a drive that was pulled out.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::PoisonError,
    time::{Duration, Instant},
};

use tracing::{info, warn};

use crate::{
    BackupError, FILE_NAME, LibraryFile, files, folder,
    start::{PATIENCE, patiently, sync_folder},
};

const PLACE: &str = "library-folder";
const MOVE_TO: &str = "move-to";
const MOVE_FROM: &str = "move-from";
const MOVE_COPY: &str = "move-copy";
/// What the copy is called until it is the library.
const COPY: &str = "library-moving.sqlite";

/// A folder that the library can be moved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFolder {
    /// Where it is.
    pub path: PathBuf,
    /// It looks like one that a cloud service copies to other computers, which can damage the library.
    pub is_synced: bool,
}

/// The library is in the folder that the player chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The old file, if it could not be removed.
    pub left: Option<PathBuf>,
}

/// The folder that the library is in.
pub(crate) fn place(home: &Path) -> PathBuf {
    match read_note(home, PLACE) {
        Ok(Some(place)) => place,
        Ok(None) => home.to_owned(),
        Err(e) => {
            warn!("where the library is can't be read: {e}");
            // No library is in there, so the player hears that it is missing, and no new one is made.
            home.join(PLACE)
        }
    }
}

/// A file in the app's folder with a path in it.
fn read_note(home: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    match fs::read_to_string(home.join(name)) {
        Ok(path) if !path.is_empty() => Ok(Some(path.into())),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn write_note(home: &Path, name: &str, path: &Path) -> Result<(), BackupError> {
    let path = path.to_str().ok_or(BackupError::OddName)?;
    files::write_whole(&home.join(name), path.as_bytes())?;
    Ok(sync_folder(home)?)
}

impl LibraryFile {
    /// The folder that the library is in.
    pub fn folder(&self) -> PathBuf {
        let place = self.0.place.read();
        place.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether the player has moved it out of the app's folder.
    pub fn is_moved(&self) -> bool {
        self.folder() != self.0.folder
    }

    /// Reads again where the library is. Another Chesson may have moved it before this one could use it.
    pub(crate) fn find_place(&self) {
        let mut place = self.0.place.write().unwrap_or_else(PoisonError::into_inner);
        *place = self::place(&self.0.folder);
    }

    fn set_place(&self, folder: &Path) -> Result<(), BackupError> {
        let home = &self.0.folder;
        let noted = if folder == home {
            files::remove(&home.join(PLACE))
                .and_then(|()| sync_folder(home))
                .map_err(Into::into)
        } else {
            write_note(home, PLACE, folder)
        };
        // Whatever is written there now counts.
        self.find_place();
        noted
    }

    /// From now on the library is in the app's folder.
    pub(crate) fn come_home(&self) -> Result<(), BackupError> {
        let home = self.0.folder.clone();
        self.set_place(&home)?;
        Ok(files::remove(&home.join(MOVE_FROM))?)
    }

    /// Whether this start may have to copy the library, which takes a while.
    pub fn takes_time(&self) -> bool {
        self.is_move_asked() || (self.is_moved() && self.is_prepared())
    }

    /// Removes what is left of a copy that never became the library. Fails with its path.
    pub(crate) fn remove_copy(&self) -> Result<(), PathBuf> {
        let home = &self.0.folder;
        let Ok(Some(folder)) = read_note(home, MOVE_COPY) else {
            return Ok(());
        };
        let copy = folder.join(COPY);
        let part = files::with_ending(&copy, ".part");
        if is_away(&folder)
            || files::remove_with_all_beside(&copy).is_err()
            || files::remove_with_all_beside(&part).is_err()
        {
            warn!("a part of the library is still in the folder that it should have moved to");
            return Err(part);
        }
        // Otherwise the next start looks once more.
        let _ = files::remove(&home.join(MOVE_COPY));
        Ok(())
    }

    /// The same, unless a move that isn't finished may need the copy.
    pub(crate) fn clean_up(&self) {
        if !self.is_move_asked() {
            // If it can't be removed now, the next start tries again.
            let _ = self.remove_copy();
        }
    }

    /// Looks whether the library can be in this folder.
    ///
    /// # Errors
    /// Fails if it can't, with the reason.
    pub fn look_at_folder(&self, chosen: &Path) -> Result<NewFolder, BackupError> {
        let real = fs::canonicalize(chosen)?;
        if fs::canonicalize(self.folder()).is_ok_and(|now| now == real) {
            return Err(BackupError::SameFolder);
        }
        let home = fs::canonicalize(&self.0.folder)?;
        if real != home && real.starts_with(&home) {
            return Err(BackupError::InsideOwnFolder);
        }
        if chosen.to_str().is_none() {
            return Err(BackupError::OddName);
        }
        if folder::is_remote(chosen)? {
            return Err(BackupError::OtherComputer);
        }
        if chosen.join(FILE_NAME).exists() {
            return Err(BackupError::HasLibrary);
        }
        // A folder that can't be written is refused now, and not after the restart.
        let trial = chosen.join(COPY);
        fs::write(&trial, "")?;
        fs::remove_file(trial)?;
        Ok(NewFolder {
            path: if real == home {
                self.0.folder.clone()
            } else {
                chosen.to_owned()
            },
            is_synced: folder::is_synced(&real) || folder::is_synced(chosen),
        })
    }

    /// The folder that the library was in before the player moved it.
    pub fn first_folder(&self) -> &Path {
        &self.0.folder
    }

    /// Has the library move to this folder at the next start.
    ///
    /// # Errors
    /// Fails if it can't be there, or if that can't be noted.
    pub fn prepare_move(&self, to: &Path) -> Result<(), BackupError> {
        let to = self.look_at_folder(to)?;
        // The last choice counts.
        self.forget_prepared();
        write_note(&self.0.folder, MOVE_TO, &to.path)
    }

    /// Whether this start has to move the library.
    pub fn is_move_asked(&self) -> bool {
        [MOVE_TO, MOVE_FROM]
            .iter()
            .any(|note| self.0.folder.join(note).exists())
    }

    pub(crate) fn forget_move(&self) -> io::Result<()> {
        files::remove(&self.0.folder.join(MOVE_TO))
    }

    /// Moves the library, if the player asked for that. Call it before [`start`](Self::start). `None` if they didn't ask.
    ///
    /// # Errors
    /// Fails if the library can't be copied. Then it is where it was, and the player has to ask again.
    pub fn move_if_asked(&self) -> Option<Result<Moved, BackupError>> {
        self.move_with(PATIENCE)
    }

    pub(crate) fn move_with(&self, patience: Duration) -> Option<Result<Moved, BackupError>> {
        if !self.is_move_asked() {
            return None;
        }
        let moved = self.move_alone(patience).transpose();
        if let Some(Err(e)) = &moved {
            warn!("the library was not moved: {e}");
        }
        if let Err(e) = self.forget_move() {
            // The next start would try once more, and the player hears of it again.
            warn!("the move is still noted: {e}");
        }
        moved
    }

    /// `None` if another start of the app has done it meanwhile.
    fn move_alone(&self, patience: Duration) -> Result<Option<Moved>, BackupError> {
        let lock = self.lock_alone(patience, || self.is_move_asked())?;
        self.find_place();
        if !self.is_move_asked() {
            return Ok(None);
        }
        let Some(_lock) = lock else {
            return Err(BackupError::OpenTwice);
        };
        let home = &self.0.folder;
        if let Some(from) = read_note(home, MOVE_FROM)? {
            if from != self.folder() {
                return self.finish_move(&from, patience).map(Some);
            }
            files::remove(&home.join(MOVE_FROM))?;
        }
        let Some(to) = read_note(home, MOVE_TO)? else {
            return Ok(None);
        };
        // Things may have changed since the player chose it.
        let to = self.look_at_folder(&to)?.path;
        let from = self.folder();
        write_note(home, MOVE_COPY, &to)?;
        let copied = chesson_store::copy_library(&self.path(), &to.join(COPY));
        let moved = copied
            .map_err(BackupError::from)
            .and_then(|()| Ok(sync_folder(&to)?))
            .and_then(|()| write_note(home, MOVE_FROM, &from))
            .and_then(|()| {
                self.set_place(&to).inspect_err(|_| {
                    // If this can't be written either, the next start does it, because of the note.
                    let _ = self.set_place(&from);
                })
            })
            .and_then(|()| self.finish_move(&from, patience));
        moved.map(Some)
    }

    /// The new folder counts already. What is left to do is to give the copy its name, and to remove the old library.
    fn finish_move(&self, from: &Path, patience: Duration) -> Result<Moved, BackupError> {
        // The copy may have taken longer than that.
        let until = Instant::now() + patience;
        let library = self.path();
        let old = from.join(FILE_NAME);
        if let Err(e) = patiently(until, || name_copy(&library)) {
            // Without the old library, the new one was complete, and only its drive is not connected now.
            if old.exists() {
                self.set_place(from)?;
                files::remove(&self.0.folder.join(MOVE_FROM))?;
            }
            return Err(e.into());
        }
        // The old one is safe to remove only once the new one has its name for good.
        let removed = sync_folder(&self.folder())
            .and_then(|()| patiently(until, || files::remove_library_first(&old)));
        if let Err(e) = &removed {
            warn!("the library is still in its old folder too: {e}");
        }
        if let Err(e) = files::remove(&self.0.folder.join(MOVE_FROM)) {
            warn!("the next start finishes the move once more: {e}");
        }
        info!("the library was moved");
        Ok(Moved {
            left: removed.is_err().then_some(old),
        })
    }
}

/// Makes the library of its copy. A library that is there already is never replaced: if there is no copy any more, it is
/// the copy, which got its name before the app stopped.
fn name_copy(library: &Path) -> io::Result<()> {
    let copy = library.with_file_name(COPY);
    match (copy.exists(), library.exists()) {
        (false, true) => Ok(()),
        (true, false) => {
            // Without a library these belong to nothing, but SQLite would take them for changes of the new one.
            files::remove_with_all_beside(library)?;
            fs::rename(copy, library)
        }
        (true, true) => Err(io::ErrorKind::AlreadyExists.into()),
        (false, false) => Err(io::ErrorKind::NotFound.into()),
    }
}

/// Whether nothing is at this place, as when a drive is not connected.
pub(crate) fn is_away(folder: &Path) -> bool {
    !folder.is_dir()
}
