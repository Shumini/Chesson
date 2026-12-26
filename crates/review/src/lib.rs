//! Reviews games (FR-REV-01): asks the engines about every position, has the moves judged, and keeps the result.
//!
//! A [`Sheet`] is one game with what is known about it so far. A [`Reviewer`] fills it in. [`review_queue`] does that
//! for the newest games of the library and those that the player asked for, one after another, and a [`Session`] for the
//! game that the player has open.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod annotate;
mod estimate;
mod lesson;
mod method;
mod queue;
mod session;
mod sheet;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

use std::{
    cell::Cell,
    fmt::{self, Debug, Formatter},
    sync::Arc,
};

use chesson_analysis::Line;
use chesson_core::CoreError;
use chesson_engine::{Failure, PoolError, Recipe, Run, Searcher, Urgency};
use chesson_store::{Look, StoreError};
use thiserror::Error;

pub use annotate::annotate;
pub use estimate::{Choice, Offer, deeper_choices, offered_reviews};
pub use lesson::{KeyMoment, Lesson};
pub use method::{DEPTHS, Method, QUICK, SECONDS};
pub use queue::{
    Now, QueueReport, automatic_reviews, leave_reviews, open_reviews, queue_deep_review,
    queue_reviews, review_queue, set_automatic_reviews, take_up_new_games, take_up_reviews,
};
pub use session::{Opened, Session, Status, Stored};
pub use sheet::Sheet;

/// Why a game has no review, or only a part of one.
#[derive(Debug, Error)]
pub enum ReviewError {
    /// Nobody wants it any more.
    #[error("the review was cancelled")]
    Cancelled,
    /// The engine's program is missing or can't be started.
    #[error("the engine could not be started")]
    NoEngine,
    /// The engine failed twice, the second time without getting any further.
    #[error("the engine stopped twice")]
    EngineStopped {
        /// The last lines it wrote to its error output.
        last_words: Vec<String>,
    },
    /// The game can't be read.
    #[error("the game can't be reviewed: {0}")]
    Game(#[from] CoreError),
    /// The library can't be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<PoolError> for ReviewError {
    fn from(error: PoolError) -> Self {
        match error {
            PoolError::Cancelled => Self::Cancelled,
            PoolError::Failed {
                failure: Failure::NotStarted,
                ..
            } => Self::NoEngine,
            PoolError::Failed { last_words, .. } => Self::EngineStopped { last_words },
        }
    }
}

/// Fills in sheets. Clones share the same engines.
#[derive(Clone)]
pub struct Reviewer {
    searcher: Arc<dyn Searcher>,
    method: Method,
}

impl Debug for Reviewer {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reviewer")
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

impl Reviewer {
    /// Makes quick reviews with these engines.
    pub fn new(searcher: impl Searcher + 'static) -> Self {
        Self {
            searcher: Arc::new(searcher),
            method: QUICK,
        }
    }

    /// Reviews in another way.
    #[must_use]
    pub fn with(mut self, method: Method) -> Self {
        self.method = method;
        self
    }

    /// How many engines work on the reviews in the background, when nothing else is to do.
    pub fn background_engines(&self) -> usize {
        self.searcher.engines(Urgency::Later)
    }

    /// While this is on, the reviews in the background take up only one core, because the live analysis needs the rest.
    pub fn hold_back(&self, is_held_back: bool) {
        self.searcher.hold_back(is_held_back);
    }

