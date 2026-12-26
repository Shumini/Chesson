use std::{
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

use chesson_net::testing::Reply;
use tempfile::TempDir;

use super::*;
use crate::testing::{Shop, TARGET};

const NOW: i64 = 1_800_000_000_000;

/// A copy of the app with its folder.
struct App {
    updates: Updates,
    folder: TempDir,
}

/// The first start of version 0.1.0.
fn install(shop: &Shop) -> App {
    let folder = tempfile::tempdir().unwrap();
    let updates = start(shop.copy("0.1.0"), folder.path());
    App { updates, folder }
}

/// A start with nothing to install.
fn start(copy: ThisCopy, folder: &Path) -> Updates {
    let updates = Updates::new(folder.to_owned(), copy);
    assert_eq!(updates.start_with(Duration::ZERO), None);
    updates
}

impl App {
    /// Ends the app, and starts this copy in its place.
    fn again(self, copy: ThisCopy) -> (Self, Option<Package>) {
        let Self { updates, folder } = self;
        drop(updates);
        let updates = Updates::new(folder.path().to_owned(), copy);
        let package = updates.start_with(Duration::ZERO);
        (Self { updates, folder }, package)
    }

    fn look(&self, asked: Asked, shop: &Shop) -> State {
        let client = shop.server.client_for_files();
        self.updates.look(asked, &client, NOW, &|| {});
        self.updates.state()
    }

    fn packages(&self) -> usize {
        let files = fs::read_dir(self.folder.path())
            .unwrap()
            .map(Result::unwrap);
        files
            .filter(|file| file.path().extension().is_some_and(|end| end == "package"))
            .count()
    }
}

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn ready(text: &str) -> Stage {
    Stage::Ready(version(text))
}

// Verifies: FR-LIC-05, UF-15
#[test]
fn an_update_is_downloaded_and_installed_by_the_next_start() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    assert!(app.updates.is_due(NOW));
    let state = app.look(Asked::ByItself, &shop);
    assert_eq!(state.stage, ready("0.2.0"));
    assert_eq!((state.looked_at, state.problem), (Some(NOW), None));
    assert!(!app.updates.is_due(NOW + DAY - 1));
    assert!(app.updates.is_due(NOW + DAY));

    let (app, package) = app.again(shop.copy("0.1.0"));
    let package = package.unwrap();
    assert_eq!(package.version, version("0.2.0"));
    assert_eq!(package.bytes, b"the new app");
    assert!(package.manifest["platforms"][TARGET]["url"].is_string());

    let (app, package) = app.again(shop.copy("0.2.0"));
    assert_eq!(package, None);
    assert_eq!(app.packages(), 0);
    assert_eq!(app.look(Asked::ByItself, &shop).stage, Stage::Newest);
}

// Verifies: FR-LIC-05, UF-15
#[test]
fn a_tampered_update_is_deleted_and_never_installed() {
    let shop = Shop::new();
    let signature = shop.sign(b"the new app", "0.2.0");
    shop.offer_signed(Channel::Beta, "0.2.0", b"the bad app", &signature);
    let app = install(&shop);
    let state = app.look(Asked::ByItself, &shop);
    assert_eq!(state.stage, Stage::None);
    assert!(state.problem.unwrap().contains("not from the makers"));
    assert_eq!(state.failed, Some(version("0.2.0")));
    assert_eq!(app.packages(), 0);
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package, None);
    // It isn't downloaded every time.
    let asked = shop.asked_for().len();
    let state = app.look(Asked::ByItself, &shop);
    assert_eq!(state.stage, Stage::Available(version("0.2.0")));
    assert_eq!(shop.asked_for().len(), asked + 2);

    // Or it is changed on this computer, after it was checked.
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    fs::write(app.folder.path().join("0.2.0.package"), "the bad app").unwrap();
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package, None);
    assert_eq!(app.packages(), 0);
}

// Verifies: FR-LIC-05
#[test]
fn an_update_needs_the_key_of_the_app_and_its_own_version() {
    let (shop, other) = (Shop::new(), Shop::new());
    let app = install(&shop);
    // An old version with its real signature, offered as a new one.
    let old = shop.sign(b"an old app", "0.0.9");
    for signature in [old, other.sign(b"an old app", "0.2.0"), String::new()] {
        shop.offer_signed(Channel::Beta, "0.2.0", b"an old app", &signature);
        let state = app.look(Asked::ToDownload, &shop);
        assert_eq!(state.stage, Stage::None);
        assert!(state.problem.is_some());
    }
    assert_eq!(app.packages(), 0);
}

