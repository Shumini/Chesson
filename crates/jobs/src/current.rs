//! Keeps the accounts up to date by themselves: when the app starts, and every few hours while it runs (FR-IMP-04).

use std::time::Duration;

use chesson_store::{Store, StoreError};
use time::OffsetDateTime;

use crate::{Jobs, State, Work, WorkReport};

/// The name of the setting. Its value is the hours between two syncs, or 0 for none.
const SETTING: &str = "sync_every_hours";
const DEFAULT_HOURS: u32 = 6;

/// How many hours lie between two syncs of all accounts, or `None` when they sync only when the player asks.
///
/// # Errors
/// Fails on database errors.
pub fn sync_every(store: &Store) -> Result<Option<u32>, StoreError> {
    let hours = store.setting(SETTING)?.and_then(|hours| hours.parse().ok());
    Ok(Some(hours.unwrap_or(DEFAULT_HOURS)).filter(|&hours| hours > 0))
}

/// Changes [`sync_every`].
///
/// # Errors
/// Fails on database errors.
pub fn set_sync_every(store: &mut Store, hours: Option<u32>) -> Result<(), StoreError> {
    store.set_setting(SETTING, &hours.unwrap_or(0).to_string())
}

/// Knows when the accounts were last synced by themselves.
#[derive(Debug, Default)]
pub struct Schedule {
    last: Option<OffsetDateTime>,
}

impl Schedule {
    /// Starts a sync of every account if it is time for one. Ask it every minute or so. The first one of an account,
    /// which can be long, is the player's to start: if they cancelled it, it stays so until they ask for it.
    ///
    /// # Errors
    /// Fails on database errors. The next call then tries again.
    pub fn check(
        &mut self,
        store: &Store,
        jobs: &Jobs<Work>,
        now: OffsetDateTime,
    ) -> Result<(), StoreError> {
        let Some(hours) = sync_every(store)? else {
            return Ok(());
        };
        let every = Duration::from_hours(hours.into());
        // A clock that was set back doesn't put it off.
        if self
            .last
            .is_some_and(|last| (last..last + every).contains(&now))
        {
            return Ok(());
        }
        let list = jobs.list();
        for account in store.accounts()? {
            let work = Work::sync(&account);
            let is_wanted = account.synced_at.is_some()
                || list
                    .iter()
                    .any(|job| *job.task == work && job.state != State::Cancelled);
            if is_wanted {
                jobs.add(work, WorkReport::Nothing)?;
            }
        }
        self.last = Some(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chesson_net::{Client, Site};
    use chesson_online::{Filters, link};
    use chesson_puzzles::{Packs, PublicKey};
    use chesson_review::{Reviewer, testing::Scripted};

    use super::*;
    use crate::Tools;

    // Verifies: FR-IMP-04
    #[test]
    fn accounts_sync_at_the_start_and_every_six_hours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        link(&mut store, Site::ChessCom, "Ann", &Filters::default()).unwrap();
        link(&mut store, Site::Lichess, "Ann", &Filters::default()).unwrap();
        for account in store.accounts().unwrap() {
            store.set_account_synced(&account, 0).unwrap();
        }
        let client = Client::new();
        // Each sync waits, so that none leaves the list by itself.
        client.set_offline(true);
        let tools = Tools {
            client,
            reviewer: Reviewer::new(Scripted::default()),
            packs: Packs::new(dir.path().join("packs"), PublicKey::CHESSON),
        };
        let jobs = Jobs::new(move || Store::open(&path), tools, |_| {});
        let mut schedule = Schedule::default();
        let start = OffsetDateTime::UNIX_EPOCH;
        let mut syncs = |store: &Store, hours: f64| {
            schedule
                .check(store, &jobs, start + time::Duration::hours(1) * hours)
                .unwrap();
            let started = jobs.list().len();
            for job in jobs.list() {
                jobs.remove(job.id);
            }
            started
        };
        assert_eq!(syncs(&store, 0.0), 2);
        assert_eq!(syncs(&store, 0.0), 0);
        assert_eq!(syncs(&store, 5.9), 0);
        assert_eq!(syncs(&store, 6.0), 2);

        set_sync_every(&mut store, Some(1)).unwrap();
        assert_eq!(syncs(&store, 7.0), 2);
        set_sync_every(&mut store, None).unwrap();
        assert_eq!(sync_every(&store).unwrap(), None);
        assert_eq!(syncs(&store, 100.0), 0);
        set_sync_every(&mut store, Some(6)).unwrap();
        assert_eq!(syncs(&store, 6.0), 2, "the clock was set back");
    }

    // Verifies: FR-APP-07, FR-IMP-04
    #[test]
    fn a_first_fetch_that_was_cancelled_stays_so_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        link(&mut store, Site::ChessCom, "Ann", &Filters::default()).unwrap();
        let account = store.accounts().unwrap().remove(0);
        let start = || {
            let client = Client::new();
            client.set_offline(true);
            let tools = Tools {
                client,
                reviewer: Reviewer::new(Scripted::default()),
                packs: Packs::new(dir.path().join("packs"), PublicKey::CHESSON),
            };
            let path = path.clone();
            let jobs = Jobs::new(move || Store::open(&path), tools, |_| {});
            jobs.load().unwrap();
            jobs
        };
        let check = |store: &Store, jobs: &Jobs<Work>| {
            let now = OffsetDateTime::UNIX_EPOCH;
            Schedule::default().check(store, jobs, now).unwrap();
            let states = jobs.list().into_iter().map(|job| job.state);
            states.collect::<Vec<_>>()
        };

        // The player adds the account. One that was only interrupted goes on.
        let jobs = start();
        jobs.add(Work::sync(&account), WorkReport::Nothing).unwrap();
        let jobs = start();
        assert_eq!(check(&store, &jobs), [State::Queued]);

        jobs.cancel(jobs.list()[0].id);
        assert_eq!(check(&store, &jobs), [State::Cancelled]);
        let jobs = start();
        assert_eq!(check(&store, &jobs), []);

        // Once all games were fetched, only the new ones are left, and those come by themselves.
        store.set_account_synced(&account, 0).unwrap();
        assert_eq!(check(&store, &jobs), [State::Queued]);
    }
}
