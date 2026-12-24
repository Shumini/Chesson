//! The review of a whole game, from what an engine found in each of its positions.

use chesson_core::{
    CoreError, Exchange, GameStatus, ParsedGame, Phases, exchange, material_won, phases,
};
use serde::Serialize;

use crate::{Eval, Label, MoveVerdict, Thresholds, estimated_rating, game_accuracy, judge_move};

/// Above this chance to win, the game counts as decided: a move that keeps it there is nothing special.
pub(crate) const DECIDED: f64 = 80.0;
/// Below this chance to win, no move saves the game.
pub(crate) const LOST: f64 = 100.0 - DECIDED;
/// From this chance to win on, the mover is a little better.
const BETTER: f64 = 52.0;
/// How much worse the second-best move has to be for the best one to be Great: as much as a Mistake.
const ONLY_MOVE_GAP: f64 = 10.0;
/// How many pawns' worth of material a Brilliant move gives up at least, and a Great move doesn't simply win.
const SACRIFICE: i32 = 2;
/// How far the engine's line is followed to see whether what was given up comes back: the capture and two moves by each
/// side.
const FOLLOWED: usize = 5;
/// A win is missed if the chance to win falls from [`DECIDED`] to this.
pub(crate) const NO_LONGER_WINNING: f64 = 60.0;
/// A mate in more moves than this is not held against anyone.
const VISIBLE_MATE: i32 = 5;
/// How many critical moments a review lists at most (FR-REV-06).
const MOST_MOMENTS: usize = 5;

/// One of the engine's best lines in a position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// The evaluation from White's point of view.
    pub score: Eval,
    /// The moves in UCI notation, at least one.
    pub moves: Vec<String>,
}

/// What the engine found in a position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// The evaluation from White's point of view: that of the best line, or how the game ended here.
    pub score: Eval,
    /// The best lines, best first. None if the game is over here.
    pub lines: Vec<Line>,
}

impl Found {
    /// What there is to say about a position where the game is over, without an engine. `None` if it can go on.
    pub fn at_the_end(status: GameStatus) -> Option<Self> {
        let score = match status {
            GameStatus::Ongoing => return None,
            GameStatus::Checkmate => Eval::Mate(0),
            GameStatus::Stalemate | GameStatus::InsufficientMaterial => Eval::Cp(0),
        };
        Some(Self {
            score,
            lines: Vec::new(),
        })
    }

    /// What the engine's lines say. `None` without a line.
    pub fn from_lines(lines: Vec<Line>) -> Option<Self> {
        let score = lines.first()?.score;
        Some(Self { score, lines })
    }
}

/// A value for each player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct BothSides<T> {
    /// White's.
    pub white: T,
    /// Black's.
    pub black: T,
}

/// A move of the game, judged.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedMove {
    /// How good it was.
    pub label: Label,
    /// Its accuracy, 0 to 100.
    pub accuracy: f64,
    /// What the engine would have played, in UCI notation. The move itself if that was the best.
    pub best: String,
}

/// A position of the game with its evaluation, and the move that led to it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewedPosition {
    /// What the engine found.
    pub found: Found,
    /// White's chance to win, 0 to 100.
    pub white_win: f64,
    /// The move that led here. `None` for the start position.
    pub played: Option<ReviewedMove>,
}

/// A game, reviewed as far as the engine got.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameReview {
    /// Whether White makes the first move. A game from a position of its own may start with Black.
    pub is_white_first: bool,
    /// The positions of the main line, the start position first.
    pub positions: Vec<ReviewedPosition>,
    /// The accuracy of both players, 0 to 100, or `None` for one who made no move.
    pub accuracy: BothSides<Option<f64>>,
    /// The estimated rating of both players for this game.
    pub rating: BothSides<Option<u32>>,
    /// Where the middlegame and the endgame begin.
    #[serde(skip)]
    pub phases: Phases,
}

/// A move that turned the game, or could have.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    /// The half-move, counted from 1.
    pub ply: u32,
    /// How many points of their chance to win the mover lost.
    pub loss: f64,
    /// The mover was winning before, and no longer after, or missed a mate.
    pub is_missed_win: bool,
}