// Verifies: FR-LIC-06
#[test]
fn with_updates_off_nothing_is_asked_for_or_downloaded() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    app.updates.set_automatic(false).unwrap();
    assert!(!app.updates.is_due(i64::MAX));
    assert_eq!(app.look(Asked::ByItself, &shop).stage, Stage::None);
    assert_eq!(shop.asked_for(), [""; 0]);
    let (app, _) = app.again(shop.copy("0.1.0"));
    assert!(!app.updates.is_due(NOW));

    // The player can still look, and have it if they want.
    let state = app.look(Asked::ToLook, &shop);
    assert_eq!(state.stage, Stage::Available(version("0.2.0")));
    assert_eq!(
        shop.asked_for(),
        ["updates/stable.json", "updates/beta.json"]
    );
    assert_eq!(app.look(Asked::ToDownload, &shop).stage, ready("0.2.0"));
}

// Verifies: FR-LIC-06
#[test]
fn turning_updates_off_deletes_the_one_that_waits() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    app.updates.set_automatic(false).unwrap();
    assert_eq!(app.updates.state().stage, Stage::None);
    assert_eq!(app.packages(), 0);
    let (_, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package, None);
}

// Verifies: FR-LIC-06
#[test]
fn turning_updates_off_ends_a_download() {
    let folder = tempfile::tempdir().unwrap();
    let shop = Shop::with(Box::new(|request, reply| {
        // The connection breaks off after a few bytes, again and again.
        if request.path.contains("/app_") {
            let left = reply.body.len();
            let few = Reply::new(reply.status, &reply.body[..left.min(5)]);
            let few = reply
                .headers
                .iter()
                .fold(few, |few, (name, value)| few.with(name, value.clone()));
            Reply {
                delay: Duration::from_millis(5),
                ..few.with("content-length", left.to_string())
            }
        } else {
            reply
        }
    }));
    shop.offer(Channel::Beta, "0.2.0", &vec![1; 100_000]);
    let updates = start(shop.copy("0.1.0"), folder.path());
    let client = shop.server.client_for_files();
    thread::scope(|scope| {
        let look = scope.spawn(|| updates.look(Asked::ByItself, &client, NOW, &|| {}));
        while !matches!(updates.state().stage, Stage::Downloading { .. }) {
            thread::sleep(Duration::from_millis(1));
        }
        updates.set_automatic(false).unwrap();
        look.join().unwrap();
    });
    let state = updates.state();
    assert_eq!((state.stage, state.problem), (Stage::None, None));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}

// Verifies: FR-LIC-05
#[test]
fn the_beta_channel_brings_the_next_beta() {
    let shop = Shop::new();
    shop.offer(Channel::Stable, "1.0.0", b"stable");
    shop.offer(Channel::Beta, "1.1.0", b"beta");
    let folder = tempfile::tempdir().unwrap();
    let updates = start(shop.copy("1.0.0"), folder.path());
    let app = App { updates, folder };
    let state = app.look(Asked::ByItself, &shop);
    assert_eq!(
        (state.channel, state.stage),
        (Channel::Stable, Stage::Newest)
    );
    app.updates.set_channel(Channel::Beta).unwrap();
    assert!(app.updates.is_due(NOW));
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("1.1.0"));
    // Back again, the test version isn't installed.
    app.updates.set_channel(Channel::Stable).unwrap();
    assert_eq!(app.look(Asked::ByItself, &shop).stage, Stage::Newest);
    let (app, package) = app.again(shop.copy("1.0.0"));
    assert_eq!(package, None);

    // Whoever has test versions gets a stable one that is newer.
    app.updates.set_channel(Channel::Beta).unwrap();
    shop.offer(Channel::Stable, "1.1.1", b"stable");
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("1.1.1"));
}

#[test]
fn test_versions_come_by_themselves_until_version_1() {
    let shop = Shop::new();
    assert_eq!(install(&shop).updates.state().channel, Channel::Beta);
    let folder = tempfile::tempdir().unwrap();
    let updates = start(shop.copy("1.0.0"), folder.path());
    assert_eq!(updates.state().channel, Channel::Stable);
}

#[test]
fn a_version_that_is_taken_back_is_not_installed() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"with a bug");
    let app = install(&shop);
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    shop.offer(Channel::Beta, "0.1.0", b"the one before");
    assert_eq!(app.look(Asked::ByItself, &shop).stage, Stage::Newest);
    assert_eq!(app.packages(), 0);
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package, None);

    // The same if it is built again under the same version.
    shop.offer(Channel::Beta, "0.2.0", b"with a bug");
    app.look(Asked::ByItself, &shop);
    shop.offer(Channel::Beta, "0.2.0", b"without it");
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    let (_, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package.unwrap().bytes, b"without it");
}