    /// Finds out what the sheet doesn't know yet: the best line of every position, and then more where that isn't enough
    /// to judge the move. Calls `on_progress` after each position and each kind of closer look, and `is_cancelled` at
    /// least ten times a second. What was found stays in the sheet whatever happens, so another call goes on from there.
    ///
    /// # Errors
    /// Fails if it is cancelled or the engine fails.
    pub fn fill(
        &self,
        sheet: &mut Sheet,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(&Sheet),
    ) -> Result<(), ReviewError> {
        sheet.use_method(self.method);
        loop {
            let is_other_engine = Cell::new(false);
            let is_over = || is_cancelled() || is_other_engine.get();
            let work = Fill {
                reviewer: self,
                urgency,
                is_over: &is_over,
                is_other_engine: &is_other_engine,
            };
            let end = work.run(sheet, on_progress);
            // Then the sheet has forgotten all that came from the engine before.
            if !is_other_engine.get() {
                return end;
            }
        }
    }
}

/// One go at filling a sheet.
struct Fill<'a> {
    reviewer: &'a Reviewer,
    urgency: Urgency,
    is_over: &'a dyn Fn() -> bool,
    /// Set when an answer comes from another engine than those before.
    is_other_engine: &'a Cell<bool>,
}

impl Fill<'_> {
    fn run(
        &self,
        sheet: &mut Sheet,
        on_progress: &mut dyn FnMut(&Sheet),
    ) -> Result<(), ReviewError> {
        let Method {
            first,
            rivals,
            only_moves,
            lapses,
            puzzles,
            ..
        } = self.reviewer.method;
        let runs = sheet.open_runs();
        self.ask(
            sheet,
            runs,
            first,
            Some(Look::First),
            Sheet::fill,
            on_progress,
        )?;
        if sheet.done() < sheet.positions() {
            // An engine whose lines can't be played is no use.
            return Err(ReviewError::EngineStopped {
                last_words: Vec::new(),
            });
        }
        if sheet.is_complete() {
            return Ok(());
        }
        let looks = sheet.second_looks()?;
        // It takes no time, so it isn't kept.
        let runs = sheet.runs_of(&looks.rivals);
        self.ask(sheet, runs, rivals, None, Sheet::add_others, on_progress)?;
        let one_move = sheet.only_moves(&looks);
        sheet.expect_closer(one_move.len() + looks.lapses.len());
        self.look(
            sheet,
            &one_move,
            only_moves,
            Look::OnlyMove,
            Sheet::add_searched,
            on_progress,
        )?;
        let Some(puzzles) = puzzles else {
            self.look(
                sheet,
                &looks.lapses,
                lapses,
                Look::Lapse,
                Sheet::check_puzzle,
                on_progress,
            )?;
            sheet.complete();
            return Ok(());
        };
        self.look(
            sheet,
            &looks.lapses,
            lapses,
            Look::Lapse,
            Sheet::add_searched,
            on_progress,
        )?;
        let runs = sheet.runs_of(&sheet.possible_puzzles()?);
        self.ask(sheet, runs, puzzles, None, Sheet::check_puzzle, on_progress)?;
        sheet.complete();
        Ok(())
    }

    /// Looks closer at these positions, unless what that finds is known from before.
    fn look(
        &self,
        sheet: &mut Sheet,
        plies: &[usize],
        recipe: Recipe,
        look: Look,
        note: Note,
        on_progress: &mut dyn FnMut(&Sheet),
    ) -> Result<(), ReviewError> {
        let mut open = Vec::new();
        for &ply in plies {
            match sheet.known(look, ply) {
                Some(lines) => note(sheet, ply, lines),
                None => open.push(ply),
            }
        }
        let runs = sheet.runs_of(&open);
        self.ask(sheet, runs, recipe, Some(look), note, on_progress)
    }

    fn ask(
        &self,
        sheet: &mut Sheet,
        runs: Vec<Run>,
        recipe: Recipe,
        look: Option<Look>,
        note: Note,
        on_progress: &mut dyn FnMut(&Sheet),
    ) -> Result<(), ReviewError> {
        if runs.is_empty() {
            return Ok(());
        }
        let on_answer = &mut |ply, answer| {
            if self.is_other_engine.get() {
                return;
            }
            let Some(lines) = sheet.read(look, ply, answer) else {
                self.is_other_engine.set(true);
                return;
            };
            note(sheet, ply, lines);
            on_progress(sheet);
        };
        let searcher = &self.reviewer.searcher;
        searcher.search(runs, recipe, self.urgency, self.is_over, on_answer)?;
        // Also if that was the last answer.
        if self.is_other_engine.get() {
            return Err(ReviewError::Cancelled);
        }
        Ok(())
    }
}

