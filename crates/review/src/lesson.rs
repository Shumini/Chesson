//! A mistake of the player as a puzzle: what they have to find, and what there is to say about it afterwards (UF-06).

use chesson_analysis::{Explanation, GameReview, Label, insights};
use chesson_core::{CoreError, GameTree, san_line};

/// A mistake in a reviewed game, and the better move instead of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesson {
    /// The position before the last move of the other side, as FEN.
    pub start: String,
    /// That move, then the best line from there on instead of the mistake, in UCI notation.
    pub line: Vec<String>,
    /// The mistake, in SAN.
    pub played: String,
    /// What the review calls it.
    pub label: Label,
    /// The move that was the best instead, in SAN.
    pub best: String,
    /// The other side's best answer to the mistake, in SAN. `None` if the game was over then.
    pub answer: Option<String>,
    /// What was wrong with it.
    pub explanation: Option<Explanation>,
}

impl Lesson {
    /// What the review of this game says about the half-move `ply`. `None` if there is no move of the other side before
    /// it, or nothing better.
    ///
    /// # Errors
    /// Fails if the PGN isn't one game of standard chess.
    pub fn of(pgn: &str, review: &GameReview, ply: usize) -> Result<Option<Self>, CoreError> {
        let (_, game) = GameTree::from_pgn(pgn)?.tree.to_game()?;
        let insight = insights(&game, review)?.into_iter().nth(ply);
        let fens = game.fens();
        let lesson = || {
            let (start, before) = (ply.checked_sub(2)?, ply - 1);
            let mistake = review.positions.get(ply)?;
            let (better, fen) = (&review.positions[before].found, fens.get(before)?);
            let best = better.lines.first()?;
            let mut line = vec![game.moves.get(start)?.uci.clone()];
            line.extend(best.moves.iter().cloned());
            let first_san = |fen, moves| san_line(fen, moves).ok()?.into_iter().next();
            let answer = mistake.found.lines.first();
            Some(Self {
                start: fens.get(start)?.clone(),
                line,
                played: first_san(fen, &[game.moves.get(before)?.uci.clone()])?,
                label: mistake.played.as_ref()?.label,
                best: first_san(fen, &best.moves)?,
                answer: answer.and_then(|line| first_san(&fens[ply], &line.moves)),
                explanation: insight?.explanation,
            })
        };
        Ok(lesson())
    }

    /// What the better move is an example of, as Lichess names the themes of puzzles. Often nothing.
    pub fn themes(&self) -> Vec<String> {
        self.explanation
            .as_ref()
            .map_or_default(Explanation::themes)
    }
}

/// The move that decided a game most, for a look at it in passing (FR-TOD-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMoment {
    /// Its half-move, counted from 1.
    pub ply: u32,
    /// The move in UCI notation.
    pub uci: String,
    /// The position after it, as FEN.
    pub fen: String,
    /// What was wrong with it.
    pub lesson: Lesson,
}

impl KeyMoment {
    /// The largest swing by a move of this side, or of the other one if there is none. `None` if neither did anything
    /// wrong.
    ///
    /// # Errors
    /// Fails if the PGN isn't one game of standard chess.
    pub fn of(
        pgn: &str,
        review: &GameReview,
        is_white: Option<bool>,
    ) -> Result<Option<Self>, CoreError> {
        let (_, game) = GameTree::from_pgn(pgn)?.tree.to_game()?;
        let mut moments = review.moments(&game);
        let is_of_other = |ply: u32| {
            is_white.is_some_and(|white| white != (ply.is_multiple_of(2) != review.is_white_first))
        };
        // The order stays otherwise.
        moments.sort_by_key(|moment| is_of_other(moment.ply));
        let fens = game.fens();
        for moment in moments {
            let ply = moment.ply as usize;
            let (Some(mv), Some(fen)) = (game.moves.get(ply - 1), fens.get(ply)) else {
                continue;
            };
            if let Some(lesson) = Lesson::of(pgn, review, ply)? {
                return Ok(Some(Self {
                    ply: moment.ply,
                    uci: mv.uci.clone(),
                    fen: fen.clone(),
                    lesson,
                }));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use chesson_analysis::{Eval, Found, Line, review};

    use super::*;

    const GAME: &str = "1. e4 e5 2. Nf3 Nc6 3. a3 a6 4. Nxe5 Nxe5 *";

    fn reviewed() -> GameReview {
        let game = GameTree::from_pgn(GAME).unwrap().tree.to_game().unwrap().1;
        let line = |score, moves: &[&str]| Line {
            score: Eval::Cp(score),
            moves: moves.iter().map(|&mv| mv.to_owned()).collect(),
        };
        let found: Vec<Found> = (0..=game.moves.len())
            .map(|ply| {
                let next = game.moves.get(ply).map_or("d2d4", |next| &next.uci);
                let lines = match ply {
                    6 => vec![line(30, &["f1c4", "g8f6"]), line(-200, &["b1c3"])],
                    _ => vec![line(if ply < 7 { 30 } else { -400 }, &[next])],
                };
                Found::from_lines(lines).unwrap()
            })
            .collect();
        review(&game, &found).unwrap()
    }

    fn lesson(ply: usize) -> Option<Lesson> {
        Lesson::of(GAME, &reviewed(), ply).unwrap()
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_mistake_is_a_puzzle_with_what_happened_in_the_game() {
        let lesson = lesson(7).unwrap();
        let before_a6 = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/P4N2/1PPP1PPP/RNBQKB1R b KQkq - 0 3";
        assert_eq!(lesson.start, before_a6);
        assert_eq!(lesson.line, ["a7a6", "f1c4", "g8f6"]);
        assert_eq!((&*lesson.played, &*lesson.best), ("Nxe5", "Bc4"));
        assert_eq!(lesson.answer.as_deref(), Some("Nxe5"));
        assert!(lesson.label >= Label::Mistake);
        assert!(matches!(
            lesson.explanation,
            Some(Explanation::Allows { .. })
        ));
    }

    #[test]
    fn there_is_none_without_a_move_before_it_or_after_the_game() {
        assert_eq!(lesson(0), None);
        assert_eq!(lesson(1), None);
        assert_eq!(lesson(9), None);
    }

    // Verifies: FR-TOD-07
    #[test]
    fn the_key_moment_is_the_players_own_if_there_is_one() {
        let mut review = reviewed();
        let key = |review: &GameReview, is_white| {
            KeyMoment::of(GAME, review, is_white)
                .unwrap()
                .map(|m| m.ply)
        };
        let moment = KeyMoment::of(GAME, &review, Some(true)).unwrap().unwrap();
        assert_eq!((moment.ply, moment.uci.as_str()), (7, "f3e5"));
        assert!(moment.fen.starts_with("r1bqkbnr/1ppp1ppp/p1n5/4N3/4P3/"));
        assert_eq!(moment.lesson, lesson(7).unwrap());
        // Black made no mistake.
        assert_eq!(key(&review, Some(false)), Some(7));
        assert_eq!(key(&review, None), Some(7));

        // Now both did, and White's was worse.
        let of_black = &mut review.positions[4];
        of_black.white_win = 90.0;
        of_black.played.as_mut().unwrap().label = Label::Mistake;
        let of_white = &mut review.positions[7];
        of_white.white_win = 0.0;
        assert_eq!(key(&review, None), Some(7));
        assert_eq!(key(&review, Some(true)), Some(7));
        assert_eq!(key(&review, Some(false)), Some(4));

        for position in &mut review.positions {
            if let Some(played) = &mut position.played {
                played.label = Label::Good;
            }
        }
        assert_eq!(key(&review, Some(true)), None);
    }
}
