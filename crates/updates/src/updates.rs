//! Looks for updates, brings them and says when to install one.

use std::{
    fmt,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use chesson_identity::NAME;
use chesson_net::{Client, NetError, ProjectFile};
use semver::Version;
use serde_json::Value;
use tracing::{info, warn};

use crate::{
    kept::{Channel, Kept, Ready},
    key::Key,
    offer::Offer,
};

/// The release on GitHub that says what each channel offers.
const RELEASE: &str = "updates";
/// What a channel offers is far shorter.
const MAX_MANIFEST: usize = 1 << 20;
/// What stays free on the disk (NFR-SAFE-02).
const STAYS_FREE: u64 = 1 << 30;
/// In milliseconds, as all times here.
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// How long a start waits for the app that asked for it to be gone.
const PATIENCE: Duration = Duration::from_secs(10);

/// Why there is no update.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The player has the app offline.
    #[error("{NAME} is set to stay offline. Turn that off in Settings to get updates.")]
    Offline,
    /// The player changed the settings meanwhile.
    #[error("The download was stopped.")]
    Stopped,
    /// GitHub can't be reached.
    #[error("The updates can't be reached right now: {0}")]
    Unreachable(String),
    /// What a channel offers can't be read.
    #[error("The list of updates can't be read. Try again later.")]
    Unreadable,
    /// Somebody else made it, or it is damaged.
    #[error("The update is damaged or not from the makers of {NAME}. It was deleted.")]
    NotOurs,
    /// The disk has too little room. Holds the bytes that are missing.
    #[error("There is not enough room on the disk. Free {} MB and try again.", .0.div_ceil(1_000_000))]
    NoRoom(u64),
    /// The app started again, but in the version from before.
    #[error("The installation did not finish.")]
    Unfinished,
    /// The folder can't be read or written.
    #[error("The update can't be stored: {0}")]
    Disk(#[from] io::Error),
}

impl From<NetError> for UpdateError {
    fn from(error: NetError) -> Self {
        match error {
            NetError::Offline => Self::Offline,
            NetError::Stopped => Self::Stopped,
            e => Self::Unreachable(e.to_string()),
        }
    }
}

/// The copy of the app that runs.
#[derive(Debug, Clone)]
pub struct ThisCopy {
    /// Its version.
    pub version: Version,
    /// What an update for it is called, such as `windows-x86_64-nsis`. `None` if it doesn't update itself: a package
    /// manager or a store may do that, or it was built from source.
    pub target: Option<String>,
    /// Who has to have signed an update. Without a key there are none.
    pub key: Option<Key>,
    /// Whether the system asks the player for a password to install an update. Then only the player starts that.
    pub needs_permission: bool,
}

/// Who asks for an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The app itself, from time to time.
    ByItself,
    /// The player, to know whether there is one.
    ToLook,
    /// The player, to have it.
    ToDownload,
}

/// How far an update is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Nobody knows whether there is one.
    None,
    /// There is none. The channel was asked since the app started.
    Newest,
    /// The channel is being asked.
    Looking,
    /// There is one. It isn't downloaded unless the player wants that.
    Available(Version),
    /// It comes.
    Downloading {
        /// Which one.
        version: Version,
        /// The bytes that are here.
        done: u64,
        /// All of them.
        of: u64,
    },
    /// It waits for the app to start again.
    Ready(Version),
}

/// What the player sees of updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Whether this copy of the app can update itself.
    pub is_possible: bool,
    /// Whether the player has to start the installation, because the system asks for a password.
    pub needs_permission: bool,
    /// Whether updates are downloaded without being asked for.
    pub automatic: bool,
    /// Which updates the player gets.
    pub channel: Channel,
    /// How far the next one is.
    pub stage: Stage,
    /// When the channel was asked last.
    pub looked_at: Option<i64>,
    /// Why the last attempt brought nothing.
    pub problem: Option<String>,
    /// The version that couldn't be installed.
    pub failed: Option<Version>,
    /// The version before this one, until the player has seen what is new.
    pub news_since: Option<Version>,
}

