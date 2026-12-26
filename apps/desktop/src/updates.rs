//! Updates of the app (FR-LIC-05, FR-LIC-06): the commands of their settings, the look for one from time to time, and
//! installing the one that waits when the app starts (ADR 0036).
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

use chesson_net::Client;
use chesson_updates::{Asked, Channel, Key, Stage, State, ThisCopy, Updates, Version};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{
    AppHandle, Manager, Runtime,
    ipc::Channel as Listener,
    plugin::{Builder, TauriPlugin},
};

use crate::{
    backup::now,
    commands::{AppError, run_blocking},
    library::Library,
    watch::{Page, Waker, follow, lock},
};

/// How often the app looks whether it is time to ask for an update.
const LOOK_EVERY: Duration = Duration::from_mins(10);
/// The same while it is time, but the app is offline. Also how long that waits after the start.
const RETRY_EVERY: Duration = Duration::from_secs(20);

/// The updates, and who is told of them.
pub(crate) struct Updating(Arc<Inner>);

struct Inner {
    updates: Updates,
    page: Page<UpdateStateDto>,
    changed: Waker,
    /// Woken when a setting has changed.
    settings_changed: Waker,
    /// Until [`Updating::keep_current`] takes it.
    settings_wakes: Mutex<Option<Receiver<()>>>,
    client: OnceLock<Client>,
}

impl Updating {
    fn new(updates: Updates) -> Self {
        let (changed, wakes) = Waker::new();
        let (settings_changed, settings_wakes) = Waker::new();
        let inner = Arc::new(Inner {
            updates,
            page: Page::default(),
            changed,
            settings_changed,
            settings_wakes: Mutex::new(Some(settings_wakes)),
            client: OnceLock::new(),
        });
        follow(wakes, Arc::downgrade(&inner), |inner| {
            inner.page.tell(inner.updates.state().into());
        });
        Self(inner)
    }

    /// The updates, if an older version of the app used the library before this one.
    pub(crate) fn if_updated(&self) -> Option<Updates> {
        let updates = &self.0.updates;
        let before = updates.updated_from()?;
        tracing::info!("version {before} used the library before");
        Some(updates.clone())
    }

    /// Looks for updates with this client from now on, as long as the app runs.
    pub(crate) fn keep_current(&self, client: Client) {
        let Some(wakes) = lock(&self.0.settings_wakes).take() else {
            return;
        };
        let client = self.0.client.get_or_init(|| client).clone();
        let inner = Arc::downgrade(&self.0);
        thread::spawn(move || {
            let mut pause = RETRY_EVERY;
            while !matches!(
                wakes.recv_timeout(pause),
                Err(RecvTimeoutError::Disconnected)
            ) && let Some(inner) = inner.upgrade()
            {
                let mut is_due = inner.updates.is_due(now());
                if is_due && !client.is_offline() {
                    inner.look(Asked::ByItself);
                    is_due = inner.updates.is_due(now());
                }
                pause = if is_due { RETRY_EVERY } else { LOOK_EVERY };
            }
        });
    }
}

impl Inner {
    fn look(&self, asked: Asked) {
        if let Some(client) = self.client.get() {
            let changed = || self.changed.wake();
            self.updates.look(asked, client, now(), &changed);
        }
    }

    /// Changes a setting, and tells the page.
    fn set(&self, change: impl FnOnce(&Updates) -> std::io::Result<()>) -> Result<(), AppError> {
        let changed = change(&self.updates);
        self.changed.wake();
        self.settings_changed.wake();
        changed.map_err(|e| not_noted(&e))
    }
}

fn not_noted(e: &std::io::Error) -> AppError {
    AppError::Internal(format!("The settings of the updates can't be saved: {e}"))
}

/// Installs the update that waits, if there is one, and starts the app again. A plugin, because Tauri runs those before
/// it opens the window, and nothing uses the app's files yet.
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("updates")
        .setup(|app, _| {
            let folder = app.path().app_local_data_dir()?.join("updates");
            let copy = this_copy(app)?;
            #[cfg(desktop)]
            let target = copy.target.clone().unwrap_or_default();
            let updates = Updates::new(folder, copy);
            #[cfg(desktop)]
            if let Some(package) = updates.start() {
                match install(app, target, &package) {
                    Ok(()) => app.restart(),
                    Err(e) => updates.not_installed(&package, &e.to_string()),
                }
            }
            #[cfg(mobile)]
            let _ = updates.start();
            app.manage(Updating::new(updates));
            Ok(())
        })
        .build()
}