// Verifies: UF-15
#[test]
fn an_update_that_cannot_be_installed_is_tried_once() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    app.look(Asked::ByItself, &shop);
    // The installer runs, and this version starts again.
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert!(package.is_some());
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert_eq!(package, None);
    assert_eq!(app.updates.state().failed, Some(version("0.2.0")));
    let state = app.look(Asked::ByItself, &shop);
    assert_eq!(state.stage, Stage::Available(version("0.2.0")));

    // The player can try it again, and this time the app itself notices.
    assert_eq!(app.look(Asked::ToDownload, &shop).stage, ready("0.2.0"));
    let (app, package) = app.again(shop.copy("0.1.0"));
    app.updates.not_installed(&package.unwrap(), "no room");
    let state = app.updates.state();
    assert_eq!(
        (state.stage, state.failed),
        (Stage::None, Some(version("0.2.0")))
    );

    // A newer one comes by itself.
    shop.offer(Channel::Beta, "0.2.1", b"the newer app");
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.1"));
}

#[test]
fn a_version_that_the_player_installed_did_not_fail() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    app.look(Asked::ByItself, &shop);
    let (app, package) = app.again(shop.copy("0.1.0"));
    app.updates.not_installed(&package.unwrap(), "no room");
    let (app, _) = app.again(shop.copy("0.2.0"));
    assert_eq!(app.updates.state().failed, None);
}

#[test]
fn a_start_during_the_installation_waits_for_it() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    app.look(Asked::ByItself, &shop);
    let (app, package) = app.again(shop.copy("0.1.0"));
    assert!(package.is_some());
    // The player sees no window yet, and opens the app again.
    let App { updates, folder } = app;
    let second = Updates::new(folder.path().to_owned(), shop.copy("0.1.0"));
    thread::scope(|scope| {
        let started = scope.spawn(|| second.start_with(Duration::ZERO));
        thread::sleep(Duration::from_millis(100));
        assert!(!started.is_finished());
        drop(updates);
        assert_eq!(started.join().unwrap(), None);
    });
    drop(second);
    let updates = start(shop.copy("0.2.0"), folder.path());
    let state = updates.state();
    assert_eq!((state.stage, state.failed), (Stage::None, None));
}

#[test]
fn an_update_that_needs_a_password_waits_for_the_player() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let copy = |version| ThisCopy {
        needs_permission: true,
        ..shop.copy(version)
    };
    let folder = tempfile::tempdir().unwrap();
    let updates = start(copy("0.1.0"), folder.path());
    let app = App { updates, folder };
    assert!(!app.updates.install_at_next_start().unwrap());
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    let (app, package) = app.again(copy("0.1.0"));
    assert_eq!(package, None);
    assert_eq!(app.updates.state().stage, ready("0.2.0"));

    assert!(app.updates.install_at_next_start().unwrap());
    let (app, package) = app.again(copy("0.1.0"));
    // They close the window that asks for it, and can press the button again.
    app.updates.not_installed(&package.unwrap(), "cancelled");
    let state = app.updates.state();
    assert_eq!(state.stage, ready("0.2.0"));
    assert_eq!(state.problem.as_deref(), Some("cancelled"));
    let (app, package) = app.again(copy("0.1.0"));
    assert_eq!(package, None);
    assert!(app.updates.install_at_next_start().unwrap());
    let (app, package) = app.again(copy("0.1.0"));
    assert!(package.is_some());

    // On Windows the app has ended before the question comes, so only the next start knows.
    let (app, package) = app.again(copy("0.1.0"));
    assert_eq!(package, None);
    let state = app.updates.state();
    assert_eq!((state.stage, state.failed), (ready("0.2.0"), None));
    assert_eq!(
        state.problem.as_deref(),
        Some("The installation did not finish.")
    );
}

#[test]
fn nothing_is_installed_while_the_app_is_open_twice() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    app.look(Asked::ByItself, &shop);
    let second = Updates::new(app.folder.path().to_owned(), shop.copy("0.1.0"));
    assert_eq!(second.start_with(Duration::ZERO), None);
    drop(second);
    // The button waits for the first one to end.
    app.updates.install_at_next_start().unwrap();
    let App { updates, folder } = app;
    let next = Updates::new(folder.path().to_owned(), shop.copy("0.1.0"));
    thread::scope(|scope| {
        let started = scope.spawn(|| next.start_with(Duration::from_secs(10)));
        thread::sleep(Duration::from_millis(100));
        drop(updates);
        assert!(started.join().unwrap().is_some());
    });
}

