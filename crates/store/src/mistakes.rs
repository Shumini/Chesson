//! The puzzles from the player's own mistakes (FR-TAC-05). A review says where they are.

use chesson_analysis::Insight;
use rusqlite::{OptionalExtension, Transaction, named_params, params};

use crate::{
    PuzzleAttempt, Store, StoreError,
    names::MINE,
    plans,
    puzzles::{keep_themes, milliseconds},
};

/// A position in which the player went wrong, and one other move was clearly the best.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnMistake {
    /// The first four fields of its FEN.
    pub position: String,
    /// The game in which it happened, or the newest one if it happened again.
    pub game: i64,
    /// The half-move that was wrong.
    pub ply: u32,
}

/// How far the player got with their own mistakes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnMistakes {
    /// How many games are reviewed, those of others included.
    pub reviewed: u32,
    /// How many of them are the player's.
    pub mine: u32,
    /// How many puzzles there are in these.
    pub puzzles: u32,
    /// How many of them the player solved the last time.
    pub solved: u32,
}

/// The puzzles, each position once, and how the player did there the last time. Uses `:own` of [`MINE`].
fn all() -> String {
    format!(
        "WITH happened AS (
             SELECT position, games.id AS game, ply, played_on, started_at, row_number() OVER (
                 PARTITION BY position ORDER BY played_on DESC NULLS LAST, started_at DESC NULLS LAST, games.id DESC
             ) AS nth
             FROM mistakes JOIN shown_reviews ON shown_reviews.id = review_id JOIN counted_games AS games ON games.id = game_id
             WHERE plain_name(CASE side WHEN 'white' THEN white ELSE black END) IN ({MINE})
         ),
         tried AS (
             -- SQLite takes the other columns from the row with the maximum.
             SELECT puzzle, solved, max(number) AS number FROM puzzle_attempts WHERE mode = 'mistake' GROUP BY puzzle
         ),
         puzzles AS (
             SELECT * FROM happened LEFT JOIN tried ON puzzle = position WHERE nth = 1
         )"
    )
}

impl Store {
    /// The puzzle that the player gets next: one that they never tried, from their newest game, then the one that they
    /// failed longest ago, and then the one that they solved longest ago. `last` is the one before, which only comes
    /// again if there is no other. `None` if there is none at all.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn next_mistake(&self, last: Option<&str>) -> Result<Option<OwnMistake>, StoreError> {
        let own = self.own_name()?;
        let mut stmt = self.conn.prepare_cached(&format!(
            "{} SELECT position, game, ply FROM puzzles
             ORDER BY position IS :last, solved NULLS FIRST, number,
                 played_on DESC NULLS LAST, started_at DESC NULLS LAST, game DESC, ply LIMIT 1",
            all()
        ))?;
        let next = stmt.query_row(named_params! { ":own": own, ":last": last }, |row| {
            Ok(OwnMistake {
                position: row.get(0)?,
                game: row.get(1)?,
                ply: row.get(2)?,
            })
        });
        Ok(next.optional()?)
    }

    /// Whether this is still one of the player's mistakes. It no longer is once its game is gone, also if the position is
    /// a puzzle from another game as well.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn is_mistake(&self, mistake: &OwnMistake) -> Result<bool, StoreError> {
        let own = self.own_name()?;
        let mut stmt = self.conn.prepare_cached(&format!(
            "{} SELECT 1 FROM happened WHERE position = :position AND game = :game AND ply = :ply",
            all()
        ))?;
        let OwnMistake {
            position,
            game,
            ply,
        } = mistake;
        Ok(stmt.exists(
            named_params! { ":own": own, ":position": position, ":game": game, ":ply": ply },
        )?)
    }

    /// How far the player got.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn own_mistakes(&self) -> Result<OwnMistakes, StoreError> {
        let own = self.own_name()?;
        let mut stmt = self.conn.prepare_cached(&format!(
            "{}, reviewed AS (
                 SELECT plain_name(white) IN ({MINE}) OR plain_name(black) IN ({MINE}) AS mine
                 FROM shown_reviews JOIN counted_games AS games ON games.id = game_id
             )
             SELECT (SELECT count(*) FROM reviewed), (SELECT count(*) FROM reviewed WHERE mine),
                    (SELECT count(*) FROM puzzles), (SELECT count(*) FROM puzzles WHERE solved)",
            all()
        ))?;
        let counts = stmt.query_row(named_params! { ":own": own }, |row| {
            Ok(OwnMistakes {
                reviewed: row.get(0)?,
                mine: row.get(1)?,
                puzzles: row.get(2)?,
                solved: row.get(3)?,
            })
        })?;
        Ok(counts)
    }

    /// Stores a finished attempt at one of them, by its position, with its themes as Lichess writes them. The puzzle
    /// rating stays as it is.
    ///
    /// # Errors
    /// Fails on database errors. Then nothing is stored.
    pub fn keep_mistake_attempt(
        &mut self,
        attempt: &PuzzleAttempt<&str>,
        themes: &[String],
    ) -> Result<(), StoreError> {
        let tx = plans::immediate(&mut self.conn)?;
        let number: i64 = tx.query_row(
            "INSERT INTO puzzle_attempts (puzzle, mode, solved, finished_at, duration_ms, task)
             VALUES (?1, 'mistake', ?2, ?3, ?4, ?5)
             RETURNING number",
            params![
                attempt.puzzle,
                attempt.solved,
                attempt.finished_at,
                milliseconds(attempt.duration),
                plans::open_task(&tx, attempt.task)?,
            ],
            |row| row.get(0),
        )?;
        keep_themes(&tx, number, themes)?;
        plans::count(&tx, attempt.task, attempt.finished_at)?;
        Ok(tx.commit()?)
    }
}

