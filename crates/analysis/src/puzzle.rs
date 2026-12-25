//! Which mistakes make a puzzle for the player who made them (FR-TAC-05).

use chesson_core::{CoreError, ParsedGame};

use crate::{Found, GameReview, Label, Line, review, review::chance};

/// How many points of the chance to win the second-best move has to be worse, so that nobody can call it right as well.
/// By a much deeper search it is still at least a Mistake (docs/specs/own-mistakes.md).
const CLEAR_GAP: f64 = 15.0;
/// How much worse it has to be by a first look at it, so that it is worth a closer one.
const NEARLY_CLEAR_GAP: f64 = 12.0;

/// The positions that could be a puzzle, by the half-moves before them. The answer needs a closer look, because the
/// player is told that nothing else is right.
///
/// # Errors
/// Fails if a move of the game is not legal, which never happens in a game that was read.
pub fn possible_puzzles(game: &ParsedGame, found: &[Found]) -> Result<Vec<usize>, CoreError> {
    let review = review(game, found)?;
    let possible = with_gap(NEARLY_CLEAR_GAP, game, &game.fens(), &review);
    let plies = possible.iter().enumerate().skip(1);
    Ok(plies
        .filter(|(_, position)| position.is_some())
        .map(|(ply, _)| ply - 1)
        .collect())
}

/// The positions of the game in which a player went wrong and one other move was clearly the best, by the half-move that
/// was played there. A position is written as the first four fields of its FEN, so that it is the same one in every game.
///
/// The first half-move of a game is never among them, because a puzzle begins with a move of the other side. A mistake
/// in a known opening is one all the same, and a trap is often there.
pub(crate) fn puzzles(
    game: &ParsedGame,
    fens: &[String],
    review: &GameReview,
) -> Vec<Option<String>> {
    with_gap(CLEAR_GAP, game, fens, review)
}

fn with_gap(
    gap: f64,
    game: &ParsedGame,
    fens: &[String],
    review: &GameReview,
) -> Vec<Option<String>> {
    let position_before = |ply: usize| {
        let from = ply.checked_sub(1)?;
        let played = review.positions[ply].played.as_ref()?;
        let went_wrong = matches!(played.label, Label::Mistake | Label::Blunder);
        if from == 0 || !went_wrong {
            return None;
        }
        let fen = fens.get(from)?;
        let lines = &review.positions[from].found.lines;
        // A later look may have found that the move was the best after all.
        let is_other = lines.first()?.moves.first() != Some(&game.moves.get(from)?.uci);
        (is_other && leads_by(gap, lines, fen.contains(" w "))).then(|| position(fen))
    };
    (0..review.positions.len()).map(position_before).collect()
}

/// Whether the best of these lines leaves the second one so far behind that the player can be told that it is the only
/// right one. The lines of a [`Found`] can come from two searches, so those of the closer look are asked by themselves.
pub fn has_one_answer(lines: &[Line], is_white_to_move: bool) -> bool {
    leads_by(CLEAR_GAP, lines, is_white_to_move)
}

fn leads_by(gap: f64, lines: &[Line], is_white_to_move: bool) -> bool {
    let win = |line: &Line| chance(line.score, is_white_to_move);
    matches!(lines, [best, second, ..] if win(best) - win(second) >= gap)
}

/// The position without the counters of its FEN.
fn position(fen: &str) -> String {
    let fields: Vec<&str> = fen.split(' ').take(4).collect();
    fields.join(" ")
}

#[cfg(test)]
mod tests {
    use chesson_core::GameTree;

    use super::*;
    use crate::{Eval, Found, insights, review};

    /// White gives a knight for a pawn.
    const GAME: &str = "1. e4 e5 2. Nf3 Nc6 3. a3 a6 4. Nxe5 Nxe5 *";
    /// The half-move of 4. Nxe5.
    const WRONG: usize = 7;

    fn line(score: i32, first: &str) -> Line {
        Line {
            score: Eval::Cp(score),
            moves: vec![first.to_owned()],
        }
    }