/// What kind of copy of the app this is.
fn this_copy<R: Runtime>(app: &AppHandle<R>) -> Result<ThisCopy, Box<dyn std::error::Error>> {
    let config = app.config().plugins.0.get("updater");
    let key = config.and_then(|config| Key::new(config.get("pubkey")?.as_str()?));
    let (target, needs_permission) = target(app)?.unzip();
    Ok(ThisCopy {
        version: Version::parse(env!("CARGO_PKG_VERSION"))?,
        target,
        key,
        needs_permission: needs_permission.unwrap_or_default(),
    })
}

/// What an update for this copy is called, and whether the system asks for a password to install one. `None` if an
/// installer of ours didn't put the app where it is.
#[cfg(desktop)]
fn target<R: Runtime>(app: &AppHandle<R>) -> std::io::Result<Option<(String, bool)>> {
    use tauri::utils::{config::BundleType, platform::bundle_type};

    let program = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    let runs_as_image = app.env().appimage.is_some();
    #[cfg(not(target_os = "linux"))]
    let runs_as_image = {
        let _ = app;
        false
    };
    // Others may have unpacked it, and then the package manager knows nothing of it.
    let is_the_systems = program.starts_with("/usr");
    let (kind, is_installed, needs_permission) = match bundle_type() {
        Some(BundleType::Nsis) => ("nsis", true, false),
        Some(BundleType::Msi) => ("msi", true, true),
        Some(BundleType::App) => {
            let bundle = program
                .ancestors()
                .find(|folder| folder.ends_with("Contents/MacOS"))
                .and_then(|folder| folder.ancestors().nth(2));
            ("app", bundle.is_some(), !bundle.is_some_and(may_replace))
        }
        Some(BundleType::AppImage) => ("appimage", runs_as_image, false),
        Some(BundleType::Deb) => ("deb", is_the_systems, true),
        Some(BundleType::Rpm) => ("rpm", is_the_systems, true),
        _ => return Ok(None),
    };
    Ok(tauri_plugin_updater::target()
        .filter(|_| is_installed)
        .map(|system| (format!("{system}-{kind}"), needs_permission)))
}

/// Whether this user may put another app in the place of this one. The system asks for an administrator's password if
/// not, for example because an administrator put it into the folder for all users.
#[cfg(target_os = "macos")]
fn may_replace(bundle: &std::path::Path) -> bool {
    use rustix::fs::{Access, access};

    [Some(bundle), bundle.parent()]
        .into_iter()
        .flatten()
        .all(|folder| access(folder, Access::WRITE_OK).is_ok())
}

/// Only a Mac has bundles.
#[cfg(all(desktop, not(target_os = "macos")))]
fn may_replace(_: &std::path::Path) -> bool {
    true
}

/// The stores update the app on phones.
#[cfg(mobile)]
#[allow(clippy::unnecessary_wraps, reason = "it is the same on a computer")]
fn target<R: Runtime>(_: &AppHandle<R>) -> std::io::Result<Option<(String, bool)>> {
    Ok(None)
}

/// Installs the package. On Windows the app ends here, and the installer starts the new one.
#[cfg(desktop)]
fn install<R: Runtime>(
    app: &AppHandle<R>,
    target: String,
    package: &chesson_updates::Package,
) -> Result<(), Box<dyn std::error::Error>> {
    use tauri_plugin_updater::UpdaterExt;

    let update = app
        .updater_builder()
        .target(target)
        // It must have one, but asks it for nothing: chesson-net has brought everything.
        .endpoints(vec![chesson_identity::REPOSITORY.parse()?])?
        .build()?
        .restore_update(package.manifest.clone())?
        .ok_or("this version isn't newer")?;
    Ok(update.install(&package.bytes)?)
}

/// Which updates the player gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum UpdateChannelDto {
    /// Versions that others have tried for a while.
    Stable,
    /// Every version as soon as it is there.
    Beta,
}

