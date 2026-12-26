//! The packs on this computer.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use chesson_identity::NAME;
use chesson_net::{Client, NetError, ProjectFile};
use rusqlite::{Connection, OpenFlags};
use tracing::warn;

use crate::{
    catalogue::{CATALOGUE, CatalogueError, Offer, PublicKey, read},
    format::{APPLICATION_ID, FORMAT, PackName, Version},
};

/// The release on GitHub that holds the packs and their list.
const RELEASE: &str = "puzzle-packs";
/// What stays free on the disk, whatever is downloaded (NFR-SAFE-02).
const STAYS_FREE: u64 = 1 << 30;
/// A list of packs is far smaller.
const MAX_CATALOGUE: usize = 1 << 20;

/// Why a pack can't be downloaded or removed.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// It was stopped.
    #[error("Stopped.")]
    Stopped,
    /// The player has the app offline.
    #[error("{NAME} is set to stay offline. Turn that off in Settings to download puzzles.")]
    Offline,
    /// GitHub can't be reached, or doesn't have the file.
    #[error("The puzzles can't be downloaded right now: {0}")]
    Unreachable(String),
    /// GitHub, or something on the way to it, gives an answer that will be the same soon.
    #[error("The puzzles can't be downloaded: {0}")]
    Refused(String),
    /// The list of packs can't be trusted.
    #[error("Nothing was downloaded: {0}.")]
    Catalogue(#[from] CatalogueError),
    /// There is no such pack for this version of the app.
    #[error("There is no such puzzle pack for this version of {NAME}.")]
    NotOffered,
    /// The disk has too little room. Holds the bytes that are missing.
    #[error("There is not enough room on the disk. Free {} MB and try again.", .0.div_ceil(1_000_000))]
    NoRoom(u64),
    /// What came is not what the list promises, also at the second try.
    #[error("The puzzles arrived damaged twice, and were not installed. Try again later.")]
    Damaged,
    /// The folder can't be read or written.
    #[error("The puzzles can't be stored: {0}")]
    Disk(#[from] io::Error),
    /// An installed pack can't be read.
    #[error("The puzzles can't be read. Delete them in Settings and download them again. ({0})")]
    Unreadable(#[from] rusqlite::Error),
}

impl From<NetError> for PackError {
    fn from(error: NetError) -> Self {
        match error {
            NetError::Offline => Self::Offline,
            NetError::Stopped => Self::Stopped,
            e @ NetError::Unreachable { .. } => Self::Unreachable(e.to_string()),
            e @ NetError::Refused { .. } => Self::Refused(e.to_string()),
        }
    }
}

/// A pack on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Which pack it is.
    pub pack: PackName,
    /// Its version.
    pub version: Version,
    /// How many puzzles it has.
    pub puzzles: u32,
    /// How much room it takes.
    pub bytes: u64,
    /// The file.
    pub path: PathBuf,
}

/// The folder with the packs. Clones share it.
#[derive(Debug, Clone)]
pub struct Packs(pub(crate) Arc<Inner>);

pub(crate) struct Inner {
    pub(crate) folder: PathBuf,
    key: PublicKey,
    /// Held while a pack is installed or removed.
    pub(crate) changing: Mutex<()>,
    /// How much room the disk has. Tests have disks of their own.
    room: fn(&Path) -> io::Result<u64>,
    /// How long to wait after so many failures in a row.
    pub(crate) pause: fn(u32) -> Duration,
}

impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Packs").field(&self.folder).finish()
    }
}

impl Packs {
    /// The packs in this folder, which needn't exist yet. New ones have to be signed with the other half of `key`.
    pub fn new(folder: PathBuf, key: PublicKey) -> Self {
        Self::with(folder, key, |folder| fs4::available_space(folder), pause)
    }

    pub(crate) fn with(
        folder: PathBuf,
        key: PublicKey,
        room: fn(&Path) -> io::Result<u64>,
        pause: fn(u32) -> Duration,
    ) -> Self {
        Self(Arc::new(Inner {
            folder,
            key,
            changing: Mutex::default(),
            room,
            pause,
        }))
    }

    /// The packs that are ready for use, the smallest first.
    pub fn installed(&self) -> Vec<Installed> {
        PackName::ALL
            .into_iter()
            .filter_map(|pack| {
                let newest = self
                    .files(pack)
                    .filter_map(|(path, rest)| {
                        let version = Version::new(rest.strip_suffix(".sqlite")?)?;
                        Some((version, path))
                    })
                    .max()?;
                let found = Installed::open(pack, newest.0, newest.1);
                if found.is_none() {
                    warn!("{pack} can't be opened");
                }
                found
            })
            .collect()
    }