/// Judges a game. `found` has what the engine knows about its positions, the start position first. It may end before the
/// game does, and then the review does too.
///
/// # Errors
/// Fails if a move of the game is not legal, which never happens in a game that was read.
pub fn review(game: &ParsedGame, found: &[Found]) -> Result<GameReview, CoreError> {
    let fens = game.fens();
    let is_white_first = fens.first().is_none_or(|fen| fen.contains(" w "));
    let is_white_to_move = |ply: usize| ply.is_multiple_of(2) == is_white_first;
    let mut positions: Vec<ReviewedPosition> = Vec::with_capacity(found.len());
    let mut before: Option<Exchange> = None;
    for (ply, here) in found.iter().enumerate().take(fens.len()) {
        let played = match ply.checked_sub(1) {
            None => None,
            Some(from) => {
                let uci = &game.moves[from].uci;
                let captures = exchange(&fens[from], uci)?;
                let takes_back = before.is_some_and(|b| b.taken > 0 && b.to == captures.to);
                let played = Played {
                    uci,
                    is_white: is_white_to_move(from),
                    is_sacrifice: is_sacrifice(&captures, &fens[ply], here)?,
                    // What anyone would do.
                    is_plain: captures.answers_check
                        || takes_back
                        || captures.balance() >= SACRIFICE,
                };
                before = Some(captures);
                Some(played.judge(&found[from], here))
            }
        };
        positions.push(ReviewedPosition {
            white_win: here.score.white_win_percent(is_white_to_move(ply)),
            found: here.clone(),
            played,
        });
    }
    let scores: Vec<Eval> = positions.iter().map(|p| p.found.score).collect();
    let accuracy = game_accuracy(&scores, is_white_first);
    let plies = positions.len().saturating_sub(1);
    let (first, second) = (plies.div_ceil(2), plies / 2);
    let (white, black) = if is_white_first {
        (first, second)
    } else {
        (second, first)
    };
    let rate = |accuracy: Option<f64>, moves| accuracy.and_then(|a| estimated_rating(a, moves));
    Ok(GameReview {
        is_white_first,
        positions,
        accuracy: BothSides {
            white: accuracy.white,
            black: accuracy.black,
        },
        rating: BothSides {
            white: rate(accuracy.white, white),
            black: rate(accuracy.black, black),
        },
        phases: phases(game)?,
    })
}

/// A move and what the labels need to know about it.
struct Played<'a> {
    uci: &'a str,
    is_white: bool,
    is_sacrifice: bool,
    /// It answers a check, takes back, or wins material by a plain capture.
    is_plain: bool,
}

/// Whether a move gives up material for good. `after` is the position it leads to, and `found` what the engine found
/// there.
fn is_sacrifice(captures: &Exchange, after: &str, found: &Found) -> Result<bool, CoreError> {
    // What was lost already is no sacrifice, nor is a piece that a check costs.
    let given = captures.offered - captures.taken - captures.was_offered;
    if given < SACRIFICE || captures.answers_check {
        return Ok(false);
    }
    // If the engine would take, its line shows whether the material comes back. If not, taking is a mistake.
    let accepted = found.lines.iter().find(|line| {
        let first = line.moves.first();
        first.is_some_and(|first| captures.acceptances.contains(first))
    });
    let Some(line) = accepted else {
        return Ok(true);
    };
    let moves = &line.moves[..line.moves.len().min(FOLLOWED)];
    Ok(material_won(after, moves)? - captures.taken >= SACRIFICE)
}

impl Played<'_> {
    fn judge(&self, before: &Found, after: &Found) -> ReviewedMove {
        let best = before.lines.first().and_then(|line| line.moves.first());
        let is_best = best.is_none_or(|best| best == self.uci);
        let verdict = judge_move(
            before.score,
            after.score,
            self.is_white,
            is_best,
            Thresholds::CURRENT,
        );
        ReviewedMove {
            label: self
                .special(before, verdict, is_best)
                .unwrap_or(verdict.label),
            accuracy: verdict.accuracy,
            best: best.map_or(self.uci, String::as_str).to_owned(),
        }
    }

    /// Brilliant or Great, if the move is.
    fn special(&self, before: &Found, verdict: MoveVerdict, is_best: bool) -> Option<Label> {
        let win = |line: &Line| {
            let white = line.score.white_win_percent(self.is_white);
            if self.is_white { white } else { 100.0 - white }
        };
        // Without another move there was nothing to find.
        let other = before
            .lines
            .iter()
            .find(|line| line.moves.first().is_some_and(|first| first != self.uci))
            .map(win)?;
        let loss = verdict.win_before - verdict.win_after;
        if other >= DECIDED || loss >= Thresholds::CURRENT.excellent {
            return None;
        }
        let gap = if is_best {
            verdict.win_before - other
        } else {
            0.0
        };
        // In a drawn game, giving up a piece is only something if nothing else holds it as well.
        let is_even = verdict.win_after >= 50.0 && gap >= Thresholds::CURRENT.excellent;
        if self.is_sacrifice && (verdict.win_after >= BETTER || is_even) {
            return Some(Label::Brilliant);
        }
        (gap >= ONLY_MOVE_GAP && verdict.win_after > LOST && !self.is_plain).then_some(Label::Great)
    }
}