/// An update to install now. It was checked, and is checked again by Tauri's updater, which installs it.
#[derive(Clone, PartialEq)]
pub struct Package {
    /// Its version.
    pub version: Version,
    /// What Tauri's updater has to know of it.
    pub manifest: Value,
    /// The file.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for Package {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Package").field(&self.version).finish()
    }
}

/// The updates of this copy of the app. Clones share them.
#[derive(Debug, Clone)]
pub struct Updates(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    folder: PathBuf,
    copy: ThisCopy,
    /// Held while what is kept is read and written.
    kept: Mutex<()>,
    live: Mutex<Live>,
    /// Held while something is downloaded, or removed.
    busy: Mutex<()>,
    /// Counts the changes of the settings. A download from before one ends.
    settings: AtomicU64,
    /// Held as long as the app runs, so that no other start of it installs anything meanwhile.
    running: Mutex<Option<File>>,
}

/// What is only known while the app runs.
#[derive(Debug)]
struct Live {
    stage: Stage,
    problem: Option<String>,
    /// When to look next. At once at first.
    next: i64,
}

impl Updates {
    /// The updates that are kept in this folder, which needn't exist yet.
    pub fn new(folder: PathBuf, copy: ThisCopy) -> Self {
        Self(Arc::new(Inner {
            folder,
            copy,
            kept: Mutex::default(),
            live: Mutex::new(Live {
                stage: Stage::None,
                problem: None,
                next: i64::MIN,
            }),
            busy: Mutex::default(),
            settings: AtomicU64::new(0),
            running: Mutex::default(),
        }))
    }

    /// Begins to use this copy of the app. Call it once, before anything else is done. Returns the update that has to be
    /// installed now. Tell with [`not_installed`](Self::not_installed) if that didn't work. If it did, the app has to
    /// start again.
    pub fn start(&self) -> Option<Package> {
        self.start_with(PATIENCE)
    }

    pub(crate) fn start_with(&self, patience: Duration) -> Option<Package> {
        let package = self.take(patience).unwrap_or_else(|e| {
            warn!("no update is installed: {e}");
            None
        });
        if package.is_none() {
            self.run();
        }
        package
    }

    /// The update to install now, with everyone else kept from doing the same.
    fn take(&self, patience: Duration) -> io::Result<Option<Package>> {
        let this = &self.0.copy;
        let kept = self.change(|kept| {
            // Somebody may go back to an older version. The next update of that is one from there.
            if kept.used.as_ref().is_none_or(|used| *used > this.version) {
                kept.used = Some(this.version.clone());
            }
            // A new player has no use for what is new.
            kept.seen.get_or_insert_with(|| this.version.clone());
        })?;
        let Some(ready) = kept.ready else {
            return Ok(None);
        };
        // Only the start after the button may find the app before it still there.
        let patience = if ready.is_asked {
            patience
        } else {
            Duration::ZERO
        };
        let Some(lock) = self.lock_alone(patience)? else {
            info!("the update waits, because {NAME} is open twice");
            return Ok(None);
        };
        // Who had the lock may have installed it.
        let Some(ready) = self.kept().ready else {
            return Ok(None);
        };
        if ready.version <= this.version {
            info!("the update to {} is installed", this.version);
            self.change(|kept| kept.ready = None)?;
            self.remove_except(None)?;
            return Ok(None);
        }
        if ready.is_tried {
            self.did_not_work(&ready.version, &UpdateError::Unfinished.to_string())?;
            return Ok(None);
        }
        if this.needs_permission && !ready.is_asked {
            return Ok(None);
        }
        let Ok(bytes) = self.checked(&ready) else {
            self.give_up(&ready.version, &UpdateError::NotOurs.to_string())?;
            return Ok(None);
        };
        // Before it is tried, so that a version that can't be installed is not tried at every start.
        self.change(|kept| {
            if let Some(ready) = &mut kept.ready {
                ready.is_tried = true;
            }
        })?;
        *lock_mutex(&self.0.running) = Some(lock);
        info!("installs the update to {}", ready.version);
        Ok(Some(Package {
            version: ready.version,
            manifest: ready.manifest,
            bytes,
        }))
    }