    /// Asks which packs there are to download.
    ///
    /// # Errors
    /// Fails if the list can't be fetched or trusted.
    pub fn offers(
        &self,
        client: &Client,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<Offer>, PackError> {
        let mut file = Vec::new();
        let answer = client.download(in_release(CATALOGUE), 0, stop, &mut |_, bytes| {
            file.extend_from_slice(bytes);
            file.len() <= MAX_CATALOGUE
        });
        if file.len() > MAX_CATALOGUE {
            return Err(CatalogueError::Form.into());
        }
        let status = answer?.status;
        if status != 200 {
            let reason = format!("GitHub answered with error {status}");
            return Err(PackError::Unreachable(reason));
        }
        Ok(read(&file, &self.0.key)?)
    }

    /// Removes a pack, and what is left of an unfinished download. Waits for one that is being installed.
    ///
    /// # Errors
    /// Fails if a file can't be removed.
    pub fn delete(&self, pack: PackName) -> Result<(), PackError> {
        let _changing = self.lock();
        self.remove_except(pack, &[])
    }

    /// Removes what is left of an unfinished download. Waits for one that is being stopped.
    ///
    /// # Errors
    /// Fails if a file can't be removed.
    pub fn delete_unfinished(&self, pack: PackName) -> Result<(), PackError> {
        let _changing = self.lock();
        let installed = self.installed();
        let kept: Vec<&Path> = installed.iter().map(|i| i.path.as_path()).collect();
        self.remove_except(pack, &kept)
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        let changing = &self.0.changing;
        changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Removes all files of this pack besides these.
    pub(crate) fn remove_except(&self, pack: PackName, kept: &[&Path]) -> Result<(), PackError> {
        for (path, _) in self.files(pack) {
            if !kept.contains(&path.as_path()) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// The files of this pack in the folder, each with its name after that of the pack.
    fn files(&self, pack: PackName) -> impl Iterator<Item = (PathBuf, String)> + use<> {
        let start = format!("{pack}-");
        // Without the folder there are none.
        let entries = fs::read_dir(&self.0.folder).into_iter().flatten().flatten();
        entries.filter_map(move |entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((entry.path(), name.strip_prefix(&start)?.to_owned()))
        })
    }

    /// Makes sure that the disk has room for so many bytes more.
    pub(crate) fn check_room(&self, bytes: u64) -> Result<(), PackError> {
        let room = (self.0.room)(&self.0.folder)?;
        match bytes.saturating_add(STAYS_FREE).checked_sub(room) {
            None | Some(0) => Ok(()),
            Some(missing) => Err(PackError::NoRoom(missing)),
        }
    }
}

impl Installed {
    /// Looks into the file. `None` if it isn't this pack, or in a format that this version doesn't know.
    pub(crate) fn open(pack: PackName, version: Version, path: PathBuf) -> Option<Self> {
        let bytes = fs::metadata(&path).ok()?.len();
        let read = || {
            let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let number = |name| conn.pragma_query_value(None, name, |row| row.get::<_, i32>(0));
            let is_ours = number("application_id")? == APPLICATION_ID
                && number("user_version")? == FORMAT
                && conn
                    .prepare("SELECT 1 FROM pack WHERE name = ?1 AND version = ?2")?
                    .exists([pack.as_str(), version.as_str()])?;
            // They are numbered without gaps, and counting millions of them takes a while.
            let puzzles = "SELECT ifnull(max(number), 0) FROM puzzles";
            let puzzles: u32 = conn.query_row(puzzles, [], |row| row.get(0))?;
            Ok::<_, rusqlite::Error>(is_ours.then_some(puzzles))
        };
        let puzzles = read().ok()??;
        Some(Self {
            pack,
            version,
            puzzles,
            bytes,
            path,
        })
    }
}

/// One of the files that belong to the packs.
pub(crate) fn in_release(name: &str) -> ProjectFile<'_> {
    ProjectFile {
        release: RELEASE,
        name,
    }
}

/// Twice as long each time, from two seconds up to five minutes.
fn pause(failures: u32) -> Duration {
    Duration::from_secs(2_u64.saturating_pow(failures).min(300))
}
