//! The switch that keeps the app offline (FR-DAT-08).

use chesson_net::Client;
use chesson_store::{Store, StoreError};

use crate::{Jobs, State, Work};

const SETTING: &str = "offline";

/// Whether the player has the app offline.
///
/// # Errors
/// Fails on database errors.
pub fn is_offline(store: &Store) -> Result<bool, StoreError> {
    Ok(store.setting(SETTING)?.as_deref() == Some("1"))
}

/// Turns the network off or on, also for the next start of the app. The requests that are under way end at once, and
/// their jobs wait. They go on when the network is back, and so do those that failed.
///
/// # Errors
/// Fails on database errors, and then changes nothing.
pub fn set_offline(
    store: &mut Store,
    client: &Client,
    jobs: &Jobs<Work>,
    offline: bool,
) -> Result<(), StoreError> {
    store.set_setting(SETTING, if offline { "1" } else { "0" })?;
    client.set_offline(offline);
    if !offline {
        for job in jobs.list() {
            if job.task.needs_network() && matches!(job.state, State::Failed(_)) {
                jobs.resume(job.id);
            }
        }
        jobs.go_on();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread::sleep,
        time::Duration,
    };

    use chesson_net::{
        Site,
        testing::{Reply, Server},
    };
    use chesson_online::{Filters, link};
    use chesson_puzzles::{Packs, PublicKey};
    use chesson_review::{Reviewer, testing::Scripted};

    use super::*;
    use crate::{Tools, WorkReport};

    // Verifies: FR-DAT-08
    #[test]
    fn offline_nothing_is_fetched_until_the_network_is_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        let account = link(&mut store, Site::ChessCom, "Ann", &Filters::default());
        let account = store.account(account.unwrap().unwrap()).unwrap().unwrap();
        let server = Server::start(|_| Reply::new(200, r#"{"archives": []}"#));
        let client = server.client(Site::ChessCom);
        let library = path.clone();
        let tools = Tools {
            client: client.clone(),
            reviewer: Reviewer::new(Scripted::default()),
            packs: Packs::new(dir.path().join("packs"), PublicKey::CHESSON),
        };
        let jobs = Jobs::new(move || Store::open(&library), tools, |_| {});

        assert!(!is_offline(&store).unwrap());
        set_offline(&mut store, &client, &jobs, true).unwrap();
        assert!(is_offline(&Store::open(&path).unwrap()).unwrap());
        jobs.add(Work::sync(&account), WorkReport::Nothing).unwrap();
        assert_eq!(jobs.list()[0].state, State::Queued);
        assert_eq!(server.received().len(), 0);

        set_offline(&mut store, &client, &jobs, false).unwrap();
        wait_for(&jobs, &State::Done);
        assert_ne!(server.received().len(), 0);
    }

    // Verifies: FR-DAT-08, FR-APP-07
    #[test]
    fn a_fetch_waits_while_the_player_is_offline_and_then_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        let account = link(&mut store, Site::ChessCom, "Ann", &Filters::default());
        let account = store.account(account.unwrap().unwrap()).unwrap().unwrap();
        let is_busy = Arc::new(AtomicBool::new(true));
        let busy = Arc::clone(&is_busy);
        // A busy site makes the sync wait for a minute, which going offline ends.
        let server = Server::start(move |_| {
            let status = if busy.load(Ordering::Relaxed) {
                503
            } else {
                200
            };
            Reply::new(status, r#"{"archives": []}"#)
        });
        let client = server.client(Site::ChessCom);
        let tools = Tools {
            client: client.clone(),
            reviewer: Reviewer::new(Scripted::default()),
            packs: Packs::new(dir.path().join("packs"), PublicKey::CHESSON),
        };
        let jobs = Jobs::new(move || Store::open(&path), tools, |_| {});
        jobs.add(Work::sync(&account), WorkReport::Nothing).unwrap();
        while server.received().is_empty() {
            sleep(Duration::from_millis(1));
        }
        set_offline(&mut store, &client, &jobs, true).unwrap();
        wait_for(&jobs, &State::Queued);

        is_busy.store(false, Ordering::Relaxed);
        set_offline(&mut store, &client, &jobs, false).unwrap();
        wait_for(&jobs, &State::Done);
    }

    fn wait_for(jobs: &Jobs<Work>, state: &State) {
        for _ in 0..5000 {
            if jobs.list()[0].state == *state {
                return;
            }
            sleep(Duration::from_millis(1));
        }
        panic!("{jobs:?} never became {state:?}");
    }
}
