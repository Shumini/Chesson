//! Solving a puzzle: which moves are right, and when the attempt counts as solved or failed.
//!
//! The first move of a puzzle is the opponent's. An attempt is failed by the first wrong move, by a hint, and by looking
//! at the solution. What the player does afterwards doesn't change that, so that they can try again without a risk.

use chesson_core::{CoreError, GameStatus, PlayedMove, play};
use thiserror::Error;

/// Why a puzzle can't be solved, or a move not be tried.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SolvingError {
    /// The solution doesn't end with a move of the player.
    #[error("the puzzle has no solution")]
    NoSolution,
    /// The player has to retry first, or the puzzle is over.
    #[error("no move can be played now")]
    NotNow,
    /// The position or the move is not legal.
    #[error(transparent)]
    Chess(#[from] CoreError),
}

/// Where the player is in a puzzle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// It is the player's move.
    Solving,
    /// This move of the player was wrong.
    Wrong(PlayedMove),
    /// The player has played the last move of the solution.
    Solved,
    /// The player has looked at the solution.
    Shown,
}

/// A puzzle that the player is at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solving {
    start: String,
    /// The opponent's first move and the solution.
    line: Vec<PlayedMove>,
    /// How many of them are on the board.
    played: usize,
    stage: Stage,
    is_hinted: bool,
    /// Whether the attempt counts as solved, once that is known.
    result: Option<bool>,
}

impl Solving {
    /// Puts a puzzle on the board: the position before the opponent's move, and the moves in UCI notation.
    ///
    /// # Errors
    /// Fails if a move isn't legal, or if the solution doesn't end with a move of the player.
    pub fn new(fen: &str, moves: &[impl AsRef<str>]) -> Result<Self, SolvingError> {
        if moves.is_empty() || !moves.len().is_multiple_of(2) {
            return Err(SolvingError::NoSolution);
        }
        let mut line: Vec<PlayedMove> = Vec::with_capacity(moves.len());
        for mv in moves {
            let before = line.last().map_or(fen, |last| &last.fen_after);
            line.push(play(before, mv.as_ref())?);
        }
        Ok(Self {
            start: fen.to_owned(),
            line,
            played: 1,
            stage: Stage::Solving,
            is_hinted: false,
            result: None,
        })
    }

    /// The position before the opponent's first move, as FEN.
    pub fn start(&self) -> &str {
        &self.start
    }

    /// The right moves so far, the opponent's first. Once the puzzle is over, the whole line.
    pub fn moves(&self) -> &[PlayedMove] {
        &self.line[..self.played]
    }

    /// The opponent's first move and the solution, also before it is found.
    pub fn line(&self) -> &[PlayedMove] {
        &self.line
    }

    /// Where the player is.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Whether the attempt counts as solved. `None` as long as that is open.
    pub fn result(&self) -> Option<bool> {
        self.result
    }

    /// Plays a move of the player, in UCI or SAN. After a right one the opponent answers. Any move that is checkmate is
    /// right, whatever the solution says.
    ///
    /// # Errors
    /// Fails if the move isn't legal, or if it isn't the player's move. Then nothing changes.
    pub fn play(&mut self, mv: &str) -> Result<(), SolvingError> {
        if self.stage != Stage::Solving {
            return Err(SolvingError::NotNow);
        }
        let played = play(self.position(), mv)?;
        self.is_hinted = false;
        if played.uci == self.line[self.played].uci {
            // The opponent's answer comes with it. After the last move there is none.
            self.played = (self.played + 2).min(self.line.len());
        } else if played.status == GameStatus::Checkmate {
            self.line.truncate(self.played);
            self.line.push(played);
            self.played += 1;
        } else {
            self.stage = Stage::Wrong(played);
            self.result.get_or_insert(false);
            return Ok(());
        }
        if self.played == self.line.len() {
            self.stage = Stage::Solved;
            self.result.get_or_insert(true);
        }
        Ok(())
    }

    /// Takes a wrong move back.
    pub fn retry(&mut self) {
        if matches!(self.stage, Stage::Wrong(_)) {
            self.stage = Stage::Solving;
        }
    }

    /// Shows which piece has to move, which fails the attempt.
    pub fn show_hint(&mut self) {
        if self.stage == Stage::Solving {
            self.is_hinted = true;
            self.result.get_or_insert(false);
        }
    }

    /// The square of the piece that has to move, if the player asked for a hint.
    pub fn hint(&self) -> Option<&str> {
        self.is_hinted
            .then(|| self.line[self.played].uci.get(..2))
            .flatten()
    }

    /// Shows the solution, which fails the attempt unless it was solved.
    pub fn show_solution(&mut self) {
        if self.stage != Stage::Solved {
            self.played = self.line.len();
            self.stage = Stage::Shown;
            self.is_hinted = false;
            self.result.get_or_insert(false);
        }
    }

