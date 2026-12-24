//! Reviews the newest games of the library by itself (FR-REV-01).

use chesson_engine::Urgency;
use chesson_store::{Store, StoreError};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{ReviewError, Reviewer, Sheet};

/// The name of the setting. Its value is how many of the newest games are reviewed, or 0 for none.
const SETTING: &str = "automatic_reviews";
const DEFAULT: u32 = 20;

/// How many of the newest games are reviewed without being asked for. 0 turns it off.
///
/// # Errors
/// Fails on database errors.
pub fn automatic_reviews(store: &Store) -> Result<u32, StoreError> {
    let games = store.setting(SETTING)?.and_then(|games| games.parse().ok());
    Ok(games.unwrap_or(DEFAULT))
}

/// Changes [`automatic_reviews`].
///
/// # Errors
/// Fails on database errors.
pub fn set_automatic_reviews(store: &mut Store, games: u32) -> Result<(), StoreError> {
    store.set_setting(SETTING, &games.to_string())
}

/// How far the reviews of the newest games are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewestReport {
    /// Games that were reviewed.
    pub done: u64,
    /// Those and the ones that are still to come.
    pub of: u64,
}

/// Reviews the newest games that have no review yet, the newest first. Looks for them again after each one, because more
/// may have come in. Each review is kept as soon as it is done, so what was done is never done again (NFR-REL-06).
///
/// # Errors
/// Fails if it is cancelled, the engine fails, or the library can't be read or written.
pub fn review_newest(
    reviewer: &Reviewer,
    store: &mut Store,
    report: &mut NewestReport,
    is_cancelled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(&NewestReport),
) -> Result<(), ReviewError> {
    let mut unreadable = Vec::new();
    loop {
        let mut open = store.unreviewed(automatic_reviews(store)?)?;
        open.retain(|game| !unreadable.contains(game));
        report.of = report.done + open.len() as u64;
        on_progress(report);
        let Some(&id) = open.first() else {
            return Ok(());
        };
        if is_cancelled() {
            return Err(ReviewError::Cancelled);
        }
        // It may have been deleted a moment ago. Then it isn't in the next list.
        let Some(game) = store.game(id)? else {
            continue;
        };
        let mut sheet = match Sheet::new(&game.pgn) {
            Ok(sheet) => sheet,
            Err(error) => {
                warn!(game = id, "can't be reviewed: {error}");
                unreadable.push(id);
                continue;
            }
        };
        reviewer.fill(&mut sheet, Urgency::Later, is_cancelled, &mut |_| {})?;
        let review = sheet.review()?;
        if let Some(made_with) = sheet.made_with()
            && store.save_review(id, &made_with, &review, &sheet.insights(&review)?)?
        {
            report.done += 1;
        } else if store.game(id)?.is_some_and(|now| now == game) {
            // The stored text and the stored moves of a game don't agree. Trying again wouldn't change that.
            warn!(game = id, "the review doesn't fit the game");
            unreadable.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use chesson_core::PgnGames;
    use chesson_store::{Inserted, NewGame};

    use super::*;
    use crate::testing::Scripted;

    fn insert(store: &mut Store, day: u32) -> i64 {
        let pgn = format!("[Date \"2026.12.{day:02}\"]\n\n1. e4 e5 2. Nf3 Nc6 *");
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &game.parse().unwrap(),
        };
        match store.insert_games(&[game]).unwrap()[0] {
            Inserted::New(id) => id,
            other => panic!("{other:?}"),
        }
    }

    // Verifies: FR-REV-01
    #[test]
    fn the_newest_games_are_reviewed_and_no_more() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(automatic_reviews(&store).unwrap(), 20);
        let games: Vec<i64> = (1..=25).map(|day| insert(&mut store, day)).collect();
        let reviewer = Reviewer::new(Scripted::default());
        let mut report = NewestReport::default();
        let mut seen = Vec::new();
        let run = review_newest(&reviewer, &mut store, &mut report, &|| false, &mut |r| {
            seen.push((r.done, r.of));
        });
        run.unwrap();
        assert_eq!(report, NewestReport { done: 20, of: 20 });
        assert_eq!((seen[0], seen[7]), ((0, 20), (7, 20)));
        for (i, &game) in games.iter().enumerate() {
            let accuracy = store.summary(game).unwrap().unwrap().accuracy;
            assert_eq!(accuracy.white.is_some(), i >= 5, "game {i}");
        }

        set_automatic_reviews(&mut store, 0).unwrap();
        insert(&mut store, 30);
        let mut report = NewestReport::default();
        review_newest(&reviewer, &mut store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert_eq!(report, NewestReport::default());
    }

    // Verifies: NFR-REL-06
    #[test]
    fn no_game_is_reviewed_twice() {
        let mut store = Store::open_in_memory().unwrap();
        for day in 1..=4 {
            insert(&mut store, day);
        }
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let reviewer = Reviewer::new(searcher);
        let mut report = NewestReport::default();
        // The app is closed in the middle of the third game.
        let looks = Cell::new(0);
        let is_closing = || {
            looks.set(looks.get() + 1);
            looks.get() > 15
        };
        let run = review_newest(&reviewer, &mut store, &mut report, &is_closing, &mut |_| {});
        assert!(matches!(run, Err(ReviewError::Cancelled)), "{run:?}");
        assert_eq!(report.done, 2);
        let before = asked.lock().unwrap().len();
        assert!((11..15).contains(&before), "{before}");

        review_newest(&reviewer, &mut store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert_eq!(report, NewestReport { done: 4, of: 4 });
        // Five positions for each of the other two.
        assert_eq!(asked.lock().unwrap().len(), before + 10);
    }

    // Verifies: NFR-REL-02
    #[test]
    fn an_engine_that_stops_ends_it_with_a_reason() {
        let mut store = Store::open_in_memory().unwrap();
        insert(&mut store, 1);
        let reviewer = Reviewer::new(Scripted::stopping_after(3));
        let mut report = NewestReport::default();
        let run = review_newest(&reviewer, &mut store, &mut report, &|| false, &mut |_| {});
        assert_eq!(
            run.unwrap_err().to_string(),
            "the engine stopped twice at the same position"
        );
        assert_eq!(store.unreviewed(9).unwrap().len(), 1);
    }
}