// Verifies: FR-LIC-05
#[test]
fn a_download_goes_on_where_it_broke_off() {
    let tries = AtomicUsize::new(0);
    let shop = Shop::with(Box::new(move |request, reply| {
        if !request.path.contains("/app_") || tries.fetch_add(1, Ordering::Relaxed) > 0 {
            return reply;
        }
        let all = reply.body.len().to_string();
        Reply::new(200, &reply.body[..4]).with("content-length", all)
    }));
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
    let ranges: Vec<_> = shop.server.received();
    let last = ranges.last().unwrap();
    assert_eq!(last.header("range"), Some("bytes=4-"));

    // What is left of another package under the same name doesn't matter.
    let app = install(&shop);
    fs::write(app.folder.path().join("0.2.0.package"), "wrong").unwrap();
    assert_eq!(app.look(Asked::ByItself, &shop).stage, ready("0.2.0"));
}

#[test]
fn a_channel_that_cannot_be_reached_is_asked_again_after_an_hour() {
    let shop = Shop::with(Box::new(|_, _| Reply::new(500, "")));
    let app = install(&shop);
    let state = app.look(Asked::ByItself, &shop);
    assert!(state.problem.unwrap().contains("error 500"));
    assert_eq!(state.looked_at, None);
    assert!(!app.updates.is_due(NOW + HOUR - 1));
    assert!(app.updates.is_due(NOW + HOUR));
    // The clock was wrong.
    assert!(app.updates.is_due(NOW - 2 * DAY));

    let shop = Shop::new();
    shop.put("updates/beta.json", b"<html>");
    let app = install(&shop);
    let state = app.look(Asked::ByItself, &shop);
    assert!(state.problem.unwrap().contains("can't be read"));
}

// Verifies: FR-DAT-08
#[test]
fn offline_nothing_is_asked_for() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let app = install(&shop);
    let client = shop.server.client_for_files();
    client.set_offline(true);
    app.updates.look(Asked::ByItself, &client, NOW, &|| {});
    assert_eq!(app.updates.state().problem, None);
    // As soon as the network is back.
    assert!(app.updates.is_due(NOW));
    app.updates.look(Asked::ToLook, &client, NOW, &|| {});
    assert!(app.updates.state().problem.unwrap().contains("offline"));
    assert_eq!(shop.asked_for(), [""; 0]);
}

// Verifies: FR-LIC-05, UF-15
#[test]
fn what_is_new_is_told_until_it_was_seen() {
    let shop = Shop::new();
    let app = install(&shop);
    assert_eq!(app.updates.state().news_since, None);
    assert_eq!(app.updates.updated_from(), None);

    // The player may also have installed it themselves.
    let (app, _) = app.again(shop.copy("0.2.0"));
    assert_eq!(app.updates.state().news_since, Some(version("0.1.0")));
    assert_eq!(app.updates.updated_from(), Some(version("0.1.0")));
    app.updates.use_library().unwrap();
    app.updates.news_seen().unwrap();
    let (app, _) = app.again(shop.copy("0.2.0"));
    assert_eq!(app.updates.state().news_since, None);
    assert_eq!(app.updates.updated_from(), None);

    // Who goes back needs the backup from before the update, so nothing takes its place.
    let (app, _) = app.again(shop.copy("0.1.0"));
    assert_eq!(app.updates.updated_from(), None);
    assert_eq!(app.updates.state().news_since, None);
    let (app, _) = app.again(shop.copy("0.2.1"));
    assert_eq!(app.updates.updated_from(), Some(version("0.1.0")));
    assert_eq!(app.updates.state().news_since, Some(version("0.2.0")));
}

#[test]
fn a_copy_that_cannot_update_itself_asks_for_nothing() {
    let shop = Shop::new();
    shop.offer(Channel::Beta, "0.2.0", b"the new app");
    let (mut from_source, mut without_key) = (shop.copy("0.1.0"), shop.copy("0.1.0"));
    from_source.target = None;
    without_key.key = None;
    for copy in [from_source, without_key] {
        let folder = tempfile::tempdir().unwrap();
        let updates = start(copy, folder.path());
        assert!(!updates.is_due(NOW));
        let app = App { updates, folder };
        let state = app.look(Asked::ToDownload, &shop);
        assert!(!state.is_possible);
        assert_eq!(state.stage, Stage::None);
    }
    assert_eq!(shop.asked_for(), [""; 0]);
}

// Verifies: FR-LIC-06
#[test]
fn settings_that_cannot_be_read_turn_updates_off() {
    let shop = Shop::new();
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("updates.json"), "{").unwrap();
    let updates = start(shop.copy("0.1.0"), folder.path());
    assert!(!updates.state().automatic);
}