impl From<Channel> for UpdateChannelDto {
    fn from(channel: Channel) -> Self {
        match channel {
            Channel::Stable => Self::Stable,
            Channel::Beta => Self::Beta,
        }
    }
}

impl From<UpdateChannelDto> for Channel {
    fn from(channel: UpdateChannelDto) -> Self {
        match channel {
            UpdateChannelDto::Stable => Self::Stable,
            UpdateChannelDto::Beta => Self::Beta,
        }
    }
}

/// How far the next update is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum UpdateStageDto {
    /// Nobody knows whether there is one.
    None,
    /// There is none. The channel was asked since the app started.
    Newest,
    /// Somebody looks.
    Looking,
    /// There is one, but it only comes if the player wants it.
    Available { version: String },
    /// It is being downloaded.
    Downloading { version: String, percent: u8 },
    /// It is installed when the app starts again.
    Ready { version: String },
}

impl From<Stage> for UpdateStageDto {
    fn from(stage: Stage) -> Self {
        match stage {
            Stage::None => Self::None,
            Stage::Newest => Self::Newest,
            Stage::Looking => Self::Looking,
            Stage::Available(version) => Self::Available {
                version: version.to_string(),
            },
            Stage::Downloading { version, done, of } => Self::Downloading {
                version: version.to_string(),
                percent: u8::try_from(done.saturating_mul(100) / of.max(1)).unwrap_or(100),
            },
            Stage::Ready(version) => Self::Ready {
                version: version.to_string(),
            },
        }
    }
}

/// What the player sees of updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStateDto {
    /// Whether this copy of the app can update itself.
    is_possible: bool,
    /// Whether the system asks for a password to install one. Then the player has to start that.
    needs_permission: bool,
    /// Whether updates come without being asked for.
    automatic: bool,
    channel: UpdateChannelDto,
    stage: UpdateStageDto,
    /// When the app looked last, in milliseconds of Unix time.
    #[specta(type = Option<specta_typescript::Number>)]
    looked_at: Option<i64>,
    /// Why the last attempt brought nothing.
    problem: Option<String>,
    /// The version that couldn't be installed.
    failed: Option<String>,
    /// The version before this one, until the player has seen what is new.
    news_since: Option<String>,
}

impl From<State> for UpdateStateDto {
    fn from(state: State) -> Self {
        Self {
            is_possible: state.is_possible,
            needs_permission: state.needs_permission,
            automatic: state.automatic,
            channel: state.channel.into(),
            stage: state.stage.into(),
            looked_at: state.looked_at,
            problem: state.problem,
            failed: state.failed.map(|version| version.to_string()),
            news_since: state.news_since.map(|version| version.to_string()),
        }
    }
}

/// Sends the state of the updates to the page, now and whenever it changes. Replaces the page that listened before.
#[tauri::command]
pub(crate) fn watch_updates(
    updating: tauri::State<'_, Updating>,
    events: Listener<UpdateStateDto>,
) {
    updating.0.page.listen(events);
    updating.0.changed.wake();
}

/// Has updates come without being asked for, or not (FR-LIC-06).
#[tauri::command]
pub(crate) async fn set_automatic_updates(
    updating: tauri::State<'_, Updating>,
    automatic: bool,
) -> Result<(), AppError> {
    let inner = Arc::clone(&updating.0);
    run_blocking(move || inner.set(|updates| updates.set_automatic(automatic))).await?
}

/// Chooses which updates come (FR-LIC-05).
#[tauri::command]
pub(crate) async fn set_update_channel(
    updating: tauri::State<'_, Updating>,
    channel: UpdateChannelDto,
) -> Result<(), AppError> {
    let inner = Arc::clone(&updating.0);
    run_blocking(move || inner.set(|updates| updates.set_channel(channel.into()))).await?
}

/// Looks for an update now. `download` brings it even if updates don't come by themselves.
#[tauri::command]
pub(crate) async fn look_for_update(
    updating: tauri::State<'_, Updating>,
    download: bool,
) -> Result<(), AppError> {
    let inner = Arc::clone(&updating.0);
    let asked = if download {
        Asked::ToDownload
    } else {
        Asked::ToLook
    };
    run_blocking(move || inner.look(asked)).await
}