/// What becomes of the lines that were found after so many half-moves.
type Note = fn(&mut Sheet, usize, Vec<Line>);

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use chesson_analysis::Label;
    use chesson_engine::{Answer, Line, Question, Score, Spent};
    use chesson_store::{Effort, Search};

    use super::*;

    /// How a search was asked for: the recipe, and the half-moves in each run.
    type Asked = (Recipe, Vec<Vec<usize>>);

    /// An engine for one game: it would play every move of it but the last one, which costs a rook. In the position after
    /// `only_at` half-moves every other move is bad.
    struct Planned {
        game: Vec<String>,
        only_at: usize,
        /// What the closest look thinks of the best move.
        at_last: i32,
        asked: Arc<Mutex<Vec<Asked>>>,
    }

    impl Planned {
        fn answer(&self, question: &Question, recipe: Recipe) -> Answer {
            let ply = question.moves.len();
            let is_over = ply == self.game.len();
            // From the point of view of the side to move. A closer look finds another score for the best move.
            let best = if is_over { 500 } else { 0 } + if recipe.lines > 1 { 7 } else { 0 };
            let best = if Some(recipe) == QUICK.puzzles {
                self.at_last
            } else {
                best
            };
            let other = if ply == self.only_at { -400 } else { -20 };
            let fen = question.standing().unwrap().fen;
            let is_last = ply + 1 == self.game.len();
            let played = self.game.get(ply).filter(|_| !is_last);
            let legal = chesson_core::legal_moves(&fen).unwrap();
            let mut moves: Vec<String> = legal.into_iter().map(|mv| mv.uci).collect();
            moves.retain(|mv| Some(mv) != self.game.get(ply));
            moves.splice(..0, played.cloned());
            let lines = moves.into_iter().take(recipe.lines as usize).enumerate();
            Answer {
                lines: lines
                    .map(|(rank, mv)| Line {
                        score: Score::Cp(if rank == 0 { best } else { other }),
                        depth: 9,
                        moves: vec![mv],
                    })
                    .collect(),
                engine: "Planned 1".to_owned(),
                spent: Spent::default(),
            }
        }
    }

    impl Searcher for Planned {
        fn search(
            &self,
            runs: Vec<Run>,
            recipe: Recipe,
            _: Urgency,
            _: &dyn Fn() -> bool,
            on_answer: &mut dyn FnMut(usize, Answer),
        ) -> Result<(), PoolError> {
            let plies = |run: &Run| run.iter().map(|(ply, _)| *ply).collect();
            let asked = (recipe, runs.iter().map(plies).collect());
            self.asked.lock().unwrap().push(asked);
            for (ply, question) in runs.iter().flatten() {
                on_answer(*ply, self.answer(question, recipe));
            }
            Ok(())
        }

        fn hold_back(&self, _: bool) {}

        fn engines(&self, _: Urgency) -> usize {
            1
        }
    }

    // Verifies: FR-REV-02, FR-REV-03
    #[test]
    fn closer_looks_go_only_where_the_best_line_is_not_enough() {
        // White takes and Black takes back: nobody needs to look for another move there.
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6 dxc6 5. O-O Bg4 6. h3 h5 7. d3 Qf6 8. Nbd2 Ne7 9. Re1 Ng6 10. d4 *";
        let mut sheet = Sheet::new(pgn).unwrap();
        let asked = Arc::default();
        let searcher = Planned {
            game: sheet.game().moves.iter().map(|mv| mv.uci.clone()).collect(),
            only_at: 9,
            at_last: 0,
            asked: Arc::clone(&asked),
        };
        let reviewer = Reviewer::new(searcher);
        assert!(sheet.made_with().is_none());
        let fill = |sheet: &mut Sheet| {
            reviewer.fill(sheet, Urgency::Now, &|| false, &mut |sheet| {
                assert!(sheet.made_with().is_none(), "there is more to come");
            })
        };
        fill(&mut sheet).unwrap();
        // Every position; then where the best move was played, from the end of a run to its start, without the move that
        // takes back; then the one that seems to be the only good one; then the one before the mistake.
        let rivals: Vec<usize> = (0..16).rev().filter(|&ply| ply != 7).collect();
        let expected = [
            (QUICK.first, vec![(0..16).collect(), (16..20).collect()]),
            (QUICK.rivals, vec![rivals, vec![17, 16]]),
            (QUICK.only_moves, vec![vec![9]]),
            (QUICK.lapses, vec![vec![18]]),
        ];
        assert_eq!(*asked.lock().unwrap(), expected);

        let review = sheet.review().unwrap();
        let lines = |ply: usize| review.positions[ply].found.lines.len();
        assert_eq!([lines(7), lines(9), lines(18), lines(19)], [1, 2, 3, 1]);
        // The best line is still the one that every position was judged by.
        assert_eq!(
            review.positions[9].found.lines[0].score,
            review.positions[9].found.score
        );
        let labels = review.positions.iter().filter_map(|p| p.played.as_ref());
        let great = labels
            .enumerate()
            .filter(|(_, played)| played.label == Label::Great);
        assert_eq!(great.map(|(from, _)| from).collect::<Vec<_>>(), [9]);
        let made_with = sheet.made_with().unwrap();
        assert_eq!((made_with.search, made_with.lines), (QUICK.search, 3));

        // Nothing is left to ask.
        reviewer
            .fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})
            .unwrap();
        assert_eq!(
            asked
                .lock()
                .unwrap()
                .iter()
                .skip(4)
                .flat_map(|(_, runs)| runs)
                .count(),
            0
        );
        // Another method starts again.
        let half = reviewer.clone().with(Method::quick_with_percent(50));
        half.fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})
            .unwrap();
        let search = Search::Quick { nodes: 24_000 };
        assert_eq!(sheet.made_with().unwrap().search, search);
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_mistake_with_one_clear_answer_gets_the_closest_look() {
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6 dxc6 5. O-O Bg4 6. h3 h5 7. d3 Qf6 8. Nbd2 Ne7 9. Re1 Ng6 10. d4 *";
        let look = |only_at, at_last| {
            let mut sheet = Sheet::new(pgn).unwrap();
            let asked = Arc::default();
            let reviewer = Reviewer::new(Planned {
                game: sheet.game().moves.iter().map(|mv| mv.uci.clone()).collect(),
                only_at,
                at_last,
                asked: Arc::clone(&asked),
            });
            reviewer
                .fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})
                .unwrap();
            let insights = sheet.insights(&sheet.review().unwrap()).unwrap();
            let puzzles: Vec<usize> = (0..insights.len())
                .filter(|&ply| insights[ply].puzzle.is_some())
                .collect();
            let last = asked.lock().unwrap().pop().unwrap();
            (last, puzzles)
        };
        // The last half-move is the mistake.
        assert_eq!(
            look(18, 0),
            ((QUICK.puzzles.unwrap(), vec![vec![18]]), vec![19])
        );
        // It decides by its own scores: the best move is not so good after all.
        assert_eq!(
            look(18, -300),
            ((QUICK.puzzles.unwrap(), vec![vec![18]]), vec![])
        );
        // Where another move is nearly as good, there is no puzzle to look at.
        assert_eq!(look(9, 0), ((QUICK.lapses, vec![vec![18]]), vec![]));
    }

    // Verifies: FR-REV-10
    #[test]
    fn a_deep_review_decides_about_a_puzzle_with_its_look_at_the_mistake() {
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6 dxc6 5. O-O Bg4 6. h3 h5 7. d3 Qf6 8. Nbd2 Ne7 9. Re1 Ng6 10. d4 *";
        for (only_at, puzzles) in [(18, vec![19]), (9, vec![])] {
            let mut sheet = Sheet::new(pgn).unwrap();
            let asked = Arc::default();
            let method = Method::deep(Effort::Depth(22));
            let reviewer = Reviewer::new(Planned {
                game: sheet.game().moves.iter().map(|mv| mv.uci.clone()).collect(),
                only_at,
                at_last: 0,
                asked: Arc::clone(&asked),
            })
            .with(method);
            let mut shares = Vec::new();
            reviewer
                .fill(&mut sheet, Urgency::Later, &|| false, &mut |sheet| {
                    shares.push(sheet.share());
                })
                .unwrap();
            assert!(shares.is_sorted() && shares[0] > 0.0, "{shares:?}");
            assert!(shares.iter().all(|&share| share < 1.0 + f64::EPSILON));
            assert!((sheet.share() - 1.0).abs() < f64::EPSILON);
            let last = asked.lock().unwrap().pop().unwrap();
            assert_eq!(last, (method.lapses, vec![vec![18]]));
            let insights = sheet.insights(&sheet.review().unwrap()).unwrap();
            let found = (0..insights.len()).filter(|&ply| insights[ply].puzzle.is_some());
            assert_eq!(found.collect::<Vec<_>>(), puzzles);
            let made_with = sheet.made_with().unwrap();
            assert_eq!((made_with.search, made_with.hash_mb), (method.search, 64));
        }
    }
}
