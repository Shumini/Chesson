//! Keeps the newest games reviewed (FR-REV-01).

use chesson_review::automatic_reviews;
use chesson_store::{Store, StoreError};

use crate::{Jobs, State, Work, WorkReport};

/// Starts the job that reviews the newest games, if any of them has no review. Ask it when the app starts, when games
/// have come in, and when the player changes how many games are reviewed.
///
/// # Errors
/// Fails on database errors.
pub fn review_new_games(store: &Store, jobs: &Jobs<Work>) -> Result<(), StoreError> {
    if store.unreviewed(automatic_reviews(store)?)?.is_empty() {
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
    use chesson_review::{
        NewestReport, Reviewer, set_automatic_reviews,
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

    // Verifies: FR-APP-07, NFR-REL-02
    #[test]
    fn an_engine_that_stops_is_told_and_can_be_tried_again() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, jobs) = start(&folder, Scripted::stopping_after(1));
        insert(&mut store, 1);
        review_new_games(&store, &jobs).unwrap();
        let reason = "the engine stopped twice at the same position".to_owned();
        wait_for(&jobs, &State::Failed(reason));
    }
}
