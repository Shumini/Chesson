//! The player's attempts at puzzles, and what follows from them: the puzzle rating and how well each theme goes.

use std::time::Duration;

use chesson_training::{
    rating::{Attempt, Rating},
    rush::Kind,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};

use crate::{Store, StoreError, first_start::FIRST_RATING, plans, settings::setting};

/// The mode of puzzles near the player's strength, which change their puzzle rating.
const RATED: &str = "rated";

/// A finished attempt at a puzzle. It is a solved one if every move was right at the first try, without help.
#[derive(Debug, Clone, PartialEq)]
pub struct PuzzleAttempt<P> {
    /// The puzzle: a [`RatedPuzzle`], or the position of an own mistake.
    pub puzzle: P,
    /// Whether the player solved it.
    pub solved: bool,
    /// When it ended, in Unix time in milliseconds.
    pub finished_at: i64,
    /// How long the player thought.
    pub duration: Duration,
    /// The task of the day's plan that it counts for, until that is finished.
    pub task: Option<i64>,
}

/// What an attempt keeps of its puzzle.
#[derive(Debug, Clone, PartialEq)]
pub struct RatedPuzzle<'a> {
    /// Its id at Lichess.
    pub id: &'a str,
    /// Its rating.
    pub rating: f64,
    /// How uncertain that is.
    pub deviation: f64,
    /// Its themes, as Lichess writes them, such as `mateIn2`.
    pub themes: &'a [String],
}

/// The player's puzzle rating after one of their attempts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatedAttempt {
    /// When the attempt ended, in Unix time in milliseconds.
    pub finished_at: i64,
    /// The rating since then.
    pub rating: Rating,
    /// How many points the attempt brought or cost.
    pub change: f64,
}

/// How the player's rated puzzles went so far.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PuzzleHistory {
    /// How many attempts there were.
    pub attempts: u64,
    /// How many of them solved the puzzle.
    pub solved: u64,
    /// The rating after each attempt, the first one first. Only some of them if there are many, evenly spread, with the
    /// first and the last.
    pub ratings: Vec<RatedAttempt>,
}

/// How the player does at the puzzles with one theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeResults {
    /// The theme, as Lichess writes it.
    pub theme: String,
    /// How many attempts there were.
    pub attempts: u64,
    /// How many of them solved the puzzle.
    pub solved: u64,
}

impl Store {
    /// Stores a finished attempt at a rated puzzle, and changes the player's puzzle rating by it.
    ///
    /// # Errors
    /// Fails if no puzzle can have that rating, and on database errors. Then nothing is stored.
    pub fn rate_puzzle(
        &mut self,
        attempt: &PuzzleAttempt<RatedPuzzle<'_>>,
    ) -> Result<RatedAttempt, StoreError> {
        let puzzle = &attempt.puzzle;
        let result = Attempt::new(puzzle.rating, puzzle.deviation, attempt.solved)?;
        // Immediate, so that the rating can't change between reading it and writing the next.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before = rating(&tx)?;
        let after = before.after(&[result]);
        let change = after.points() - before.points();
        keep(&tx, attempt, As::Rated { after, change })?;
        tx.commit()?;
        Ok(RatedAttempt {
            finished_at: attempt.finished_at,
            rating: after,
            change,
        })
    }

