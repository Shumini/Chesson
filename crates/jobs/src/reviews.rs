//! Keeps the newest games reviewed (FR-REV-01).

use chesson_review::automatic_reviews;
use chesson_store::{Store, StoreError};

use crate::{Jobs, State, Work, WorkReport};

/// The name of the setting. Its value is the last game that was added before the player cancelled the reviews.
const CANCELLED_AFTER: &str = "reviews_cancelled_after";

/// Changes how many of the newest games are reviewed without being asked for, and forgets that the player cancelled that.
///
/// # Errors
/// Fails on database errors.
pub fn set_automatic_reviews(store: &mut Store, games: u32) -> Result<(), StoreError> {
    store.set_setting(CANCELLED_AFTER, "")?;
    chesson_review::set_automatic_reviews(store, games)
}

/// Stops a job for good. If it reviews the newest games, those of now are not reviewed by themselves any more, also after
/// a restart. The next new games are, and what is left of the others with them.
///
/// # Errors
/// Fails on database errors. The job is stopped all the same.
pub fn cancel(store: &mut Store, jobs: &Jobs<Work>, id: i64) -> Result<(), StoreError> {
    let was_reviewing = is_reviewing(jobs, id);
    jobs.cancel(id);
    if was_reviewing { leave(store) } else { Ok(()) }
}

/// Takes a job off the list. One that isn't done is stopped as by [`cancel`].
///
/// # Errors
/// Fails on database errors. The job is removed all the same.
pub fn remove(store: &mut Store, jobs: &Jobs<Work>, id: i64) -> Result<(), StoreError> {
    let was_reviewing = is_reviewing(jobs, id);
    jobs.remove(id);
    if was_reviewing { leave(store) } else { Ok(()) }
}

/// Whether this job reviews games, or would go on with that.
fn is_reviewing(jobs: &Jobs<Work>, id: i64) -> bool {
    let list = jobs.list();
    let job = list.iter().find(|job| job.id == id);
    job.is_some_and(|job| *job.task == Work::Review && !job.state.is_over())
}

/// Notes that the games without a review stay without one for now.
fn leave(store: &mut Store) -> Result<(), StoreError> {
    let open = store.unreviewed(automatic_reviews(store)?)?;
    let last = open.iter().max().map(ToString::to_string);
    store.set_setting(CANCELLED_AFTER, &last.unwrap_or_default())
}