    /// Notes why the update couldn't be installed, and goes on with this version.
    pub fn not_installed(&self, package: &Package, reason: &str) {
        if let Err(e) = self.did_not_work(&package.version, reason) {
            warn!("what became of the update can't be noted: {e}");
        }
        self.run();
    }

    /// Keeps an update that the player has to allow, because they may just have closed the window that asks for the
    /// password. Any other is removed.
    fn did_not_work(&self, version: &Version, reason: &str) -> io::Result<()> {
        if !self.0.copy.needs_permission {
            return self.give_up(version, reason);
        }
        warn!("the update to {version} was not installed: {reason}");
        lock_mutex(&self.0.live).problem = Some(reason.to_owned());
        self.change(|kept| {
            if let Some(ready) = &mut kept.ready {
                ready.is_tried = false;
                ready.is_asked = false;
            }
        })
        .map(drop)
    }

    /// Waits this long until no other start of the app runs or installs an update. `None` if one still does.
    fn lock_alone(&self, patience: Duration) -> io::Result<Option<File>> {
        let lock = self.lock()?;
        let until = Instant::now() + patience;
        loop {
            match lock.try_lock() {
                Err(TryLockError::WouldBlock) if Instant::now() >= until => return Ok(None),
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(50)),
                // Some network drives have no locks.
                Err(TryLockError::Error(e)) if e.kind() != io::ErrorKind::Unsupported => {
                    return Err(e);
                }
                _ => return Ok(Some(lock)),
            }
        }
    }

    /// Tells other starts of the app that this one runs. Waits for one that is installing an update.
    fn run(&self) {
        let mut running = lock_mutex(&self.0.running);
        *running = None;
        let held = self
            .lock()
            .and_then(|lock| lock.lock_shared().map(|()| lock));
        match held {
            Ok(lock) => *running = Some(lock),
            Err(e) => warn!("another start of the app can't see that this one runs: {e}"),
        }
    }

    fn lock(&self) -> io::Result<File> {
        fs::create_dir_all(&self.0.folder)?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.folder.join("lock"))
    }

    /// Removes an update that can't be installed. It isn't downloaded again by itself.
    fn give_up(&self, version: &Version, reason: &str) -> io::Result<()> {
        warn!("the update to {version} was not installed: {reason}");
        self.change(|kept| {
            kept.ready = None;
            kept.failed = Some(version.clone());
        })?;
        self.remove_except(None)
    }

    /// The version that used the library before, if this one is newer. The library is backed up then, before this one
    /// opens it (UF-15). Not if somebody went back to an older version, because that needs the backup that is there.
    pub fn updated_from(&self) -> Option<Version> {
        self.kept().used.filter(|used| *used < self.0.copy.version)
    }

    /// Notes that this version uses the library now.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn use_library(&self) -> io::Result<()> {
        let version = &self.0.copy.version;
        self.change(|kept| kept.used = Some(version.clone()))
            .map(drop)
    }

    /// Notes that the player has seen what is new.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn news_seen(&self) -> io::Result<()> {
        let version = &self.0.copy.version;
        self.change(|kept| kept.seen = Some(version.clone()))
            .map(drop)
    }

    /// What the player sees.
    pub fn state(&self) -> State {
        let kept = self.kept();
        let copy = &self.0.copy;
        let live = lock_mutex(&self.0.live);
        let stage = match (&live.stage, &kept.ready) {
            (Stage::None, Some(ready)) if ready.version > copy.version => {
                Stage::Ready(ready.version.clone())
            }
            (stage, _) => stage.clone(),
        };
        State {
            is_possible: copy.target.is_some() && copy.key.is_some(),
            needs_permission: copy.needs_permission,
            automatic: kept.automatic,
            channel: self.channel(&kept),
            stage,
            looked_at: kept.looked_at,
            problem: live.problem.clone(),
            // The player may have installed it by hand.
            failed: kept.failed.filter(|failed| *failed > copy.version),
            news_since: kept.seen.filter(|seen| *seen < copy.version),
        }
    }

    /// Before version 1 there is nothing but test versions, so those who use one get the next one.
    fn channel(&self, kept: &Kept) -> Channel {
        kept.channel.unwrap_or(if self.0.copy.version.major == 0 {
            Channel::Beta
        } else {
            Channel::Stable
        })
    }

    /// Turns the updates on or off that come without being asked for. Off, what was downloaded is deleted.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn set_automatic(&self, automatic: bool) -> io::Result<()> {
        self.set(|kept| {
            kept.automatic = automatic;
            if !automatic {
                kept.ready = None;
            }
        })
    }

    /// Chooses which updates come. One from the other channel is deleted.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn set_channel(&self, channel: Channel) -> io::Result<()> {
        self.set(|kept| {
            kept.channel = Some(channel);
            kept.ready = None;
        })
    }

    /// Ends what is under way, changes a setting and looks again soon.
    fn set(&self, change: impl FnOnce(&mut Kept)) -> io::Result<()> {
        self.0.settings.fetch_add(1, Ordering::SeqCst);
        let _alone = lock_mutex(&self.0.busy);
        let kept = self.change(change)?;
        {
            let mut live = lock_mutex(&self.0.live);
            live.stage = Stage::None;
            live.problem = None;
            live.next = i64::MIN;
        }
        if kept.ready.is_none() {
            self.remove_except(None)?;
        }
        Ok(())
    }

    /// Has the next start install the update that is ready. Returns whether there is one.
    ///
    /// # Errors
    /// Fails if that can't be written.
    pub fn install_at_next_start(&self) -> io::Result<bool> {
        let kept = self.change(|kept| {
            if let Some(ready) = &mut kept.ready {
                ready.is_asked = true;
            }
        })?;
        Ok(kept.ready.is_some())
    }

    /// Whether it is time to look for an update without being asked: at the start and then once a day (UF-15), or an hour
    /// after a try that failed.
    pub fn is_due(&self, now: i64) -> bool {
        let next = lock_mutex(&self.0.live).next;
        // A clock that was set back would keep updates away for as long.
        self.kept().automatic && self.is_possible() && (now >= next || next - now > DAY)
    }

    fn is_possible(&self) -> bool {
        self.0.copy.target.is_some() && self.0.copy.key.is_some()
    }

    /// Asks the channel for an update, and brings it if that is wanted. What came is checked and waits for the next start.
    /// [`state`](Self::state) tells how it goes, and `on_change` is called whenever that changes.
    pub fn look(&self, asked: Asked, client: &Client, now: i64, on_change: &dyn Fn()) {
        let Ok(_alone) = self.0.busy.try_lock() else {
            // It is being looked for already.
            return;
        };
        // Before anything that a change of the settings would make wrong.
        let settings = self.0.settings.load(Ordering::SeqCst);
        if !self.is_possible() || (asked == Asked::ByItself && !self.kept().automatic) {
            return;
        }
        self.set_stage(Stage::Looking, on_change);
        let found = self.find(asked, client, now, settings, on_change);
        let mut live = lock_mutex(&self.0.live);
        live.next = now + if found.is_ok() { DAY } else { HOUR };
        (live.stage, live.problem) = match found {
            Ok(stage) => (stage, None),
            // The player knows, or did it. Later it goes on at once.
            Err(UpdateError::Offline | UpdateError::Stopped) if asked == Asked::ByItself => {
                live.next = i64::MIN;
                (Stage::None, None)
            }
            Err(e) => {
                warn!("no update: {e}");
                (Stage::None, Some(e.to_string()))
            }
        };
        drop(live);
        on_change();
    }

    fn set_stage(&self, stage: Stage, on_change: &dyn Fn()) {
        let mut live = lock_mutex(&self.0.live);
        live.stage = stage;
        live.problem = None;
        drop(live);
        on_change();
    }

    fn find(
        &self,
        asked: Asked,
        client: &Client,
        now: i64,
        settings: u64,
        on_change: &dyn Fn(),
    ) -> Result<Stage, UpdateError> {
        let stop = || self.0.settings.load(Ordering::SeqCst) != settings;
        let newest = self.newest(client, &stop)?;
        let kept = self.change(|kept| {
            kept.looked_at = Some(now);
            // One that is no longer offered was taken back.
            let is_offered = |ready: &Ready| {
                newest.as_ref().is_some_and(|offer| {
                    offer.version == ready.version && offer.signature == ready.signature
                })
            };
            kept.ready = kept.ready.take().filter(is_offered);
        })?;
        let Some(offer) = newest else {
            self.remove_except(None)?;
            return Ok(Stage::Newest);
        };
        if kept.ready.is_some() {
            return Ok(Stage::None);
        }
        let is_wanted = match asked {
            Asked::ByItself => kept.failed.as_ref() != Some(&offer.version),
            Asked::ToLook => kept.automatic,
            Asked::ToDownload => true,
        };
        if !is_wanted {
            return Ok(Stage::Available(offer.version));
        }
        match self.bring(&offer, client, &stop, on_change) {
            Err(UpdateError::NotOurs) => {
                self.give_up(&offer.version, &UpdateError::NotOurs.to_string())?;
                Err(UpdateError::NotOurs)
            }
            brought => brought.map(|()| Stage::None),
        }
    }

    /// The newest version that the player's channel has for this copy, if it is newer than this one. Those with test
    /// versions also get what is stable, once that is newer.
    fn newest(
        &self,
        client: &Client,
        stop: &dyn Fn() -> bool,
    ) -> Result<Option<Offer>, UpdateError> {
        let files: &[&str] = match self.channel(&self.kept()) {
            Channel::Stable => &["stable.json"],
            Channel::Beta => &["stable.json", "beta.json"],
        };
        let target = self.0.copy.target.as_deref().unwrap_or_default();
        let mut newest: Option<Offer> = None;
        for name in files {
            let mut text = Vec::new();
            let file = ProjectFile {
                release: RELEASE,
                name,
            };
            let answer = client.download(file, 0, stop, &mut |_, bytes| {
                text.extend_from_slice(bytes);
                text.len() <= MAX_MANIFEST
            });
            if text.len() > MAX_MANIFEST {
                return Err(UpdateError::Unreadable);
            }
            match answer?.status {
                200 => {}
                // The channel has had nothing yet.
                404 => continue,
                status => return Err(wrong_status(status)),
            }
            let offer = Offer::read(&text, target).map_err(|_| UpdateError::Unreadable)?;
            let is_newer = |offer: &Offer| {
                offer.version > self.0.copy.version
                    && newest.as_ref().is_none_or(|n| offer.version > n.version)
            };
            newest = offer.filter(is_newer).or(newest);
        }
        Ok(newest)
    }

    /// Downloads the package and checks it. Goes on with what is here of it.
    fn bring(
        &self,
        offer: &Offer,
        client: &Client,
        stop: &dyn Fn() -> bool,
        on_change: &dyn Fn(),
    ) -> Result<(), UpdateError> {
        fs::create_dir_all(&self.0.folder)?;
        let path = self.package(&offer.version);
        self.remove_except(Some(&path))?;
        let here = fs::metadata(&path).map_or(0, |file| file.len());
        let room = fs4::available_space(&self.0.folder)?;
        let needed = offer.size.saturating_sub(here).saturating_add(STAYS_FREE);
        if let Some(missing @ 1..) = needed.checked_sub(room) {
            return Err(UpdateError::NoRoom(missing));
        }
        self.download(offer, &path, client, stop, on_change)?;
        let ready = Ready {
            version: offer.version.clone(),
            signature: offer.signature.clone(),
            manifest: offer.manifest.clone(),
            is_asked: false,
            is_tried: false,
        };
        if here > 0 && self.checked(&ready).is_err() {
            // The part that was here may be of a package that was replaced since.
            fs::remove_file(&path)?;
            self.download(offer, &path, client, stop, on_change)?;
        }
        self.checked(&ready)?;
        info!("the update to {} is ready", offer.version);
        self.change(|kept| {
            kept.ready = Some(ready);
            kept.failed = None;
        })?;
        Ok(())
    }

    fn download(
        &self,
        offer: &Offer,
        path: &Path,
        client: &Client,
        stop: &dyn Fn() -> bool,
        on_change: &dyn Fn(),
    ) -> Result<(), UpdateError> {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        let mut done = file.seek(SeekFrom::End(0))?;
        if done > offer.size {
            file.set_len(0)?;
            done = file.seek(SeekFrom::Start(0))?;
        }
        let mut last_told = None;
        while done < offer.size {
            let before = done;
            let mut failure = None;
            let mut write = |at: u64, bytes: &[u8]| {
                if at != done {
                    // The server starts from the beginning.
                    file.set_len(at)?;
                    done = file.seek(SeekFrom::Start(at))?;
                }
                // More than was promised makes the check fail later.
                let room = usize::try_from(offer.size - done).unwrap_or(usize::MAX);
                let bytes = &bytes[..bytes.len().min(room)];
                file.write_all(bytes)?;
                done += bytes.len() as u64;
                // Not for each piece, because the page can't show the difference.
                let percent = done.saturating_mul(100) / offer.size;
                if last_told.replace(percent) != Some(percent) {
                    let stage = Stage::Downloading {
                        version: offer.version.clone(),
                        done,
                        of: offer.size,
                    };
                    self.set_stage(stage, on_change);
                }
                Ok::<_, io::Error>(done < offer.size)
            };
            let answer = client.download(offer.file(), before, stop, &mut |at, bytes| {
                write(at, bytes).unwrap_or_else(|e| {
                    failure = Some(e);
                    false
                })
            });
            if let Some(e) = failure {
                return Err(e.into());
            }
            if done == offer.size {
                break;
            }
            match answer {
                Ok(answer) if !matches!(answer.status, 200 | 206) => {
                    return Err(wrong_status(answer.status));
                }
                // As long as something comes, it is worth another try.
                Ok(_) | Err(NetError::Unreachable { .. }) if done > before => {}
                Ok(_) => return Err(UpdateError::Unreachable("it sent too little".to_owned())),
                Err(e) => return Err(e.into()),
            }
        }
        file.sync_all()?;
        Ok(())
    }

    /// The package, if it was signed by the makers of the app as this version.
    fn checked(&self, ready: &Ready) -> Result<Vec<u8>, UpdateError> {
        let bytes = fs::read(self.package(&ready.version))?;
        match &self.0.copy.key {
            Some(key) if key.has_signed(&bytes, &ready.signature, &ready.version) => Ok(bytes),
            _ => Err(UpdateError::NotOurs),
        }
    }

    fn package(&self, version: &Version) -> PathBuf {
        self.0.folder.join(format!("{version}.package"))
    }

    /// Removes the packages, except this one.
    fn remove_except(&self, except: Option<&Path>) -> io::Result<()> {
        // Without the folder there are none.
        for entry in fs::read_dir(&self.0.folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|end| end == "package") && Some(&*path) != except {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn file(&self) -> PathBuf {
        self.0.folder.join("updates.json")
    }

    fn kept(&self) -> Kept {
        let _reading = lock_mutex(&self.0.kept);
        Kept::read(&self.file())
    }

    /// Returns what is kept from now on.
    fn change(&self, change: impl FnOnce(&mut Kept)) -> io::Result<Kept> {
        let _writing = lock_mutex(&self.0.kept);
        let before = Kept::read(&self.file());
        let mut kept = before.clone();
        change(&mut kept);
        if kept != before {
            kept.write(&self.file())?;
        }
        Ok(kept)
    }
}

fn wrong_status(status: u16) -> UpdateError {
    UpdateError::Unreachable(format!("GitHub answered with error {status}"))
}

fn lock_mutex<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
