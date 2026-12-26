//! The names of the files that the app makes beside the library. Each has the time in it, so that the names are in the
//! order in which the files were made.

use std::{
    ffi::OsString,
    fs::{self, File, TryLockError},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use tracing::warn;

/// How much of `2026-12-26-093015` is the date.
pub(crate) const DAY: usize = "2026-12-26".len();

/// Files with such names: `<start><time>.sqlite`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Files {
    start: &'static str,
    /// What the time looks like, with a 0 for every digit.
    time: &'static str,
}

/// Backups that are made by themselves, one a day.
pub(crate) const DAILY: Files = Files {
    start: "library-",
    time: "0000-00-00",
};
/// Libraries that a backup took the place of.
pub(crate) const BEFORE_RESTORE: Files = Files {
    start: "before-restore-",
    time: "0000-00-00-000000",
};
/// The latest backup of a library that the player deleted.
pub(crate) const BEFORE_ERASE: Files = Files {
    start: "before-erase-",
    time: "0000-00-00-000000",
};
/// The library as the version before this one left it.
pub(crate) const BEFORE_UPDATE: Files = Files {
    start: "before-update-",
    time: "0000-00-00-000000",
};
/// Libraries that a backup took the place of, when they could not be read.
pub(crate) const SET_ASIDE: Files = Files {
    start: "set-aside-",
    time: "0000-00-00-000000",
};
/// What takes the place of the library at the next start.
pub(crate) const NEXT: Files = Files {
    start: "next-",
    time: "0000-00-00-000000",
};

/// What SQLite may keep beside a library. The changes in the first two belong to it.
pub(crate) const BESIDE: [&str; 3] = ["-wal", "-journal", "-shm"];

impl Files {
    pub(crate) fn name(self, time: &str) -> String {
        format!("{}{time}.sqlite", self.start)
    }

    /// The time in such a name.
    pub(crate) fn time_of(self, name: &str) -> Option<&str> {
        let time = name.strip_prefix(self.start)?.strip_suffix(".sqlite")?;
        let digits_as_0 = time.replace(|c: char| c.is_ascii_digit(), "0");
        (digits_as_0 == self.time).then_some(time)
    }

    /// The names of all such files in the folder, newest first. None if there is no such folder.
    pub(crate) fn list(self, folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = names_in(folder)
            .filter(|name| self.time_of(name).is_some())
            .collect();
        names.sort_unstable_by(|a, b| b.cmp(a));
        names
    }

    /// Removes all but the last ones, and what was left of a copy that the app didn't get to finish. What can't be
    /// removed now is tried again the next time.
    ///
    /// `latest` is the time of the one that was made last. If the clock was wrong before, there can be some that seem to
    /// be from after it. They are older too.
    pub(crate) fn keep(self, folder: &Path, count: usize, latest: &str) {
        let (later, mut names): (Vec<_>, Vec<_>) = self
            .list(folder)
            .into_iter()
            .partition(|name| self.time_of(name) > Some(latest));
        names.extend(later);
        let unfinished = names_in(folder).filter(|name| {
            let copy = name.strip_suffix(".part");
            copy.is_some_and(|copy| self.time_of(copy).is_some())
        });
        for name in names.into_iter().skip(count).chain(unfinished) {
            if let Err(e) = remove_with_all_beside(&folder.join(name)) {
                warn!("an old backup can't be removed: {e}");
            }
        }
    }

    /// Removes all of them.
    pub(crate) fn remove_all(self, folder: &Path) {
        self.keep(folder, 0, "");
    }
}

pub(crate) fn names_in(folder: &Path) -> impl Iterator<Item = String> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files.filter_map(|file| file.file_name().into_string().ok())
}

/// The file with this ending after the whole name of another.
pub(crate) fn with_ending(file: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(file);
    name.push(ending);
    name.into()
}

/// Has the lock to itself, unless another Chesson has it. Some network drives have no locks. There, everyone has it.
pub(crate) fn try_lock(lock: &File) -> io::Result<bool> {
    match lock.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Unsupported => Ok(true),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Opens a file that is only there to be locked.
pub(crate) fn lock_file(path: &Path) -> io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
}

/// Writes a small file that is there as a whole or not at all.
pub(crate) fn write_whole(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let unfinished = with_ending(file, ".part");
    let mut out = File::create(&unfinished)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    fs::rename(unfinished, file)
}

/// Gives a file another name, also on another drive. There it is copied first. If that is cut off, it can be done again.
pub(crate) fn relocate(file: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(file, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => copy_away(file, to),
        renamed => renamed,
    }
}

pub(crate) fn copy_away(file: &Path, to: &Path) -> io::Result<()> {
    let unfinished = with_ending(to, ".part");
    let copied = fs::copy(file, &unfinished)
        .and_then(|_| File::options().write(true).open(&unfinished)?.sync_all())
        .and_then(|()| fs::rename(&unfinished, to));
    if copied.is_err() {
        // What is left is removed with the next old backup.
        let _ = remove(&unfinished);
    }
    copied?;
    fs::remove_file(file)
}

/// Removes a library and what SQLite keeps beside it.
pub(crate) fn remove_with_all_beside(library: &Path) -> io::Result<()> {
    for ending in BESIDE {
        remove(&with_ending(library, ending))?;
    }
    remove(library)
}

/// The same, but the library goes first. If that is cut off, no library is left that lacks its last changes.
pub(crate) fn remove_library_first(library: &Path) -> io::Result<()> {
    remove(library)?;
    remove_with_all_beside(library)
}

/// Removes a file, if it is there.
pub(crate) fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