    /// Stores a finished attempt at a puzzle in a rush. The first one of a run has no `run` yet: the answer is the number
    /// of the run, for those that follow.
    ///
    /// # Errors
    /// Fails if there is no such run, and on database errors. Then nothing is stored.
    pub fn keep_rush_attempt(
        &mut self,
        kind: Kind,
        run: Option<i64>,
        attempt: &PuzzleAttempt<RatedPuzzle<'_>>,
    ) -> Result<i64, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let run = match run {
            Some(run) => run,
            None => tx.query_row(
                "INSERT INTO puzzle_runs (kind) VALUES (?1) RETURNING number",
                [kind.as_str()],
                |row| row.get(0),
            )?,
        };
        keep(&tx, attempt, As::Rush { run })?;
        tx.commit()?;
        Ok(run)
    }

    /// The most puzzles that the player has solved in one run of this kind. `None` before the first one.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn best_rush(&self, kind: Kind) -> Result<Option<u32>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT max(solved) FROM (
                 SELECT sum(solved) AS solved FROM puzzle_runs
                 JOIN puzzle_attempts ON run = puzzle_runs.number WHERE kind = ?1 GROUP BY run
             )",
        )?;
        Ok(stmt.query_row([kind.as_str()], |row| row.get(0))?)
    }

    /// The player's puzzle rating. Before the first attempt it is where every player starts.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn puzzle_rating(&self) -> Result<Rating, StoreError> {
        rating(&self.conn)
    }

    /// How the rated puzzles went, with at most `most` ratings, which is 2 or more.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn puzzle_history(&self, most: u32) -> Result<PuzzleHistory, StoreError> {
        let count = |sql: &str| -> rusqlite::Result<i64> {
            self.conn
                .prepare_cached(sql)?
                .query_row([RATED], |row| row.get(0))
        };
        let attempts = count("SELECT count(*) FROM puzzle_attempts WHERE mode = ?1")?;
        let solved = count("SELECT count(*) FROM puzzle_attempts WHERE mode = ?1 AND solved")?;
        // An attempt is taken when a step ends at it. Of 5 attempts in 2 steps, those are the first, third and fifth.
        let steps = i64::from(most.max(2)) - 1;
        let mut stmt = self.conn.prepare_cached(
            "SELECT rating, deviation, volatility, finished_at, rating_change FROM (
                 SELECT *, row_number() OVER (ORDER BY number) - 1 AS place FROM puzzle_attempts WHERE mode = ?1
             )
             WHERE place = 0 OR ?2 <= ?3 OR place * ?3 / (?2 - 1) > (place - 1) * ?3 / (?2 - 1)
             ORDER BY place",
        )?;
        let mut rows = stmt.query(params![RATED, attempts, steps])?;
        let mut ratings = Vec::new();
        while let Some(row) = rows.next()? {
            ratings.push(RatedAttempt {
                rating: read_rating(row)?,
                finished_at: row.get(3)?,
                change: row.get(4)?,
            });
        }
        let number = |count| u64::try_from(count).unwrap_or(0);
        Ok(PuzzleHistory {
            attempts: number(attempts),
            solved: number(solved),
            ratings,
        })
    }

    /// The results for each theme that the player has met, by its name, in rated puzzles and in a rush.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn puzzle_themes(&self) -> Result<Vec<ThemeResults>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT theme, count(*), sum(solved) FROM puzzle_attempt_themes
             JOIN puzzle_attempts ON number = attempt GROUP BY theme ORDER BY theme",
        )?;
        let count = |row: &Row<'_>, column| {
            row.get(column)
                .map(|count: i64| u64::try_from(count).unwrap_or(0))
        };
        let rows = stmt.query_map([], |row| {
            Ok(ThemeResults {
                theme: row.get(0)?,
                attempts: count(row, 1)?,
                solved: count(row, 2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Whether the player has finished an attempt at this puzzle.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn has_tried(&self, puzzle: &str) -> Result<bool, StoreError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT 1 FROM puzzle_attempts WHERE puzzle = ?1")?;
        Ok(stmt.exists([puzzle])?)
    }

    /// Whether the player solved this puzzle the last time. `None` if they haven't tried it.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn last_result(&self, puzzle: &str) -> Result<Option<bool>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT solved FROM puzzle_attempts WHERE puzzle = ?1 ORDER BY finished_at DESC LIMIT 1",
        )?;
        Ok(stmt.query_row([puzzle], |row| row.get(0)).optional()?)
    }
}

/// What an attempt was part of.
#[derive(Clone, Copy)]
enum As {
    /// A puzzle that changes the player's rating.
    Rated { after: Rating, change: f64 },
    /// A puzzle in this run of a rush.
    Rush { run: i64 },
}

fn keep(
    tx: &Transaction<'_>,
    attempt: &PuzzleAttempt<RatedPuzzle<'_>>,
    part: As,
) -> Result<(), StoreError> {
    let puzzle = &attempt.puzzle;
    let (mode, run, rated) = match part {
        As::Rated { after, change } => (RATED, None, Some((after, change))),
        As::Rush { run } => ("rush", Some(run), None),
    };
    let number: i64 = tx.query_row(
        "INSERT INTO puzzle_attempts (puzzle, puzzle_rating, puzzle_deviation, mode, run, solved, finished_at,
                                      duration_ms, rating, deviation, volatility, rating_change, task)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         RETURNING number",
        params![
            puzzle.id,
            puzzle.rating,
            puzzle.deviation,
            mode,
            run,
            attempt.solved,
            attempt.finished_at,
            milliseconds(attempt.duration),
            rated.map(|(after, _)| after.points()),
            rated.map(|(after, _)| after.deviation()),
            rated.map(|(after, _)| after.volatility()),
            rated.map(|(_, change)| change),
            plans::open_task(tx, attempt.task)?,
        ],
        |row| row.get(0),
    )?;
    keep_themes(tx, number, puzzle.themes)?;
    plans::count(tx, attempt.task, attempt.finished_at)
}

/// Stores the themes of the puzzle that this attempt was about.
pub(crate) fn keep_themes(
    tx: &Transaction<'_>,
    attempt: i64,
    themes: &[String],
) -> Result<(), StoreError> {
    for theme in themes {
        tx.execute(
            "INSERT OR IGNORE INTO puzzle_attempt_themes (theme, attempt) VALUES (?1, ?2)",
            params![theme, attempt],
        )?;
    }
    Ok(())
}

