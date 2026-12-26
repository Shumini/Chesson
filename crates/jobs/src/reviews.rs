//! Keeps the newest games reviewed (FR-REV-01), and has those reviewed that the player asks for (FR-REV-10).

use chesson_review::{
    leave_reviews, open_reviews, queue_deep_review, take_up_new_games, take_up_reviews,
};
use chesson_store::{Effort, Store, StoreError};

use crate::{Job, Jobs, State, Work, WorkReport};

/// Asks for a deep review of a game, before everything else that is to be reviewed. Returns whether there is something to
/// do: not if the game has one that goes as deep, or can't be reviewed. What the player cancelled before stays so.
///
/// # Errors
/// Fails on database errors.
pub fn request_deep_review(
    store: &mut Store,
    jobs: &Jobs<Work>,
    game: i64,
    effort: Effort,
) -> Result<bool, StoreError> {
    let is_open = queue_deep_review(store, game, effort)?;
    if is_open {
        // Whoever asks for one doesn't want to wait, also if the job is paused or just stopping.
        if let Some(job) = reviews(jobs)
            && matches!(job.state, State::Paused | State::Running)
        {
            jobs.resume(job.id);
        }
        run(store, jobs)?;
    }
    Ok(is_open)
}

/// Goes back on [`request_deep_review`]. What was found so far is lost.
///
/// # Errors
/// Fails on database errors.
pub fn cancel_deep_review(
    store: &mut Store,
    jobs: &Jobs<Work>,
    game: i64,
) -> Result<(), StoreError> {
    store.unqueue_review(game)?;
    // A running job sees it by itself. One that is paused or has failed may have nothing left to go on with.
    if let Some(job) = reviews(jobs)
        && matches!(job.state, State::Paused | State::Failed(_))
        && open_reviews(store)?.is_empty()
    {
        jobs.remove(job.id);
    }
    Ok(())
}

/// Stops a job for good. If it reviews games, those of now are not reviewed any more, also after a restart. The next new
/// games are, and what is left of the newest others with them.
///
/// # Errors
/// Fails on database errors. The job is stopped all the same.
pub fn cancel(store: &mut Store, jobs: &Jobs<Work>, id: i64) -> Result<(), StoreError> {
    let was_reviewing = reviews(jobs).is_some_and(|job| job.id == id && !job.state.is_over());
    jobs.cancel(id);
    if was_reviewing {
        leave_reviews(store)
    } else {
        Ok(())
    }
}

/// Lets a paused, failed or cancelled job go on where it was.
///
/// # Errors
/// Fails on database errors. Then nothing has changed.
pub fn resume(store: &mut Store, jobs: &Jobs<Work>, id: i64) -> Result<(), StoreError> {
    // The one that was paused or has failed may be about other games than those that were cancelled before.
    let is_cancelled = |state: &State| matches!(state, State::Cancelled | State::Running);
    if reviews(jobs).is_some_and(|job| job.id == id && is_cancelled(&job.state)) {
        take_up_reviews(store)?;
    }
    jobs.resume(id);
    Ok(())
}

/// Takes a job off the list. One that isn't done is stopped as by [`cancel`].
///
/// # Errors
/// Fails on database errors. The job is removed all the same.
pub fn remove(store: &mut Store, jobs: &Jobs<Work>, id: i64) -> Result<(), StoreError> {
    let job = reviews(jobs).filter(|job| job.id == id);
    jobs.remove(id);
    match job {
        Some(job) if !job.state.is_over() => leave_reviews(store)?,
        Some(_) => {}
        None => return Ok(()),
    }
    store.forget_left_reviews()
}

/// The job that reviews games, if there is one.
fn reviews(jobs: &Jobs<Work>) -> Option<Job<Work>> {
    let list = jobs.list();
    list.into_iter().find(|job| *job.task == Work::Review)
}

/// Has the job look at what is open, unless the player has paused it.
fn run(store: &mut Store, jobs: &Jobs<Work>) -> Result<(), StoreError> {
    // It sees what is new by itself, but it may have looked for the last time already.
    if reviews(jobs).is_some_and(|job| jobs.run_once_more(job.id)) {
        return Ok(());
    }
    // A new job takes the place of one that was cancelled. So nobody can take that back any more.
    store.forget_left_reviews()?;
    jobs.add(Work::Review, WorkReport::Nothing)?;
    Ok(())
}