impl GameReview {
    /// How many moves of this kind a player made.
    pub fn count(&self, is_white: bool, label: Label) -> u32 {
        let played = self.positions.iter().skip(1).step_by(2);
        let other = self.positions.iter().skip(2).step_by(2);
        let is_label = |position: &&ReviewedPosition| {
            let played = position.played.as_ref();
            played.is_some_and(|played| played.label == label)
        };
        let moves = if is_white == self.is_white_first {
            played.filter(is_label).count()
        } else {
            other.filter(is_label).count()
        };
        u32::try_from(moves).unwrap_or(u32::MAX)
    }

    /// The moves that decided the game, the largest swing first (FR-REV-06): Mistakes, Blunders, and the first mate in
    /// sight that each player missed. At most five. `game` is the one that was reviewed.
    pub fn moments(&self, game: &ParsedGame) -> Vec<Moment> {
        let mut has_missed_mate = BothSides::<bool>::default();
        let mut moments = Vec::new();
        let moves = game.moves.iter().zip(self.positions.windows(2));
        for (ply, (mv, pair)) in (1_u32..).zip(moves) {
            let Some(played) = &pair[1].played else {
                continue;
            };
            let is_white = ply.is_multiple_of(2) != self.is_white_first;
            let win = |position: &ReviewedPosition| {
                if is_white {
                    position.white_win
                } else {
                    100.0 - position.white_win
                }
            };
            let mates = |position: &ReviewedPosition| match position.found.score {
                Eval::Mate(0) => Some(0),
                Eval::Mate(n) if n.is_positive() == is_white => Some(n.abs()),
                _ => None,
            };
            let (before, after) = (win(&pair[0]), win(&pair[1]));
            let loss = (before - after).max(0.0);
            let has_missed = if is_white {
                &mut has_missed_mate.white
            } else {
                &mut has_missed_mate.black
            };
            // Where the engine would have played the same, a later look only changed its mind.
            let is_best = played.best == mv.uci;
            let misses_mate = !*has_missed
                && !is_best
                && mates(&pair[0]).is_some_and(|n| n <= VISIBLE_MATE)
                && mates(&pair[1]).is_none();
            *has_missed |= misses_mate;
            let is_bad = matches!(played.label, Label::Mistake | Label::Blunder);
            if is_bad || misses_mate {
                moments.push(Moment {
                    ply,
                    loss,
                    is_missed_win: misses_mate || (before >= DECIDED && after <= NO_LONGER_WINNING),
                });
            }
        }
        // Stable, so of two that are equal the earlier one comes first.
        moments.sort_by(|a, b| b.loss.total_cmp(&a.loss));
        moments.truncate(MOST_MOMENTS);
        moments
    }
}

#[cfg(test)]
mod tests {
    use chesson_core::GameTree;

    use super::*;

    fn game(text: &str) -> ParsedGame {
        GameTree::from_text(text).unwrap().tree.to_game().unwrap().1
    }

    /// A position with these lines: the evaluation for White and the first move.
    fn found(lines: &[(i32, &str)]) -> Found {
        Found::from_lines(
            lines
                .iter()
                .map(|&(cp, mv)| Line {
                    score: Eval::Cp(cp),
                    moves: vec![mv.to_owned()],
                })
                .collect(),
        )
        .unwrap()
    }

    fn labels(review: &GameReview) -> Vec<Label> {
        let played = review.positions.iter().filter_map(|p| p.played.as_ref());
        played.map(|played| played.label).collect()
    }