pub(crate) fn milliseconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// The rating after the last rated attempt. Before the first one, it is what the player said about themselves.
fn rating(conn: &Connection) -> Result<Rating, StoreError> {
    let last = conn
        .prepare_cached(
            "SELECT rating, deviation, volatility FROM puzzle_attempts
             WHERE mode = ?1 ORDER BY number DESC LIMIT 1",
        )?
        .query_row([RATED], |row| Ok(read_rating(row)))
        .optional()?;
    if let Some(last) = last {
        return last;
    }
    let first = setting(conn, FIRST_RATING)?.and_then(|points| points.parse().ok());
    let first = first.and_then(|points| Rating::starting_at(points).ok());
    Ok(first.unwrap_or_default())
}

/// Reads a rating from the first three columns.
fn read_rating(row: &Row<'_>) -> Result<Rating, StoreError> {
    Ok(Rating::new(row.get(0)?, row.get(1)?, row.get(2)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000_000;

    fn themes(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn attempt<'a>(
        id: &'a str,
        themes: &'a [String],
        solved: bool,
    ) -> PuzzleAttempt<RatedPuzzle<'a>> {
        PuzzleAttempt {
            puzzle: RatedPuzzle {
                id,
                rating: 1500.0,
                deviation: 80.0,
                themes,
            },
            solved,
            finished_at: NOW,
            duration: Duration::from_millis(12_345),
            task: None,
        }
    }

    // Verifies: FR-TAC-12
    #[test]
    fn an_attempt_is_one_record_with_all_of_it() {
        let mut store = Store::open_in_memory().unwrap();
        let fork = themes(&["fork", "short"]);
        let before = store.puzzle_rating().unwrap();
        assert_eq!(before, Rating::default());
        let rated = store.rate_puzzle(&attempt("00sHx", &fork, true)).unwrap();
        assert_eq!(store.puzzle_rating().unwrap(), rated.rating);
        assert!(rated.change > 0.0);

        let row = store
            .conn
            .query_row(
                "SELECT count(*), puzzle, puzzle_rating, puzzle_deviation, mode, solved, finished_at, duration_ms,
                        rating_change, length(id), (SELECT group_concat(theme) FROM puzzle_attempt_themes)
                 FROM puzzle_attempts",
                [],
                |r| {
                    let puzzle: (i64, String, f64, f64) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
                    let result: (String, bool, i64, i64) = (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?);
                    let rest: (f64, i64, String) = (r.get(8)?, r.get(9)?, r.get(10)?);
                    Ok((puzzle, result, rest))
                },
            )
            .unwrap();
        assert_eq!(
            row,
            (
                (1, "00sHx".to_owned(), 1500.0, 80.0),
                ("rated".to_owned(), true, NOW, 12_345),
                (rated.change, 16, "fork,short".to_owned()),
            )
        );
    }

    // Verifies: FR-TAC-02
    #[test]
    fn each_attempt_goes_on_from_the_rating_before() {
        let mut store = Store::open_in_memory().unwrap();
        let mut expected = Rating::default();
        let mut history = Vec::new();
        for solved in [true, false, false, true] {
            let rated = store.rate_puzzle(&attempt("a", &[], solved)).unwrap();
            let before = expected;
            expected = before.after(&[Attempt::new(1500.0, 80.0, solved).unwrap()]);
            assert_eq!(rated.rating, expected);
            assert_eq!(rated.change > 0.0, solved);
            history.push(rated);
        }
        let expected = PuzzleHistory {
            attempts: 4,
            solved: 2,
            ratings: history,
        };
        assert_eq!(store.puzzle_history(4).unwrap(), expected);
    }

    // Verifies: FR-TOD-08
    #[test]
    fn the_newest_attempt_says_whether_a_puzzle_is_solved() {
        let mut store = Store::open_in_memory().unwrap();
        for (finished_at, solved, expected) in
            [(5, false, false), (9, true, true), (7, false, true)]
        {
            let attempt = PuzzleAttempt {
                finished_at,
                ..attempt("a", &[], solved)
            };
            store.rate_puzzle(&attempt).unwrap();
            assert_eq!(store.last_result("a").unwrap(), Some(expected));
        }
        assert_eq!(store.last_result("b").unwrap(), None);
    }

    // Verifies: FR-TAC-02
    #[test]
    fn a_long_history_is_thinned_out_evenly() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(store.puzzle_history(5).unwrap(), PuzzleHistory::default());
        for (attempts, places) in [
            (1, vec![1]),
            (5, vec![1, 2, 3, 4, 5]),
            (6, vec![1, 3, 4, 5, 6]),
            (9, vec![1, 3, 5, 7, 9]),
            (100, vec![1, 26, 51, 76, 100]),
        ] {
            while store.puzzle_history(2).unwrap().attempts < attempts {
                let mut attempt = attempt("a", &[], true);
                attempt.finished_at = store.puzzle_history(2).unwrap().attempts.cast_signed() + 1;
                store.rate_puzzle(&attempt).unwrap();
            }
            let history = store.puzzle_history(5).unwrap();
            let shown: Vec<i64> = history.ratings.iter().map(|r| r.finished_at).collect();
            assert_eq!(shown, places, "{attempts}");
        }
    }

    // Verifies: FR-TAC-07, FR-TAC-12
    #[test]
    fn a_rush_keeps_each_attempt_and_the_best_score() {
        let mut store = Store::open_in_memory().unwrap();
        let fork = themes(&["fork"]);
        let rated = store.rate_puzzle(&attempt("a", &fork, true)).unwrap();
        let bests = |store: &Store| Kind::ALL.map(|kind| store.best_rush(kind).unwrap());
        assert_eq!(bests(&store), [None; 3]);
        let mut play = |kind, results: &[bool]| {
            let mut run = None;
            for &solved in results {
                let attempt = attempt("b", &fork, solved);
                run = Some(store.keep_rush_attempt(kind, run, &attempt).unwrap());
            }
            bests(&store)
        };
        assert_eq!(play(Kind::ThreeMinutes, &[false]), [Some(0), None, None]);
        let two = play(Kind::ThreeMinutes, &[true, false, true]);
        assert_eq!(two, [Some(2), None, None]);
        // A worse run changes nothing, and each kind has its own.
        assert_eq!(play(Kind::ThreeMinutes, &[true]), two);
        let five = play(Kind::Survival, &[true, true, true]);
        assert_eq!(five, [Some(2), None, Some(3)]);

        let one = |sql| -> i64 { store.conn.query_row(sql, [], |row| row.get(0)).unwrap() };
        assert_eq!(one("SELECT count(*) FROM puzzle_attempts"), 9);
        assert_eq!(one("SELECT count(DISTINCT id) FROM puzzle_runs"), 4);
        let kept = "SELECT count(*) FROM puzzle_attempts WHERE mode = 'rush' AND puzzle = 'b' AND duration_ms = 12345
                    AND rating_change IS NULL";
        assert_eq!(one(kept), 8);
        // The rating is that of the rated ones, and themes are met in both.
        assert_eq!(store.puzzle_rating().unwrap(), rated.rating);
        assert_eq!(store.puzzle_history(9).unwrap().attempts, 1);
        let fork = &store.puzzle_themes().unwrap()[0];
        assert_eq!((fork.attempts, fork.solved), (9, 7));
        assert!(store.has_tried("b").unwrap());
        // A run that doesn't exist gets nothing.
        let lost = store.keep_rush_attempt(Kind::Survival, Some(99), &attempt("c", &[], true));
        assert!(lost.is_err() && !store.has_tried("c").unwrap());
    }

    // Verifies: FR-TAC-03
    #[test]
    fn the_results_of_a_theme_are_those_of_the_attempts_with_it() {
        let mut store = Store::open_in_memory().unwrap();
        let attempts = [
            (themes(&["fork", "short"]), true),
            // A pack that names a theme twice counts it once.
            (themes(&["fork", "mateIn2", "fork"]), false),
            (themes(&["short"]), true),
            (themes(&[]), true),
        ];
        for (themes, solved) in &attempts {
            store.rate_puzzle(&attempt("a", themes, *solved)).unwrap();
        }
        let expected = ["fork", "mateIn2", "short"].map(|theme| {
            let with = |solved: bool| {
                let filtered = attempts
                    .iter()
                    .filter(|(themes, s)| themes.iter().any(|t| t == theme) && (*s || !solved));
                filtered.count() as u64
            };
            ThemeResults {
                theme: theme.to_owned(),
                attempts: with(false),
                solved: with(true),
            }
        });
        assert_eq!(store.puzzle_themes().unwrap(), expected);
    }

    #[test]
    fn a_puzzle_with_an_impossible_rating_stores_nothing() {
        let mut store = Store::open_in_memory().unwrap();
        let mut attempt = attempt("a", &[], true);
        attempt.puzzle.deviation = 0.0;
        assert!(matches!(
            store.rate_puzzle(&attempt),
            Err(StoreError::Rating(_))
        ));
        assert!(!store.has_tried("a").unwrap());
        attempt.puzzle.deviation = 80.0;
        store.rate_puzzle(&attempt).unwrap();
        assert!(store.has_tried("a").unwrap());
        assert!(!store.has_tried("b").unwrap());
    }
}
