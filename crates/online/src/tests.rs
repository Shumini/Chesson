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

    pub(crate) fn sync(&mut self) -> SyncReport {
        self.sync_with(&mut |_| {})
    }

    pub(crate) fn sync_with(&mut self, on_progress: &mut dyn FnMut(Progress)) -> SyncReport {
        let sync = Sync {
            client: &self.client,
            store: &mut self.store,
            cancel: &self.cancel,
            clock: &self.clock,
            on_progress,
        };
        sync.run(self.account)
    }

    /// Syncs without an error, and returns the paths that were asked for.
    pub(crate) fn sync_paths(&mut self) -> (SyncReport, Vec<String>) {
        let before = self.server.received().len();
        let report = self.sync();
        assert!(report.error.is_none(), "{report:?}");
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
    let report = setup.sync_with(&mut |progress| waits.extend(progress.waiting));
    let Some(OnlineError::Site { reason, .. }) = report.error else {
        panic!("{report:?}")
    };
    assert!(reason.contains("503"), "{reason}");
    assert_eq!(setup.server.received().len(), 10);
    assert_eq!(waits.len(), 9, "each wait is shown");
    assert_eq!(report.progress.waiting, None);
    let account = setup.store.account(setup.account).unwrap().unwrap();
    assert_eq!(account.synced_at, None);
}

#[test]
fn a_refused_request_is_not_repeated() {
    let mut setup = Setup::new(Site::ChessCom, Server::start(|_| Reply::new(403, "")));
    let report = setup.sync();
    assert!(matches!(report.error, Some(OnlineError::Site { .. })));
    assert_eq!(setup.server.received().len(), 1);
}

// Verifies: FR-DAT-08
#[test]
fn offline_and_cancelled_syncs_say_so() {
    for site in Site::ALL {
        let mut setup = Setup::new(site, Server::start(|_| Reply::new(200, "")));
        setup.client.set_offline(true);
        assert!(matches!(setup.sync().error, Some(OnlineError::Offline)));
        setup.client.set_offline(false);
        setup.cancel.cancel();
        assert!(matches!(setup.sync().error, Some(OnlineError::Cancelled)));
        setup.store.remove_account(setup.account).unwrap();
        assert!(matches!(setup.sync().error, Some(OnlineError::Cancelled)));
    }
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
}

#[test]
fn the_system_clock_stops_waiting_when_told() {
    let started = Instant::now();
    SystemClock.wait(Duration::from_mins(1), &|| true);
    SystemClock.wait(Duration::from_millis(1), &|| false);
    assert!(started.elapsed() < Duration::from_secs(1));
}