    /// The label of the last move of `text`, where the engine found `before` ahead of it and `after` behind it.
    fn last_label(text: &str, before: &[(i32, &str)], after: i32) -> Label {
        let game = game(text);
        let mut all = vec![found(&[(0, "a1a1")]); game.moves.len() - 1];
        all.push(found(before));
        all.push(found(&[(after, "a1a1")]));
        let review = review(&game, &all).unwrap();
        *labels(&review).last().unwrap()
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_sound_sacrifice_is_brilliant() {
        let greek = "[SetUp \"1\"]\n[FEN \"rnbq1rk1/pppnbppp/4p3/3pP3/3P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 1\"]\n\n1. Bxh7+ *";
        let lines = [(250, "d3h7"), (60, "e1g1")];
        assert_eq!(last_label(greek, &lines, 240), Label::Brilliant);
        // Nearly the best is enough, but it has to work.
        let lines = [(150, "e1g1"), (140, "d3h7")];
        assert_eq!(last_label(greek, &lines, 140), Label::Brilliant);
        assert_eq!(last_label(greek, &lines, -250), Label::Blunder);
        // The best move by the engine's first look, but not by its second.
        let lines = [(150, "d3h7"), (140, "e1g1")];
        assert_eq!(last_label(greek, &lines, 60), Label::Best);
        // Anything draws.
        let lines = [(0, "d3h7"), (0, "e1g1")];
        assert_eq!(last_label(greek, &lines, 0), Label::Best);
        let lines = [(-100, "d3h7"), (-120, "e1g1")];
        assert_eq!(last_label(greek, &lines, -100), Label::Best);
        // Nothing to find when anything wins.
        let lines = [(900, "d3h7"), (700, "e1g1")];
        assert_eq!(last_label(greek, &lines, 900), Label::Best);
    }

    // Verifies: FR-REV-03
    #[test]
    fn what_comes_back_or_was_lost_anyway_is_no_sacrifice() {
        // The fork trick gives a knight for a pawn, and the next pawn wins a piece back.
        let trick = game("1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Nc3 Nxe4 *");
        let after = |line: &[&str]| Found {
            score: Eval::Cp(0),
            lines: vec![Line {
                score: Eval::Cp(0),
                moves: line.iter().map(|&mv| mv.to_owned()).collect(),
            }],
        };
        let label = |last: Found| {
            let mut all = vec![found(&[(0, "f6e4"), (60, "f8c5")]); trick.moves.len()];
            all.push(last);
            *labels(&review(&trick, &all).unwrap()).last().unwrap()
        };
        let accepted = after(&["c3e4", "d7d5", "c4d3", "d5e4", "d3e4"]);
        assert_eq!(label(accepted), Label::Best);
        // If the piece stays lost, or taking it is a mistake, it is one, because nothing else holds the draw.
        assert_eq!(label(after(&["c3e4", "a7a6", "a2a3"])), Label::Brilliant);
        assert_eq!(label(after(&["e1g1"])), Label::Brilliant);

        // White's queen is attacked and lost either way.
        let lost = "[SetUp \"1\"]\n[FEN \"4k3/8/2p5/3Q4/8/8/P7/R3K3 w Q - 0 1\"]\n\n1. a3 *";
        let lines = [(100, "a2a3"), (50, "a2a4")];
        assert_eq!(last_label(lost, &lines, 100), Label::Best);
        // Stepping out of check can cost a piece.
        let check = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/2n5/3B4/R3K2q w - - 0 1\"]\n\n1. Kf2 *";
        let lines = [(300, "e1f2"), (-300, "a2a4")];
        assert_eq!(last_label(check, &lines, 300), Label::Best);
    }

    // Verifies: FR-REV-03
    #[test]
    fn the_only_good_move_is_great() {
        let quiet = "1. e4 e5 2. Nf3 *";
        let only = [(30, "g1f3"), (-100, "f1c4")];
        assert_eq!(last_label(quiet, &only, 30), Label::Great);
        let one_of_two = [(30, "g1f3"), (0, "f1c4")];
        assert_eq!(last_label(quiet, &one_of_two, 30), Label::Best);
        // The position is lost, or won, with any move.
        let lost = [(-500, "g1f3"), (-900, "f1c4")];
        assert_eq!(last_label(quiet, &lost, -500), Label::Best);
        let won = [(1000, "g1f3"), (500, "f1c4")];
        assert_eq!(last_label(quiet, &won, 1000), Label::Best);
        // Taking back, and taking what is left hanging, is what anyone would do.
        let takes_back = "1. e4 d5 2. exd5 Qxd5 *";
        let lines = [(20, "d8d5"), (200, "a7a6")];
        assert_eq!(last_label(takes_back, &lines, 20), Label::Best);
        let hanging = "1. e4 Nf6 2. Nc3 d5 3. a3 d4 4. Na2 Nxe4 5. d3 Nc5 6. b4 e6 7. bxc5 *";
        let lines = [(300, "b4c5"), (0, "a1b1")];
        assert_eq!(last_label(hanging, &lines, 300), Label::Best);
        // There was no other move.
        assert_eq!(last_label(quiet, &[(30, "g1f3")], 30), Label::Best);
    }

    // Verifies: FR-REV-02, FR-REV-04
    #[test]
    fn a_game_is_judged_from_both_sides() {
        let game = game("1. f3 e5 2. g4 Qh4#");
        let all = [
            found(&[(20, "e2e4"), (15, "d2d4")]),
            found(&[(-60, "e7e5"), (-50, "d7d5")]),
            found(&[(-60, "e2e4"), (-70, "e2e3")]),
            Found::from_lines(vec![Line {
                score: Eval::Mate(-1),
                moves: vec!["d8h4".to_owned()],
            }])
            .unwrap(),
            Found::at_the_end(GameStatus::Checkmate).unwrap(),
        ];
        let whole = review(&game, &all).unwrap();
        assert_eq!(
            labels(&whole),
            [Label::Inaccuracy, Label::Best, Label::Blunder, Label::Best]
        );
        let last = whole.positions.last().unwrap();
        assert!(last.white_win < 3.0);
        let blunder = whole.positions[3].played.as_ref().unwrap();
        assert_eq!(blunder.best, "e2e4");
        assert!(whole.accuracy.black.unwrap() > 99.0);
        assert!(whole.accuracy.white.unwrap() < 50.0);
        assert_eq!(whole.rating, BothSides::default(), "two moves say nothing");

        // The engine got only this far.
        let part = review(&game, &all[..3]).unwrap();
        assert_eq!(part.positions[..], whole.positions[..3]);
        assert_eq!(review(&game, &[]).unwrap().positions, []);
    }

    // Verifies: FR-REV-04
    #[test]
    fn ten_moves_are_enough_for_a_rating() {
        let game = game(
            "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4",
        );
        let all = vec![found(&[(20, "a1a1"), (10, "a1a1")]); 20];
        let review = review(&game, &all).unwrap();
        assert_eq!(review.rating.white, Some(3000));
        assert_eq!(review.rating.black, None);
    }

    // Verifies: FR-REV-06
    #[test]
    fn the_largest_swings_are_the_critical_moments() {
        let moves = "1. a3 a6 2. b3 b6 3. c3 c6 4. d3 d6 5. e3 e6 6. f3 f6 7. g3 g6 *";
        let game = game(moves);
        let scores = [
            0, 0, 300, 0, 0, -150, -150, -900, 500, 500, 200, 200, 330, 100, 100,
        ];
        let all: Vec<Found> = scores.iter().map(|&cp| found(&[(cp, "a1a1")])).collect();
        let review = review(&game, &all).unwrap();
        let moments = review.moments(&game);
        let mut swings: Vec<(u32, f64)> = (1..)
            .zip(review.positions.windows(2))
            .map(|(ply, pair)| {
                let rise = pair[1].white_win - pair[0].white_win;
                (ply, if ply % 2 == 1 { -rise } else { rise })
            })
            .filter(|&(_, loss)| loss >= 10.0)
            .collect();
        swings.sort_by(|a, b| b.1.total_cmp(&a.1));
        swings.truncate(5);
        assert_eq!(swings.len(), 5);
        let found: Vec<_> = moments.iter().map(|m| (m.ply, m.loss)).collect();
        assert_eq!(found, swings);
        // Black was winning by far and is lost.
        assert_eq!((moments[0].ply, moments[0].is_missed_win), (8, true));
        assert!(!moments.iter().any(|m| m.ply == 2 && m.is_missed_win));
    }

    // Verifies: FR-REV-06
    #[test]
    fn a_missed_mate_is_a_moment_once() {
        let game = game("1. a3 a6 2. b3 b6 3. c3 c6 *");
        let mate = |n| {
            Found::from_lines(vec![Line {
                score: Eval::Mate(n),
                moves: vec!["a1a1".to_owned()],
            }])
            .unwrap()
        };
        let winning = || found(&[(1500, "a1a1")]);
        // White misses a mate twice, and a far one is no surprise.
        let all = [
            mate(2),
            winning(),
            mate(3),
            winning(),
            mate(1),
            mate(1),
            mate(1),
        ];
        let review = review(&game, &all).unwrap();
        let moments = review.moments(&game);
        assert_eq!(moments.len(), 1);
        assert_eq!((moments[0].ply, moments[0].is_missed_win), (1, true));
    }

    // Verifies: FR-REV-06
    #[test]
    fn a_move_that_the_engine_would_have_played_is_no_moment() {
        let game = game("1. a3 a6 2. b3 *");
        let line = |score, first: &str| Line {
            score,
            moves: vec![first.to_owned()],
        };
        // A second look at the position found less, once a mate and once five pawns.
        let all = [
            Found::from_lines(vec![line(Eval::Mate(3), "a2a3")]).unwrap(),
            found(&[(500, "b7b6")]),
            found(&[(500, "b2b3")]),
            found(&[(0, "a1a1")]),
        ];
        let review = review(&game, &all).unwrap();
        assert_eq!(labels(&review), [Label::Best, Label::Best, Label::Best]);
        assert_eq!(review.moments(&game), []);
    }

    // Verifies: FR-REV-03
    #[test]
    fn only_taking_back_is_plain() {
        // White takes a pawn that nobody took anything with, and can lose the pawn again.
        let takes = "1. e4 d5 2. exd5 *";
        let lines = [(30, "e4d5"), (-100, "b1c3")];
        assert_eq!(last_label(takes, &lines, 30), Label::Great);
        // Black answers the capture, but takes nothing back.
        let develops = "1. e4 d5 2. exd5 Nf6 *";
        let lines = [(20, "g8f6"), (200, "a7a6")];
        assert_eq!(last_label(develops, &lines, 20), Label::Great);
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_piece_left_to_be_taken_is_a_sacrifice() {
        // The knight takes nothing itself, and no material comes back.
        let game = game("1. e4 e5 2. Nf3 Nc6 3. Nd4 *");
        let mut all = vec![found(&[(150, "f3d4"), (60, "f1c4")]); game.moves.len()];
        all.push(Found {
            score: Eval::Cp(150),
            lines: vec![Line {
                score: Eval::Cp(150),
                moves: vec!["e5d4".to_owned(), "a2a3".to_owned()],
            }],
        });
        let review = review(&game, &all).unwrap();
        assert_eq!(labels(&review).last(), Some(&Label::Brilliant));
    }

    #[test]
    fn moves_are_counted_for_each_player() {
        // The first player plays the engine's move every time, and the second one gives away five pawns once.
        let counts = |text: &str, gift: i32| {
            let game = game(text);
            let scores = [0, 0, 0, 0, gift, gift];
            let best = game.moves.iter().map(|mv| mv.uci.as_str()).chain(["a1a1"]);
            let mut all: Vec<Found> = scores
                .iter()
                .zip(best)
                .map(|(&cp, mv)| found(&[(cp, mv)]))
                .collect();
            all[3] = found(&[(0, "a1a1")]);
            let review = review(&game, &all).unwrap();
            [true, false].map(|is_white| {
                [Label::Best, Label::Blunder].map(|label| review.count(is_white, label))
            })
        };
        assert_eq!(counts("1. a3 a6 2. b3 b6 3. c3 *", 500), [[3, 0], [1, 1]]);
        let black_first = "[SetUp \"1\"]\n[FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1\"]\n\n1... a6 2. a3 b6 3. b3 c6 *";
        assert_eq!(counts(black_first, -500), [[1, 1], [3, 0]]);
    }

    // Verifies: FR-REV-04
    #[test]
    fn the_second_player_gets_a_rating_after_ten_moves_too() {
        let game = game(
            "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7",
        );
        let all = vec![found(&[(20, "a1a1"), (10, "a1a1")]); 21];
        let rating = review(&game, &all).unwrap().rating;
        assert_eq!((rating.white, rating.black), (Some(3000), Some(3000)));
    }

    // Verifies: FR-REV-06
    #[test]
    fn only_a_mate_of_ones_own_can_be_missed() {
        let mate = |n| {
            Found::from_lines(vec![Line {
                score: Eval::Mate(n),
                moves: vec!["a1a1".to_owned()],
            }])
            .unwrap()
        };
        // White mates another way than the engine would have.
        let mates = game("1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7# *");
        let mut all = vec![mate(2); mates.moves.len()];
        all.push(Found::at_the_end(GameStatus::Checkmate).unwrap());
        assert_eq!(review(&mates, &all).unwrap().moments(&mates), []);
        // White was being mated, and no longer is.
        let escapes = game("1. a3 *");
        let all = [mate(-3), found(&[(-900, "a7a6")])];
        assert_eq!(review(&escapes, &all).unwrap().moments(&escapes), []);
    }
}