    /// [`GAME`], if the engine found these lines before 4. Nxe5 and this score after it.
    fn found_with(lines: &[Line], after: i32) -> (ParsedGame, Vec<Found>) {
        let game = GameTree::from_pgn(GAME).unwrap().tree.to_game().unwrap().1;
        let found: Vec<Found> = (0..=game.moves.len())
            .map(|ply| {
                if ply == WRONG - 1 {
                    return Found::from_lines(lines.to_vec()).unwrap();
                }
                let next = game.moves.get(ply).map_or("a1b1", |next| &next.uci);
                let score = if ply < WRONG { 30 } else { after };
                Found::from_lines(vec![line(score, next)]).unwrap()
            })
            .collect();
        (game, found)
    }

    /// The puzzles in it, by half-move.
    fn puzzles_with(lines: &[Line], after: i32) -> Vec<(usize, String)> {
        let (game, found) = found_with(lines, after);
        let review = review(&game, &found).unwrap();
        let insights = insights(&game, &review).unwrap();
        let puzzles = insights.into_iter().map(|insight| insight.puzzle);
        puzzles
            .enumerate()
            .filter_map(|(ply, puzzle)| Some((ply, puzzle?)))
            .collect()
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_mistake_with_one_clear_answer_is_a_puzzle() {
        let clear = vec![line(30, "f1c4"), line(-200, "b1c3")];
        let position = "r1bqkbnr/1ppp1ppp/p1n5/4p3/4P3/P4N2/1PPP1PPP/RNBQKB1R w KQkq -";
        assert_eq!(puzzles_with(&clear, -300), [(WRONG, position.to_owned())]);
        // The same lines, but nothing went wrong.
        assert_eq!(puzzles_with(&clear, 20), []);
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_position_with_two_good_answers_is_no_puzzle() {
        // 15 points of the chance to win are about 165 hundredths of a pawn here.
        let lines = |second| vec![line(30, "f1c4"), line(second, "b1c3")];
        let with_second = |score| puzzles_with(&lines(score), -300);
        let possible = |score| {
            let (game, found) = found_with(&lines(score), -300);
            possible_puzzles(&game, &found).unwrap()
        };
        assert_eq!(with_second(20), []);
        assert_eq!(with_second(-130), []);
        assert_eq!(with_second(-140).len(), 1);
        // Near that, it is worth a closer look.
        assert_eq!(possible(-100), [0; 0]);
        assert_eq!(possible(-130), [WRONG - 1]);
        // Nothing is known about a second move.
        assert_eq!(puzzles_with(&[line(30, "f1c4")], -300), []);
        // The move that was played is the best after all.
        let played = vec![line(30, "f3e5"), line(-200, "b1c3")];
        assert_eq!(puzzles_with(&played, -300), []);
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_closer_look_finds_whether_there_is_one_answer() {
        let has_one = |second, is_white| {
            let lines = [line(30, "f1c4"), line(second, "b1c3")];
            has_one_answer(&lines, is_white)
        };
        assert!(has_one(-140, true) && !has_one(-130, true));
        // Black likes a low score.
        assert!(has_one(210, false) && !has_one(-140, false));
    }

    // Verifies: FR-TAC-05
    #[test]
    fn only_a_move_with_one_before_it_makes_a_puzzle() {
        let first = |pgn: &str, before: usize| {
            let game = GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap().1;
            let found: Vec<Found> = (0..=game.moves.len())
                .map(|ply| {
                    let lines = if ply == before {
                        vec![line(0, "a2a3"), line(-300, "h2h3")]
                    } else {
                        vec![line(if ply > before { -400 } else { 0 }, "a1b1")]
                    };
                    Found::from_lines(lines).unwrap()
                })
                .collect();
            let review = review(&game, &found).unwrap();
            assert!(review.positions[before + 1].played.as_ref().unwrap().label >= Label::Mistake);
            puzzles(&game, &game.fens(), &review)
                .iter()
                .flatten()
                .count()
        };
        let start = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/N7/P6P/4K3 w - - 0 1\"]\n\n";
        assert_eq!(first(&format!("{start}1. Nc2 Kd7 2. Nd4 *"), 0), 0);
        assert_eq!(first(&format!("{start}1. Nc2 Kd7 2. Nd4 *"), 2), 1);
        // The Ruy Lopez, if this engine were right. Openings with a name have mistakes too.
        assert_eq!(first("1. e4 e5 2. Nf3 Nc6 3. Bb5 *", 4), 1);
    }
}