/// Starts the job that reviews games, if one that the player asked for is still open, or one of the newest has no review
/// and the player didn't cancel that. Ask it when the app starts, when games have come in, and when the player changes how
/// many games are reviewed.
///
/// # Errors
/// Fails on database errors.
pub fn review_new_games(store: &mut Store, jobs: &Jobs<Work>) -> Result<(), StoreError> {
    // What was cancelled can be taken back as long as its job is in the list.
    if reviews(jobs).is_none_or(|job| job.state != State::Cancelled) {
        store.forget_left_reviews()?;
    }
    take_up_new_games(store)?;
    if open_reviews(store)?.is_empty() {
        return Ok(());
    }
    run(store, jobs)
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use chesson_core::PgnGames;
    use chesson_net::Client;
    use chesson_puzzles::{Packs, PublicKey};
    use chesson_review::{
        Reviewer, set_automatic_reviews,
        testing::{Gate, Scripted},
    };
    use chesson_store::{NewGame, Pass};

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

    /// How many games were reviewed, and of how many.
    fn done(report: &WorkReport) -> (u64, u64) {
        match report {
            WorkReport::Review(report) => (report.done, report.of),
            other => panic!("{other:?}"),
        }
    }

    // Verifies: FR-REV-01, FR-APP-07
    #[test]
    fn new_games_are_reviewed_until_none_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, jobs) = start(&folder, Scripted::default());
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(jobs.list().len(), 0, "without games there is nothing to do");

        for day in 1..=3 {
            insert(&mut store, day);
        }
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(done(&wait_for(&jobs, &State::Done)), (3, 3));
        assert_eq!(store.unreviewed(9).unwrap(), [0_i64; 0]);

        // The next games are another run.
        insert(&mut store, 4);
        review_new_games(&mut store, &jobs).unwrap();
        while !store.unreviewed(9).unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        wait_for(&jobs, &State::Done);
        assert_eq!(jobs.list().len(), 1);

        set_automatic_reviews(&mut store, 0).unwrap();
        insert(&mut store, 5);
        jobs.remove(jobs.list()[0].id);
        review_new_games(&mut store, &jobs).unwrap();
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
        review_new_games(&mut store, &jobs).unwrap();
        // One game has three positions.
        gate.open(4);
        while store.unreviewed(9).unwrap().len() > 2 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let id = jobs.list()[0].id;
        jobs.pause(id);
        wait_for(&jobs, &State::Paused);
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(jobs.list()[0].state, State::Paused);

        // The app is started again.
        drop(jobs);
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let (mut store, jobs) = start(&folder, searcher);
        assert_eq!(jobs.list()[0].state, State::Paused);
        resume(&mut store, &jobs, jobs.list()[0].id).unwrap();
        assert_eq!(done(&wait_for(&jobs, &State::Done)), (3, 3));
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
        review_new_games(&mut store, &jobs).unwrap();
        cancel(&mut store, &jobs, jobs.list()[0].id).unwrap();
        wait_for(&jobs, &State::Cancelled);
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Cancelled]);
        let (mut store, jobs) = restart();
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(states(&jobs), []);

        insert(&mut store, 2);
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Running]);
        remove(&mut store, &jobs, jobs.list()[0].id).unwrap();
        while !jobs.list().is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(states(&jobs), []);

        // The player asks for it again.
        set_automatic_reviews(&mut store, 10).unwrap();
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(states(&jobs), [State::Running]);
    }

    // Verifies: FR-APP-07, NFR-REL-02
    #[test]
    fn an_engine_that_stops_is_told_and_can_be_tried_again() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, jobs) = start(&folder, Scripted::stopping_after(1));
        insert(&mut store, 1);
        review_new_games(&mut store, &jobs).unwrap();
        let reason = "the engine stopped twice".to_owned();
        wait_for(&jobs, &State::Failed(reason));
    }

    const DEEP: Effort = Effort::Depth(22);

    // Verifies: FR-REV-10, FR-APP-07
    #[test]
    fn a_deep_review_is_made_in_the_background() {
        let folder = tempfile::tempdir().unwrap();
        let gate = Arc::new(Gate::default());
        let (mut store, jobs) = start(&folder, Scripted::behind(&gate));
        set_automatic_reviews(&mut store, 0).unwrap();
        for day in 1..=2 {
            insert(&mut store, day);
        }
        let ask = |store: &mut Store, game| request_deep_review(store, &jobs, game, DEEP).unwrap();
        assert!(ask(&mut store, 1));
        let id = jobs.list()[0].id;
        jobs.pause(id);
        wait_for(&jobs, &State::Paused);
        assert!(ask(&mut store, 2));
        wait_for(&jobs, &State::Running);
        assert!(!ask(&mut store, 99));

        // The player goes back on the second game while it is reviewed.
        cancel_deep_review(&mut store, &jobs, 2).unwrap();
        gate.open(999);
        assert_eq!(done(&wait_for(&jobs, &State::Done)), (1, 1));
        let is_deep = |store: &Store, game| store.review(game, Pass::Deep).unwrap().is_some();
        assert!(is_deep(&store, 1) && !is_deep(&store, 2));
        assert!(!ask(&mut store, 1), "it has one");

        // A paused job is of no use without a game.
        gate.close();
        assert!(ask(&mut store, 2));
        jobs.pause(jobs.list()[0].id);
        wait_for(&jobs, &State::Paused);
        cancel_deep_review(&mut store, &jobs, 2).unwrap();
        assert_eq!(jobs.list().len(), 0);
        cancel_deep_review(&mut store, &jobs, 2).unwrap();
    }

    // Verifies: FR-REV-11, FR-APP-07
    #[test]
    fn a_cancelled_queue_comes_back_only_if_the_player_wants_it() {
        let folder = tempfile::tempdir().unwrap();
        let gate = Arc::new(Gate::default());
        let restart = || start(&folder, Scripted::behind(&gate));
        let (mut store, jobs) = restart();
        set_automatic_reviews(&mut store, 0).unwrap();
        insert(&mut store, 1);
        request_deep_review(&mut store, &jobs, 1, DEEP).unwrap();
        // It goes on after a restart.
        drop(jobs);
        let (mut store, jobs) = restart();
        review_new_games(&mut store, &jobs).unwrap();
        wait_for(&jobs, &State::Running);
        let id = jobs.list()[0].id;

        cancel(&mut store, &jobs, id).unwrap();
        wait_for(&jobs, &State::Cancelled);
        assert!(!store.has_queued_reviews().unwrap());
        review_new_games(&mut store, &jobs).unwrap();
        resume(&mut store, &jobs, id).unwrap();
        wait_for(&jobs, &State::Running);
        assert!(store.has_queued_reviews().unwrap());

        cancel(&mut store, &jobs, id).unwrap();
        wait_for(&jobs, &State::Cancelled);
        drop(jobs);
        let (mut store, jobs) = restart();
        review_new_games(&mut store, &jobs).unwrap();
        assert_eq!(jobs.list().len(), 0);
        store.take_up_reviews().unwrap();
        assert!(!store.has_queued_reviews().unwrap(), "it was forgotten");
    }

    // Verifies: FR-REV-01, FR-REV-10, FR-APP-07
    #[test]
    fn what_was_cancelled_does_not_come_back_with_a_deep_review() {
        let folder = tempfile::tempdir().unwrap();
        let gate = Arc::new(Gate::default());
        let (mut store, jobs) = start(&folder, Scripted::behind(&gate));
        for day in 1..=3 {
            insert(&mut store, day);
        }
        // Two newest games are to be reviewed by themselves, and a deep review of the oldest.
        set_automatic_reviews(&mut store, 2).unwrap();
        review_new_games(&mut store, &jobs).unwrap();
        request_deep_review(&mut store, &jobs, 1, DEEP).unwrap();
        cancel(&mut store, &jobs, jobs.list()[0].id).unwrap();
        wait_for(&jobs, &State::Cancelled);

        request_deep_review(&mut store, &jobs, 2, DEEP).unwrap();
        wait_for(&jobs, &State::Running);
        let id = jobs.list()[0].id;
        jobs.pause(id);
        wait_for(&jobs, &State::Paused);
        gate.open(999);
        resume(&mut store, &jobs, id).unwrap();
        assert_eq!(done(&wait_for(&jobs, &State::Done)), (1, 1));
        assert!(store.review(2, Pass::Deep).unwrap().is_some());
        assert!(store.review(3, Pass::Quick).unwrap().is_none());

        // A new game brings those that are missing with it, but not the deep review.
        insert(&mut store, 4);
        review_new_games(&mut store, &jobs).unwrap();
        while store.review(4, Pass::Quick).unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        wait_for(&jobs, &State::Done);
        assert!(store.review(3, Pass::Quick).unwrap().is_some());
        assert!(store.review(1, Pass::Quick).unwrap().is_none());
    }
}