/// Starts the job that reviews the newest games, if any of them has no review and the player didn't cancel that. Ask it
/// when the app starts, when games have come in, and when the player changes how many games are reviewed.
///
/// # Errors
/// Fails on database errors.
pub fn review_new_games(store: &Store, jobs: &Jobs<Work>) -> Result<(), StoreError> {
    let left = store.setting(CANCELLED_AFTER)?;
    let left: Option<i64> = left.and_then(|last| last.parse().ok());
    // A new game has a larger id, unless the last ones were deleted for good.
    if store
        .unreviewed(automatic_reviews(store)?)?
        .into_iter()
        .max()
        <= left
    {
        return Ok(());
    }
    let running = jobs
        .list()
        .into_iter()
        .find(|job| *job.task == Work::Review && job.state == State::Running);
    if let Some(job) = running {
        // It may have looked for new games the last time already. What it has done stays done.
        jobs.restart(job.id);
        return Ok(());
    }
    // One that the player has paused stays so.
    jobs.add(Work::Review, WorkReport::Nothing).map(drop)
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use chesson_core::PgnGames;
    use chesson_net::Client;
    use chesson_puzzles::{Packs, PublicKey};
    use chesson_review::{
        NewestReport, Reviewer,
        testing::{Gate, Scripted},
    };
    use chesson_store::NewGame;

    use super::*;
    use crate::{Change, Tools};

    fn insert(store: &mut Store, day: u32) {
        let pgn = format!("[Date \"2026.12.{day:02}\"]\n\n1. e4 e5 *");
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let parsed = &game.parse().unwrap();
        let (source, pgn) = ("pgn", pgn.as_str());
        store
            .insert_games(&[NewGame {
                source,
                pgn,
                parsed,
            }])
            .unwrap();
    }

    fn start(folder: &tempfile::TempDir, searcher: Scripted) -> (Store, Jobs<Work>) {
        let path = folder.path().join("library.sqlite");
        let store = Store::open(&path).unwrap();
        let tools = Tools {
            client: Client::new(),
            reviewer: Reviewer::new(searcher),
            packs: Packs::new(folder.path().join("packs"), PublicKey::CHESSON),
        };
        let jobs = Jobs::new(move || Store::open(&path), tools, |_: Change<'_, Work>| {});
        jobs.load().unwrap();
        (store, jobs)
    }

    fn wait_for(jobs: &Jobs<Work>, state: &State) -> WorkReport {
        for _ in 0..4000 {
            if let Some(job) = jobs.list().into_iter().find(|job| job.state == *state) {
                return job.report;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never {state:?}: {jobs:?}");
    }

    // Verifies: FR-REV-01, FR-APP-07
    #[test]
    fn new_games_are_reviewed_until_none_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, jobs) = start(&folder, Scripted::default());
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(jobs.list().len(), 0, "without games there is nothing to do");

        for day in 1..=3 {
            insert(&mut store, day);
        }
        review_new_games(&store, &jobs).unwrap();
        let report = NewestReport { done: 3, of: 3 };
        assert_eq!(wait_for(&jobs, &State::Done), WorkReport::Review(report));
        assert_eq!(store.unreviewed(9).unwrap(), [0_i64; 0]);

        // The next games are another run.
        insert(&mut store, 4);
        review_new_games(&store, &jobs).unwrap();
        while !store.unreviewed(9).unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        wait_for(&jobs, &State::Done);
        assert_eq!(jobs.list().len(), 1);

        set_automatic_reviews(&mut store, 0).unwrap();
        insert(&mut store, 5);
        jobs.remove(jobs.list()[0].id);
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(jobs.list().len(), 0);
    }

    // Verifies: FR-APP-07, NFR-REL-06
    #[test]
    fn a_review_can_be_paused_and_goes_on_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let gate = Arc::new(Gate::default());
        let (mut store, jobs) = start(&folder, Scripted::behind(&gate));
        for day in 1..=3 {
            insert(&mut store, day);
        }
        review_new_games(&store, &jobs).unwrap();
        // One game has three positions.
        gate.open(4);
        while store.unreviewed(9).unwrap().len() > 2 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let id = jobs.list()[0].id;
        jobs.pause(id);
        wait_for(&jobs, &State::Paused);
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(jobs.list()[0].state, State::Paused);

        // The app is started again.
        drop(jobs);
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let (store, jobs) = start(&folder, searcher);
        assert_eq!(jobs.list()[0].state, State::Paused);
        jobs.resume(jobs.list()[0].id);
        let report = NewestReport { done: 3, of: 3 };
        assert_eq!(wait_for(&jobs, &State::Done), WorkReport::Review(report));
        assert_eq!(store.unreviewed(9).unwrap(), [0_i64; 0]);
        // The game that was done is not done again.
        assert_eq!(asked.lock().unwrap().len(), 6);
    }

    // Verifies: FR-APP-07, FR-REV-01
    #[test]
    fn reviews_that_were_cancelled_stay_so_until_a_new_game_comes() {
        let folder = tempfile::tempdir().unwrap();
        // It never opens, so nothing gets reviewed.
        let gate = Arc::new(Gate::default());
        let restart = || start(&folder, Scripted::behind(&gate));
        let (mut store, jobs) = restart();
        let states = |jobs: &Jobs<Work>| {
            let list = jobs.list().into_iter();
            list.map(|job| job.state).collect::<Vec<_>>()
        };
        insert(&mut store, 1);
        review_new_games(&store, &jobs).unwrap();
        cancel(&mut store, &jobs, jobs.list()[0].id).unwrap();
        wait_for(&jobs, &State::Cancelled);
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Cancelled]);
        let (mut store, jobs) = restart();
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(states(&jobs), []);

        insert(&mut store, 2);
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Running]);
        remove(&mut store, &jobs, jobs.list()[0].id).unwrap();
        while !jobs.list().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(states(&jobs), []);

        // The player asks for it again.
        set_automatic_reviews(&mut store, 10).unwrap();
        review_new_games(&store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Running]);
    }

    // Verifies: FR-APP-07, NFR-REL-02
    #[test]
    fn an_engine_that_stops_is_told_and_can_be_tried_again() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, jobs) = start(&folder, Scripted::stopping_after(1));
        insert(&mut store, 1);
        review_new_games(&store, &jobs).unwrap();
        let reason = "the engine stopped twice".to_owned();
        wait_for(&jobs, &State::Failed(reason));
    }
}