/// Writes down where a review found a puzzle. `insights` are those of its half-moves.
pub(crate) fn save(
    tx: &Transaction<'_>,
    review: i64,
    is_white_first: bool,
    insights: &[Insight],
) -> Result<(), StoreError> {
    let mut insert = tx.prepare_cached(
        "INSERT INTO mistakes (review_id, ply, side, position) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (ply, insight) in (0_u32..).zip(insights) {
        if let Some(position) = &insight.puzzle {
            // The first half-move is 1.
            let is_white = ply.is_multiple_of(2) != is_white_first;
            let side = if is_white { "white" } else { "black" };
            insert.execute(params![review, ply, side, position])?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use chesson_analysis::{BothSides, GameReview};
    use chesson_core::{GameTree, Phases};

    use super::*;
    use crate::{Inserted, MadeWith, NewGame, Search};

    /// Puts a game of Ann against someone into the library, with puzzles at these half-moves.
    fn reviewed(store: &mut Store, white: &str, day: u32, puzzles: &[(usize, &str)]) -> i64 {
        let black = if white == "Ann" { "Ben" } else { "Ann" };
        let pgn = format!(
            "[White \"{white}\"]\n[Black \"{black}\"]\n[Date \"2026.12.{day:02}\"]\n\n1. e4 e5 2. Nf3 Nc6 *"
        );
        reviewed_game(store, &pgn, puzzles)
    }

    pub(crate) fn reviewed_game(store: &mut Store, pgn: &str, puzzles: &[(usize, &str)]) -> i64 {
        let parsed = GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap().1;
        let game = NewGame {
            source: "pgn",
            pgn,
            parsed: &parsed,
        };
        let inserted = store.insert_games(&[game]).unwrap();
        let [Inserted::New(id)] = inserted[..] else {
            panic!("{inserted:?}");
        };
        review(store, id, parsed.moves.len(), puzzles);
        id
    }

    fn review(store: &mut Store, game: i64, plies: usize, puzzles: &[(usize, &str)]) {
        let position = chesson_analysis::ReviewedPosition {
            found: chesson_analysis::Found {
                score: chesson_analysis::Eval::Cp(0),
                lines: Vec::new(),
            },
            white_win: 50.0,
            played: None,
        };
        let review = GameReview {
            is_white_first: true,
            positions: vec![position; plies + 1],
            accuracy: BothSides::default(),
            rating: BothSides::default(),
            phases: Phases::default(),
        };
        let mut insights = vec![Insight::default(); plies + 1];
        for &(ply, position) in puzzles {
            insights[ply].puzzle = Some(position.to_owned());
        }
        let made_with = MadeWith {
            scoring_version: 1,
            engine: String::new(),
            search: Search::Quick { nodes: 1 },
            lines: 1,
            hash_mb: 1,
        };
        assert!(
            store
                .save_review(game, &made_with, &review, &insights)
                .unwrap()
        );
    }

    fn try_it(store: &mut Store, position: &str, solved: bool) {
        let attempt = PuzzleAttempt {
            puzzle: position,
            solved,
            finished_at: 1,
            duration: Duration::from_millis(1500),
            task: None,
        };
        store
            .keep_mistake_attempt(&attempt, &["fork".to_owned()])
            .unwrap();
    }

    fn next(store: &Store, last: Option<&str>) -> Option<String> {
        let next = store.next_mistake(last).unwrap();
        next.map(|next| next.position)
    }

    fn is_there(store: &Store, position: &str, game: i64, ply: u32) -> bool {
        let position = position.to_owned();
        let mistake = OwnMistake {
            position,
            game,
            ply,
        };
        store.is_mistake(&mistake).unwrap()
    }

    // Verifies: FR-TAC-05
    #[test]
    fn only_the_mistakes_of_the_player_are_puzzles() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(store.next_mistake(None).unwrap(), None);
        assert_eq!(store.own_mistakes().unwrap(), OwnMistakes::default());
        // White makes the odd half-moves.
        let old = reviewed(&mut store, "Ann", 1, &[(3, "a"), (4, "b")]);
        let new = reviewed(&mut store, "Ben", 2, &[(3, "c"), (4, "d")]);
        reviewed_game(
            &mut store,
            "[White \"Cid\"]\n[Black \"Dan\"]\n\n1. e4 e5 *",
            &[(2, "e")],
        );
        let counts = OwnMistakes {
            reviewed: 3,
            ..OwnMistakes::default()
        };
        // Nobody knows yet who the player is.
        assert_eq!(store.own_mistakes().unwrap(), counts);
        assert_eq!(store.next_mistake(None).unwrap(), None);

        store.set_profile_name("Ann").unwrap();
        let counts = OwnMistakes {
            mine: 2,
            puzzles: 2,
            ..counts
        };
        assert_eq!(store.own_mistakes().unwrap(), counts);
        let first = store.next_mistake(None).unwrap().unwrap();
        assert_eq!(
            (first.position.as_str(), first.game, first.ply),
            ("d", new, 4)
        );
        assert_eq!(next(&store, Some("d")).as_deref(), Some("a"));
        assert!(is_there(&store, "a", old, 3) && !is_there(&store, "b", old, 4));

        // A game that is gone, or left out, takes its puzzles along.
        store.delete_game(new).unwrap();
        assert_eq!(next(&store, None).as_deref(), Some("a"));
        store.restore_game(new).unwrap();
        assert_eq!(next(&store, None).as_deref(), Some("d"));
        // So does another review of the same game.
        review(&mut store, old, 4, &[]);
        assert!(!is_there(&store, "a", old, 3));
        assert_eq!(store.own_mistakes().unwrap().puzzles, 1);
    }

    // Verifies: FR-TAC-05
    #[test]
    fn new_puzzles_come_first_and_then_those_that_were_failed() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_profile_name("Ann").unwrap();
        let old = reviewed(&mut store, "Ann", 1, &[(3, "old")]);
        reviewed(&mut store, "Ann", 3, &[(1, "new"), (3, "newer")]);
        // The same mistake again is the same puzzle, from the newest game.
        let again = reviewed(&mut store, "Ann", 5, &[(3, "old")]);
        assert_eq!(store.own_mistakes().unwrap().puzzles, 3);
        assert_eq!(store.next_mistake(None).unwrap().unwrap().game, again);
        // Without that game it is one from the older game, and no longer the one that was on the board.
        store.delete_game(again).unwrap();
        assert!(is_there(&store, "old", old, 3) && !is_there(&store, "old", again, 3));
        store.restore_game(again).unwrap();

        try_it(&mut store, "old", false);
        assert_eq!(next(&store, Some("old")).as_deref(), Some("new"));
        try_it(&mut store, "new", true);
        assert_eq!(next(&store, Some("new")).as_deref(), Some("newer"));
        try_it(&mut store, "newer", false);
        // Two were failed, the older one first, but none comes twice in a row.
        assert_eq!(next(&store, Some("newer")).as_deref(), Some("old"));
        assert_eq!(next(&store, Some("old")).as_deref(), Some("newer"));
        for solved in ["old", "newer"] {
            try_it(&mut store, solved, true);
        }
        assert_eq!(next(&store, None).as_deref(), Some("new"));
        assert_eq!(store.own_mistakes().unwrap().solved, 3);
        // Only the last attempt counts.
        try_it(&mut store, "new", false);
        assert_eq!(store.own_mistakes().unwrap().solved, 2);
        assert_eq!(next(&store, None).as_deref(), Some("new"));
    }

    // Verifies: FR-TAC-05
    #[test]
    fn the_only_puzzle_comes_again() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_profile_name("Ann").unwrap();
        reviewed(&mut store, "Ann", 1, &[(3, "a")]);
        try_it(&mut store, "a", true);
        assert_eq!(next(&store, Some("a")).as_deref(), Some("a"));
    }

    // Verifies: FR-TAC-12
    #[test]
    fn an_attempt_is_one_record_and_leaves_the_rating_alone() {
        let mut store = Store::open_in_memory().unwrap();
        let rating = store.puzzle_rating().unwrap();
        try_it(&mut store, "8/8/8/8/8/8/8/8 w - -", false);
        let kept: (String, String, bool, i64, i64, bool) = store
            .conn
            .query_row(
                "SELECT puzzle, mode, solved, finished_at, duration_ms,
                        coalesce(puzzle_rating, puzzle_deviation, run, rating, rating_change) IS NULL
                 FROM puzzle_attempts",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .unwrap();
        let position = "8/8/8/8/8/8/8/8 w - -".to_owned();
        assert_eq!(kept, (position, "mistake".to_owned(), false, 1, 1500, true));
        assert_eq!(store.puzzle_rating().unwrap(), rating);
        assert_eq!(store.puzzle_history(9).unwrap().attempts, 0);
        let themes = store.puzzle_themes().unwrap();
        let fork = themes.first().map(|t| (&*t.theme, t.attempts, t.solved));
        assert_eq!((themes.len(), fork), (1, Some(("fork", 1, 0))));
    }
}
