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

/// Turns the network off or on, also for the next start of the app. The requests that are under way end at once. Syncs
/// that failed go on when the network is back.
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
            if matches!(
                (&*job.task, &job.state),
                (Work::Sync { .. }, State::Failed(_))
            ) {
                jobs.resume(job.id);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chesson_net::{
        Site,
        testing::{Reply, Server},
    };
    use chesson_online::{Filters, link};

    use chesson_review::{Reviewer, testing::Scripted};

    use super::*;
    use crate::Tools;
    use crate::WorkReport;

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
        };
        let jobs = Jobs::new(move || Store::open(&library), tools, |_| {});
        let wait = || {
            while jobs.list().iter().any(|job| job.state.is_active()) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            jobs.list()[0].state.clone()
        };

        assert!(!is_offline(&store).unwrap());
        set_offline(&mut store, &client, &jobs, true).unwrap();
        assert!(is_offline(&Store::open(&path).unwrap()).unwrap());
        jobs.add(Work::sync(&account), WorkReport::Nothing).unwrap();
        assert!(matches!(wait(), State::Failed(reason) if reason.contains("offline")));
        assert_eq!(server.received().len(), 0);

        set_offline(&mut store, &client, &jobs, false).unwrap();
        assert_eq!(wait(), State::Done);
        assert_ne!(server.received().len(), 0);
    }
}
