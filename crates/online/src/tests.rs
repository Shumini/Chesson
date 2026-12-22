//! What the tests of both sites share.

use std::cell::RefCell;

use chesson_net::testing::{Reply, Server};
use chesson_store::GameQuery;

use super::*;

/// A clock that doesn't wait.
#[derive(Default)]
pub(crate) struct NoWait(pub(crate) RefCell<Vec<u64>>);

impl Clock for NoWait {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::from_secs(1000)
    }

    fn wait(&self, time: Duration, _: &dyn Fn() -> bool) {
        self.0.borrow_mut().push(time.as_secs());
    }
}

/// One account and what its site is asked.
pub(crate) struct Setup {
    pub(crate) server: Server,
    pub(crate) client: Client,
    pub(crate) store: Store,
    pub(crate) account: i64,
    pub(crate) clock: NoWait,
    pub(crate) cancel: Cancel,
}

impl Setup {
    pub(crate) fn new(site: Site, server: Server) -> Self {
        let client = server.client(site);
        let mut store = Store::open_in_memory().unwrap();
        let account = link(&mut store, site, "Ann", &Filters::default()).unwrap();
        Self {
            server,
            client,
            store,
            account,
            clock: NoWait::default(),
            cancel: Cancel::default(),
        }
    }

    pub(crate) fn sync(&mut self) -> (SyncReport, Option<OnlineError>) {
        self.sync_with(&mut |_| {})
    }

    pub(crate) fn sync_with(
        &mut self,
        on_progress: &mut dyn FnMut(&SyncReport),
    ) -> (SyncReport, Option<OnlineError>) {
        let mut report = SyncReport::default();
        let sync = Sync {
            client: &self.client,
            store: &mut self.store,
            cancel: &self.cancel,
            clock: &self.clock,
            report: &mut report,
            on_progress,
        };
        let error = sync.run(self.account).err();
        (report, error)
    }

    /// Syncs without an error, and returns the paths that were asked for.
    pub(crate) fn sync_paths(&mut self) -> (SyncReport, Vec<String>) {
        let before = self.server.received().len();
        let (report, error) = self.sync();
        assert!(error.is_none(), "{error:?}");
        let received = self.server.received().split_off(before);
        (report, received.into_iter().map(|r| r.path).collect())
    }

    pub(crate) fn games(&self) -> u32 {
        self.store.games(&GameQuery::default()).unwrap().total
    }
}

// Verifies: FR-IMP-11
#[test]
fn a_site_that_stays_down_is_given_up_after_a_while() {
    let mut setup = Setup::new(Site::Lichess, Server::start(|_| Reply::new(503, "")));
    let mut waits = Vec::new();
    let (report, error) = setup.sync_with(&mut |report| waits.extend(report.waiting));
    let Some(OnlineError::Site { reason, .. }) = error else {
        panic!("{error:?}")
    };
    assert!(reason.contains("503"), "{reason}");
    assert_eq!(setup.server.received().len(), 10);
    assert_eq!(waits.len(), 9, "each wait is shown");
    assert_eq!(report.waiting, None);
    let account = setup.store.account(setup.account).unwrap().unwrap();
    assert_eq!(account.synced_at, None);
}

#[test]
fn a_refused_request_is_not_repeated() {
    let mut setup = Setup::new(Site::ChessCom, Server::start(|_| Reply::new(403, "")));
    let (_, error) = setup.sync();
    assert!(matches!(error, Some(OnlineError::Site { .. })));
    assert_eq!(setup.server.received().len(), 1);
}

// Verifies: FR-DAT-08
#[test]
fn offline_and_cancelled_syncs_say_so() {
    for site in Site::ALL {
        let mut setup = Setup::new(site, Server::start(|_| Reply::new(200, "")));
        setup.client.set_offline(true);
        assert!(matches!(setup.sync().1, Some(OnlineError::Offline)));
        setup.client.set_offline(false);
        setup.cancel.cancel();
        assert!(matches!(setup.sync().1, Some(OnlineError::Cancelled)));
        setup.store.remove_account(setup.account).unwrap();
        assert!(matches!(setup.sync().1, Some(OnlineError::NoAccount)));
    }
}

// Verifies: FR-IMP-05
#[test]
fn a_sync_ends_when_its_account_is_removed_or_gets_other_filters() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    for remove in [true, false] {
        // The account changes while the site answers.
        let library = path.clone();
        let server = Server::start(move |request| {
            if request.path.starts_with("/api/user/") {
                return Reply::new(200, r#"{"username": "Ann"}"#);
            }
            let mut store = Store::open(&library).unwrap();
            let account = store.accounts().unwrap()[0].id;
            if remove {
                store.remove_account(account).unwrap();
            } else {
                let filters = Filters {
                    rated: Some(true),
                    ..Filters::default()
                };
                set_filters(&mut store, account, &filters).unwrap();
            }
            Reply::new(200, "")
        });
        let mut setup = Setup::new(Site::Lichess, server);
        setup.store = Store::open(&path).unwrap();
        setup.account = link(&mut setup.store, Site::Lichess, "Ann", &Filters::default()).unwrap();
        assert!(matches!(setup.sync().1, Some(OnlineError::Cancelled)));
        let account = setup.store.account(setup.account).unwrap();
        assert!(account.is_none_or(|a| a.progress == "{}" && a.synced_at.is_none()));
    }
}

// Verifies: NFR-SEC-02
#[test]
fn a_refused_connection_is_reported_at_once() {
    let away = Server::start(|_| Reply::new(302, "").with("location", "https://example.org/"));
    let mut setup = Setup::new(Site::ChessCom, away);
    assert!(matches!(setup.sync().1, Some(OnlineError::Site { .. })));
    assert_eq!(setup.clock.0.borrow().len(), 0);
}

#[test]
fn names_that_no_site_has_are_not_asked_for() {
    let server = Server::start(|_| Reply::new(200, ""));
    for site in Site::ALL {
        let client = server.client(site);
        for name in ["", " ", "a/b", "../games", "a?b", "ann lee", "ännchen"] {
            let found = find_player(&client, site, name, &Cancel::default());
            assert!(
                matches!(found, Err(OnlineError::NoSuchPlayer { .. })),
                "{name}: {found:?}"
            );
        }
    }
    assert_eq!(server.received(), []);

    let mut setup = Setup::new(Site::Lichess, server);
    setup.account = link(&mut setup.store, Site::Lichess, "a/b", &Filters::default()).unwrap();
    let error = setup.sync().1;
    assert!(matches!(error, Some(OnlineError::NoSuchPlayer { .. })));
    assert_eq!(setup.server.received(), []);
}

#[test]
fn the_system_clock_stops_waiting_when_told() {
    let started = Instant::now();
    SystemClock.wait(Duration::from_mins(1), &|| true);
    SystemClock.wait(Duration::from_millis(1), &|| false);
    assert!(started.elapsed() < Duration::from_secs(1));
}