/// Starts the app again, which installs the update that is ready. Returns whether it does: the update may be gone.
#[tauri::command]
pub(crate) async fn restart_to_update<R: Runtime>(app: AppHandle<R>) -> Result<bool, AppError> {
    let handle = app.clone();
    let is_ready = run_blocking(move || {
        // The app ends after this, so a file that is being saved has to be complete.
        let library: tauri::State<'_, Library> = handle.state();
        let _saving = library.care.saving();
        let updating: tauri::State<'_, Updating> = handle.state();
        updating.0.updates.install_at_next_start()
    })
    .await?
    .map_err(|e| not_noted(&e))?;
    if is_ready {
        app.request_restart();
    }
    Ok(is_ready)
}

/// Notes that the player has seen what is new in this version.
#[tauri::command]
pub(crate) async fn news_seen(updating: tauri::State<'_, Updating>) -> Result<(), AppError> {
    let inner = Arc::clone(&updating.0);
    run_blocking(move || inner.set(Updates::news_seen)).await?
}

#[cfg(test)]
mod tests {
    use std::{path::Path, sync::mpsc, time::Instant};

    use chesson_updates::testing::Shop;
    use serde_json::{Value, json};
    use tauri::{
        App,
        async_runtime::block_on,
        ipc::InvokeResponseBody,
        test::{MockRuntime, mock_app},
    };

    use super::*;

    fn start(shop: &Shop, folder: &Path) -> App<MockRuntime> {
        let app = mock_app();
        let updates = Updates::new(folder.to_owned(), shop.copy("0.1.0"));
        assert!(updates.start().is_none());
        app.manage(Updating::new(updates));
        app
    }

    fn listen(app: &App<MockRuntime>) -> mpsc::Receiver<Value> {
        let (sender, events) = mpsc::channel();
        let page = Listener::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        watch_updates(app.state(), page);
        events
    }

    /// Waits for a state with this stage.
    fn wait_for(events: &mpsc::Receiver<Value>, expected: &Value) -> Value {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let state = events.recv_timeout(left).unwrap();
            if state["stage"] == *expected {
                return state;
            }
        }
    }

    // Verifies: FR-LIC-05, FR-LIC-06, UF-15
    #[test]
    fn the_page_follows_an_update() {
        let shop = Shop::new();
        shop.offer(Channel::Beta, "0.2.0", b"the new app");
        let folder = tempfile::tempdir().unwrap();
        let app = start(&shop, folder.path());
        let events = listen(&app);
        let state = wait_for(&events, &json!({ "kind": "none" }));
        assert_eq!(state["isPossible"], true);
        assert_eq!(state["automatic"], true);
        assert_eq!(state["channel"], "beta");

        // Turned off, it only comes when the player asks.
        block_on(set_automatic_updates(app.state(), false)).unwrap();
        let updating = app.state::<Updating>();
        updating.keep_current(shop.server.client_for_files());
        block_on(look_for_update(app.state(), false)).unwrap();
        let available = json!({ "kind": "available", "version": "0.2.0" });
        assert_eq!(wait_for(&events, &available)["automatic"], false);
        block_on(look_for_update(app.state(), true)).unwrap();
        let ready = json!({ "kind": "ready", "version": "0.2.0" });
        wait_for(&events, &ready);

        // Back on, the setting itself has the app look, and the other channel has nothing.
        block_on(set_update_channel(app.state(), UpdateChannelDto::Stable)).unwrap();
        block_on(set_automatic_updates(app.state(), true)).unwrap();
        shop.offer(Channel::Stable, "0.3.0", b"the newest app");
        block_on(set_update_channel(app.state(), UpdateChannelDto::Stable)).unwrap();
        wait_for(&events, &json!({ "kind": "ready", "version": "0.3.0" }));
    }

    #[test]
    fn a_build_from_source_does_not_update_itself() {
        let app = mock_app();
        let copy = this_copy(app.handle()).unwrap();
        assert_eq!(copy.target, None);
        assert_eq!(copy.version.to_string(), env!("CARGO_PKG_VERSION"));
    }

    /// Once there is a key, it must be one that works. An empty one means that there is none yet.
    // Verifies: NFR-SEC-04
    #[test]
    fn the_key_for_updates_can_be_read() {
        let config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let key = config["plugins"]["updater"]["pubkey"].as_str().unwrap();
        assert!(key.is_empty() || Key::new(key).is_some());
    }
}