    /// The position on the board, before a wrong move.
    fn position(&self) -> &str {
        self.moves()
            .last()
            .map_or(&self.start, |last| &last.fen_after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two moves of the player: Lichess puzzle 0000D.
    const START: &str = "5rk1/1p3ppp/pq3b2/8/8/1P1Q1N2/P4PPP/3R2K1 w - - 2 27";
    const MOVES: [&str; 4] = ["d3d6", "f8d8", "d6d8", "f6d8"];

    fn puzzle() -> Solving {
        Solving::new(START, &MOVES).unwrap()
    }

    fn sans(solving: &Solving) -> Vec<&str> {
        solving.moves().iter().map(|mv| mv.san.as_str()).collect()
    }

    #[test]
    fn the_opponent_moves_first_and_answers() {
        let mut solving = puzzle();
        assert_eq!(solving.start(), START);
        assert_eq!(solving.stage(), &Stage::Solving);
        assert_eq!(sans(&solving), ["Qd6"]);
        assert_eq!(solving.line().len(), 4);
        solving.play("f8d8").unwrap();
        assert_eq!(sans(&solving), ["Qd6", "Rd8", "Qxd8+"]);
        assert_eq!(solving.stage(), &Stage::Solving);
        assert_eq!(solving.result(), None);
    }

    // Verifies: FR-TAC-04
    #[test]
    fn all_right_moves_solve_it() {
        let mut solving = puzzle();
        solving.play("f8d8").unwrap();
        // The notation doesn't matter.
        solving.play("Bxd8").unwrap();
        assert_eq!(sans(&solving), ["Qd6", "Rd8", "Qxd8+", "Bxd8"]);
        assert_eq!(solving.stage(), &Stage::Solved);
        assert_eq!(solving.result(), Some(true));
        assert_eq!(solving.play("h2h3"), Err(SolvingError::NotNow));
        // It stays solved whatever comes after.
        solving.show_hint();
        assert_eq!(solving.hint(), None);
        solving.show_solution();
        solving.retry();
        assert_eq!(solving.stage(), &Stage::Solved);
        assert_eq!(solving.result(), Some(true));
    }

    // Verifies: FR-TAC-04
    #[test]
    fn a_wrong_move_fails_it_and_can_be_taken_back() {
        let mut solving = puzzle();
        solving.play("b6d6").unwrap();
        let Stage::Wrong(wrong) = solving.stage() else {
            panic!("{solving:?}");
        };
        assert_eq!(wrong.san, "Qxd6");
        assert_eq!(solving.result(), Some(false));
        assert_eq!(sans(&solving), ["Qd6"]);
        assert_eq!(solving.play("f8d8"), Err(SolvingError::NotNow));

        solving.retry();
        solving.play("f8d8").unwrap();
        solving.play("f6d8").unwrap();
        assert_eq!(solving.stage(), &Stage::Solved);
        assert_eq!(solving.result(), Some(false));
    }

    // Verifies: FR-TAC-04
    #[test]
    fn a_hint_fails_it_and_goes_with_the_next_move() {
        let mut solving = puzzle();
        assert_eq!(solving.hint(), None);
        solving.show_hint();
        assert_eq!(solving.hint(), Some("f8"));
        assert_eq!(solving.result(), Some(false));
        solving.play("f8d8").unwrap();
        assert_eq!(solving.hint(), None);
        solving.play("f6d8").unwrap();
        assert_eq!(solving.stage(), &Stage::Solved);
        assert_eq!(solving.result(), Some(false));

        let mut solving = puzzle();
        solving.show_hint();
        solving.play("b6d6").unwrap();
        solving.show_hint();
        assert_eq!(solving.hint(), None);
    }

    // Verifies: FR-TAC-04
    #[test]
    fn the_solution_fails_it() {
        for is_wrong in [false, true] {
            let mut solving = puzzle();
            if is_wrong {
                solving.play("b6d6").unwrap();
            }
            solving.show_hint();
            solving.show_solution();
            assert_eq!(solving.stage(), &Stage::Shown);
            assert_eq!(sans(&solving), ["Qd6", "Rd8", "Qxd8+", "Bxd8"]);
            assert_eq!(solving.result(), Some(false));
            assert_eq!(solving.hint(), None);
            assert_eq!(solving.play("h7h6"), Err(SolvingError::NotNow));
        }
    }

    #[test]
    fn an_illegal_move_changes_nothing() {
        let mut solving = puzzle();
        solving.show_hint();
        let before = solving.clone();
        assert!(matches!(
            solving.play("f8f2"),
            Err(SolvingError::Chess(CoreError::IllegalMove { .. }))
        ));
        assert_eq!(solving, before);
    }

    #[test]
    fn every_checkmate_is_right() {
        // Both rooks mate on the last rank, unless the king has a square to go to.
        let start = "6k1/3p1ppp/8/8/8/8/5PPP/RR4K1 b - - 0 1";
        for (mv, san) in [("a1a8", "Ra8#"), ("b1b8", "Rb8#")] {
            let mut solving = Solving::new(start, &["d7d6", "a1a8"]).unwrap();
            solving.play(mv).unwrap();
            assert_eq!(sans(&solving), ["d6", san]);
            assert_eq!(solving.line().len(), 2);
            assert_eq!(solving.stage(), &Stage::Solved);
            assert_eq!(solving.result(), Some(true));

            let mut solving = Solving::new(start, &["h7h6", "a1a8"]).unwrap();
            solving.play(mv).unwrap();
            assert_eq!(solving.result(), Some(mv == "a1a8"));
        }
    }

    #[test]
    fn a_mate_before_the_end_ends_it() {
        let start = "5k2/5ppp/8/8/8/8/5PPP/RR4K1 b - - 0 1";
        let line = ["f8g8", "h2h3", "g8f8", "a1a8"];
        let mut solving = Solving::new(start, &line).unwrap();
        solving.play("b1b8").unwrap();
        assert_eq!(sans(&solving), ["Kg8", "Rb8#"]);
        assert_eq!(solving.line().len(), 2);
        assert_eq!(solving.stage(), &Stage::Solved);
    }

    #[test]
    fn a_puzzle_without_a_solution_is_refused() {
        let new = |moves: &[&str]| Solving::new(START, moves).unwrap_err();
        assert_eq!(new(&[]), SolvingError::NoSolution);
        assert_eq!(new(&MOVES[..1]), SolvingError::NoSolution);
        assert_eq!(new(&MOVES[..3]), SolvingError::NoSolution);
        assert!(matches!(new(&["d3d6", "a1a8"]), SolvingError::Chess(_)));
    }
}
