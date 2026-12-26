//! The review of a whole game, from what an engine found in each of its positions.

use std::cmp::min_by;

use chesson_core::{
    CoreError, Exchange, GameStatus, ParsedGame, Phases, exchange, material_won, phases,
};
use serde::Serialize;

use crate::{
    Eval, Explanation, Gain, Kind, Label, MoveVerdict, Thresholds, estimated_rating, game_accuracy,
    insights, judge_move,
};

/// Above this chance to win, the game counts as decided: a move that keeps it there is nothing special.
const DECIDED: f64 = 80.0;
/// Below this chance to win, no move saves the game.
const LOST: f64 = 100.0 - DECIDED;
/// From this chance to win on, the mover is a little better.
const BETTER: f64 = 52.0;
/// How much worse the second-best move has to be for the best one to be Great: as much as a Mistake.
const ONLY_MOVE_GAP: f64 = 10.0;
/// How much worse the second-best move has to be by a first look at it, so that it is worth a closer one.
const NEARLY_ONLY_MOVE_GAP: f64 = 6.0;
/// How many pawns' worth of material a Brilliant move gives up at least, and a Great move doesn't simply win.
const SACRIFICE: i32 = 2;
/// How far the engine's line is followed to see whether what was given up comes back: the capture and two moves by each
/// side.
const FOLLOWED: usize = 5;
/// A win is missed if the chance to win falls from [`DECIDED`] to this.
const NO_LONGER_WINNING: f64 = 60.0;
/// A mate in more moves than this is no Miss if it only takes longer.
const MATE_IN_SIGHT: u32 = 2;
/// What a piece is worth to the engine, in hundredths of a pawn.
const WORTH_A_PIECE: f64 = 300.0;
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

    /// Adds lines of another search behind the best one, which stays, because the search that found it went deeper. None
    /// of them can be better than it. They keep their own evaluations: to move them by what the two searches say about
    /// the best move was tried, and finds fewer of the Great moves that a much deeper search finds.
    pub fn add_others(&mut self, lines: Vec<Line>, is_white_to_move: bool) {
        let Some(best) = self.lines.first() else {
            return;
        };
        let (first, score) = (best.moves.first().cloned(), best.score);
        let worth = |score: Eval| {
            let white = score.to_cp(is_white_to_move);
            if is_white_to_move { white } else { -white }
        };
        let most = lines.len();
        self.lines.truncate(1);
        let others = lines
            .into_iter()
            .filter(|line| line.moves.first() != first.as_ref());
        self.lines.extend(others.map(|line| Line {
            score: min_by(line.score, score, |&a, &b| worth(a).total_cmp(&worth(b))),
            ..line
        }));
        // The other search may have preferred another move. There are still no more lines than it was asked for.
        self.lines.truncate(most.max(1));
    }

    /// Whether the best line leaves the second one so far behind that the best move could be the only good one. A look with
    /// few nodes asks for a little less than a Great move needs.
    pub fn may_have_one_good_move(&self, is_white_to_move: bool) -> bool {
        let win = |line: &Line| chance(line.score, is_white_to_move);
        matches!(&self.lines[..], [best, other, ..] if win(best) - win(other) >= NEARLY_ONLY_MOVE_GAP)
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

impl<T: Copy> BothSides<T> {
    /// The value of one of them.
    fn of(self, is_white: bool) -> T {
        if is_white { self.white } else { self.black }
    }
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
    let elo = known_ratings(game);
    let played = plays(game, &fens, found)?;
    let positions: Vec<ReviewedPosition> = found
        .iter()
        .zip(&fens)
        .enumerate()
        .map(|(ply, (here, _))| ReviewedPosition {
            white_win: here.score.white_win_percent(is_white_to_move(ply)),
            found: here.clone(),
            played: ply
                .checked_sub(1)
                .map(|from| played[from].judge(&found[from], here)),
        })
        .collect();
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
    let mut review = GameReview {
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
    };
    review.look_at_what_was_lost(game, elo)?;
    Ok(review)
}

/// The moves between the positions of `found`, with what the labels need to know about them.
fn plays<'a>(
    game: &'a ParsedGame,
    fens: &[String],
    found: &[Found],
) -> Result<Vec<Played<'a>>, CoreError> {
    let elo = known_ratings(game);
    let mut before: Option<Exchange> = None;
    let mut plays = Vec::with_capacity(game.moves.len());
    for ((played, here), pair) in game
        .moves
        .iter()
        .zip(found.iter().skip(1))
        .zip(fens.windows(2))
    {
        let uci = &played.uci;
        let is_white = pair[0].contains(" w ");
        let captures = exchange(&pair[0], uci)?;
        let takes_back = before.is_some_and(|b| b.taken > 0 && b.to == captures.to);
        plays.push(Played {
            uci,
            is_white,
            rating: elo.of(is_white),
            is_sacrifice: is_sacrifice(&captures, &pair[1], here)?,
            // What anyone would do.
            is_plain: takes_back || captures.balance() >= SACRIFICE || here.score == Eval::Mate(0),
        });
        before = Some(captures);
    }
    Ok(plays)
}

/// Where one line of the engine doesn't say enough.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecondLooks {
    /// The positions where the engine's best move was played, and is Brilliant or Great if every other move is bad
    /// enough.
    pub rivals: Vec<usize>,
    /// The positions before and after each move that could be Brilliant. Before it, a small distance to the other moves
    /// is enough, and after it, the material may come back when the other side takes.
    pub sacrifices: Vec<usize>,
    /// The positions before each Inaccuracy, Mistake, Miss and Blunder.
    pub lapses: Vec<usize>,
}

/// Finds out where it takes more than the best line, which is all that `found` needs to have (FR-REV-02).
///
/// # Errors
/// Fails if a move of the game is not legal, which never happens in a game that was read.
pub fn second_looks(game: &ParsedGame, found: &[Found]) -> Result<SecondLooks, CoreError> {
    let plays = plays(game, &game.fens(), found)?;
    let mut looks = SecondLooks::default();
    for (from, played) in plays.iter().enumerate() {
        // As if every other move lost.
        let (verdict, is_best) = played.verdict(&found[from], &found[from + 1]);
        let Some(label) = played.special(verdict, is_best, 0.0) else {
            continue;
        };
        if is_best {
            looks.rivals.push(from);
        }
        if label == Label::Brilliant {
            looks.sacrifices.extend(is_best.then_some(from));
            // Where the game is over nobody takes.
            let is_on = !found[from + 1].lines.is_empty();
            looks.sacrifices.extend(is_on.then_some(from + 1));
        }
    }
    let labels = review(game, found)?;
    let played = labels.positions.iter().skip(1).enumerate();
    let lapses = played.filter_map(|(from, position)| {
        let played = position.played.as_ref()?;
        (played.label >= Label::Inaccuracy).then_some(from)
    });
    looks.lapses = lapses.collect();
    Ok(looks)
}

/// The ratings that the game names. The other player's says more than nothing where only one is known.
fn known_ratings(game: &ParsedGame) -> BothSides<Option<u32>> {
    let elo = |tag| {
        let rating = game.header(tag)?.trim().parse().ok()?;
        (rating > 0).then_some(rating)
    };
    let (white, black) = (elo("WhiteElo"), elo("BlackElo"));
    BothSides {
        white: white.or(black),
        black: black.or(white),
    }
}

/// A move and what the labels need to know about it.
struct Played<'a> {
    uci: &'a str,
    is_white: bool,
    rating: Option<u32>,
    is_sacrifice: bool,
    /// It takes back, wins material by a plain capture, or mates.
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

/// Whether the move loses material, or the game at once.
fn is_costly(explanation: &Explanation) -> bool {
    match explanation {
        Explanation::AllowsMate { .. } | Explanation::Stalemates | Explanation::Allows { .. } => {
            true
        }
        // What the other side has just taken stays lost.
        Explanation::Misses { gain, .. } => *gain == Gain::Back,
        Explanation::MissesMate { .. } | Explanation::Weakens { .. } => false,
    }
}

/// Whether the engine finds the position worse by a piece after a move that costs much. An attack can be worth that much
/// long before it takes anything.
fn is_worse_by_a_piece(before: &Found, after: &Found) -> bool {
    // Whose turn it is only matters after mate, and that costs nothing.
    let [was, is] = [before, after].map(|found| found.score.to_cp(true));
    (was - is).abs() >= WORTH_A_PIECE
}

impl Played<'_> {
    /// How much the move lost, and whether the engine would have played it.
    fn verdict(&self, before: &Found, after: &Found) -> (MoveVerdict, bool) {
        let best = before.lines.first().and_then(|line| line.moves.first());
        let is_best = best.is_none_or(|best| best == self.uci);
        let verdict = judge_move(
            before.score,
            after.score,
            self.is_white,
            self.rating,
            is_best,
            Thresholds::CURRENT,
        );
        (verdict, is_best)
    }

    fn judge(&self, before: &Found, after: &Found) -> ReviewedMove {
        let (verdict, is_best) = self.verdict(before, after);
        // Without another move there was nothing to find.
        let other = before
            .lines
            .iter()
            .find(|line| line.moves.first().is_some_and(|first| first != self.uci));
        let special = other.and_then(|line| {
            let win = chance(line.score, self.is_white);
            self.special(verdict, is_best, win)
        });
        let best = before.lines.first().and_then(|line| line.moves.first());
        ReviewedMove {
            label: special.unwrap_or(verdict.label),
            accuracy: verdict.accuracy,
            best: best.map_or(self.uci, String::as_str).to_owned(),
        }
    }

    /// Brilliant or Great, if the move is. `other` is the chance to win with the best of the other moves.
    fn special(&self, verdict: MoveVerdict, is_best: bool, other: f64) -> Option<Label> {
        if other >= DECIDED || verdict.loss >= Thresholds::CURRENT.excellent {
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

/// The chance to win of the side that is to move, by the curve that is the same for everyone.
pub(crate) fn chance(score: Eval, is_white: bool) -> f64 {
    let white = score.white_win_percent(is_white);
    if is_white { white } else { 100.0 - white }
}

impl GameReview {
    /// A move that lets go what the other side had just given is a Miss: what its mistake was worth, or a mate that was in
    /// sight. Any other move that costs much is only a Blunder if it loses material or allows a mate, and a Mistake if not.
    fn look_at_what_was_lost(
        &mut self,
        game: &ParsedGame,
        elo: BothSides<Option<u32>>,
    ) -> Result<(), CoreError> {
        for ply in 2..self.positions.len() {
            if self.is_given_mate_let_go(ply)
                && let Some(played) = &mut self.positions[ply].played
                && played.label > Label::Best
            {
                played.label = Label::Miss;
            }
        }
        let is_costly_size =
            |played: &ReviewedMove| matches!(played.label, Label::Mistake | Label::Blunder);
        let has_cost = |position: &ReviewedPosition| {
            let played = position.played.as_ref();
            played.is_some_and(is_costly_size)
        };
        if !self.positions.iter().any(has_cost) {
            return Ok(());
        }
        let insights = insights(game, self)?;
        for ply in 1..self.positions.len() {
            if !has_cost(&self.positions[ply]) {
                continue;
            }
            let [before, after] = [ply - 1, ply].map(|at| &self.positions[at].found);
            let label = if self.is_given_chance_let_go(ply, elo) {
                Some(Label::Miss)
            } else if insights[ply].explanation.as_ref().is_some_and(is_costly)
                || is_worse_by_a_piece(before, after)
            {
                None
            } else {
                Some(Label::Mistake)
            };
            if let (Some(label), Some(played)) = (label, &mut self.positions[ply].played) {
                played.label = label;
            }
        }
        Ok(())
    }

    /// Whether White made the move that led to this position.
    fn is_by_white(&self, ply: usize) -> bool {
        ply.is_multiple_of(2) != self.is_white_first
    }

    /// Whether the other side's last move was a mistake, and this one costs so much that nothing is left of it. If the
    /// player is now worse off by a whole Blunder than before both, it was more than a missed chance.
    fn is_given_chance_let_go(&self, ply: usize, elo: BothSides<Option<u32>>) -> bool {
        let is_white = self.is_by_white(ply);
        // The chance of one side after this many half-moves. Whose turn it is only matters after mate, and a move that mates
        // costs nothing.
        let chance = |at: usize, of_white: bool| {
            let score = self.positions[at].found.score;
            score.win_percent(of_white, true, elo.of(of_white))
        };
        // Without the move that the other side made before, there is nothing that it gave.
        ply.checked_sub(2).is_some_and(|earlier| {
            let given = chance(earlier, !is_white) - chance(ply - 1, !is_white);
            let lost = chance(earlier, is_white) - chance(ply, is_white);
            let was_worth_less = lost >= Thresholds::CURRENT.blunder;
            given >= Thresholds::CURRENT.inaccuracy && !was_worth_less
        })
    }

    /// Whether the other side's last move brought a mate in one or two into sight, and this one makes it take longer, or
    /// loses it.
    fn is_given_mate_let_go(&self, ply: usize) -> bool {
        let is_white = self.is_by_white(ply);
        let mates = |at: usize| self.positions[at].found.score.mates_in(is_white);
        mates(ply - 1).is_some_and(|given| {
            let is_longer = |at| mates(at).is_none_or(|moves| moves > given);
            given <= MATE_IN_SIGHT && is_longer(ply - 2) && is_longer(ply)
        })
    }

    /// What the move that led to this position is shown as. `known_plies` says how many half-moves of the game are known
    /// theory ([`Theory`](chesson_core::Theory)). `None` for the start position and for what isn't known yet.
    pub fn kind(&self, ply: usize, known_plies: usize) -> Option<Kind> {
        let played = self.positions.get(ply)?.played.as_ref()?;
        Some(Kind::of(played.label, ply <= known_plies))
    }

    /// How many moves of this kind a player made.
    pub fn count(&self, is_white: bool, kind: Kind, known_plies: usize) -> u32 {
        let first = if is_white == self.is_white_first {
            1
        } else {
            2
        };
        let moves = (first..self.positions.len())
            .step_by(2)
            .filter(|&ply| self.kind(ply, known_plies) == Some(kind))
            .count();
        u32::try_from(moves).unwrap_or(u32::MAX)
    }

    /// The moves that decided the game, the largest swing first (FR-REV-06): Mistakes, Misses, Blunders, and the first
    /// mate in sight that each player missed. At most five. `game` is the one that was reviewed.
    pub fn moments(&self, game: &ParsedGame) -> Vec<Moment> {
        let mut moments = self.swings(game);
        moments.truncate(MOST_MOMENTS);
        moments
    }

    /// The same without a limit.
    pub fn swings(&self, game: &ParsedGame) -> Vec<Moment> {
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
            let is_bad = played.label >= Label::Mistake;
            if is_bad || misses_mate {
                moments.push(Moment {
                    ply,
                    loss,
                    is_missed_win: misses_mate
                        || played.label == Label::Miss
                        || (before >= DECIDED && after <= NO_LONGER_WINNING),
                });
            }
        }
        // Stable, so of two that are equal the earlier one comes first.
        moments.sort_by(|a, b| b.loss.total_cmp(&a.loss));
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
        // Stepping out of check can cost a piece. If only one square is good, that is something to find.
        let check = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/2n5/3B4/R3K2q w - - 0 1\"]\n\n1. Kf2 *";
        let lines = [(300, "e1f2"), (-300, "a2a4")];
        assert_eq!(last_label(check, &lines, 300), Label::Great);
    }

    // Verifies: FR-REV-02
    #[test]
    fn other_lines_stand_behind_the_best_one() {
        let first_moves = |found: &Found| -> Vec<(Eval, String)> {
            let lines = found.lines.iter();
            lines
                .map(|line| (line.score, line.moves[0].clone()))
                .collect()
        };
        let lines = |all: &[(i32, &str)]| found(all).lines;
        let expected = |all: &[(i32, &str)]| -> Vec<(Eval, String)> {
            let lines = all.iter();
            lines
                .map(|&(cp, mv)| (Eval::Cp(cp), mv.to_owned()))
                .collect()
        };
        // The best move keeps its evaluation, and none is better than it.
        let mut white = found(&[(30, "e2e4")]);
        white.add_others(lines(&[(50, "d2d4"), (20, "e2e4"), (10, "c2c4")]), true);
        assert_eq!(
            first_moves(&white),
            expected(&[(30, "e2e4"), (30, "d2d4"), (10, "c2c4")])
        );
        assert_eq!(white.score, Eval::Cp(30));
        let mut black = found(&[(-30, "e7e5")]);
        black.add_others(lines(&[(-50, "c7c5"), (10, "e7e6"), (20, "a7a6")]), false);
        // Three were asked for.
        assert_eq!(
            first_moves(&black),
            expected(&[(-30, "e7e5"), (-30, "c7c5"), (10, "e7e6")])
        );
        // A later look takes the place of an earlier one.
        black.add_others(lines(&[(-28, "e7e5"), (90, "c7c5")]), false);
        assert_eq!(
            first_moves(&black),
            expected(&[(-30, "e7e5"), (90, "c7c5")])
        );
        assert!(black.may_have_one_good_move(false));
        assert!(!black.may_have_one_good_move(true));
        assert!(!white.may_have_one_good_move(true));
        assert!(!found(&[(30, "e2e4")]).may_have_one_good_move(true));

        // Where the game is over there is nothing to add.
        let mut over = Found::at_the_end(GameStatus::Checkmate).unwrap();
        over.add_others(lines(&[(0, "e2e4")]), true);
        assert_eq!(over.lines, []);
    }

    // Verifies: FR-REV-02, FR-REV-03
    #[test]
    fn a_second_look_goes_where_it_can_change_or_explain_a_label() {
        let looks = |text: &str, all: &[(i32, &str)]| {
            let found: Vec<Found> = all.iter().map(|&line| found(&[line])).collect();
            second_looks(&game(text), &found).unwrap()
        };
        let expected = |rivals: &[usize], lapses: &[usize]| SecondLooks {
            rivals: rivals.to_vec(),
            sacrifices: Vec::new(),
            lapses: lapses.to_vec(),
        };
        // The first move was the best. The second one was not, but good enough. The third one was a mistake.
        let text = "1. e4 e5 2. g4 *";
        let all = [(30, "e2e4"), (30, "c7c5"), (35, "g1f3"), (-150, "d7d5")];
        assert_eq!(looks(text, &all), expected(&[0], &[2]));
        // No move saves a lost position, but the other side has something to throw away.
        let all = [
            (-900, "e2e4"),
            (-900, "e7e5"),
            (-900, "g2g4"),
            (-900, "d7d5"),
        ];
        assert_eq!(looks(text, &all), expected(&[1], &[]));
        // Taking back needs no look, and a review that has only begun is no problem.
        let text = "1. e4 d5 2. exd5 Qxd5 *";
        let all = [
            (20, "e2e4"),
            (20, "d7d5"),
            (20, "e4d5"),
            (20, "d8d5"),
            (20, "b1c3"),
        ];
        assert_eq!(looks(text, &all), expected(&[0, 1, 2], &[]));
        assert_eq!(looks(text, &all[..2]), expected(&[0], &[]));
        // The engine's own move, which loses all the same once it is on the board.
        let all = [(30, "e2e4"), (-900, "d8h4")];
        assert_eq!(looks("1. e4 *", &all), expected(&[], &[]));
        assert_eq!(looks(text, &[]), SecondLooks::default());
    }

    // Verifies: FR-REV-02, FR-REV-03
    #[test]
    fn a_second_look_goes_to_both_sides_of_a_sacrifice() {
        let looks = |text: &str, found: &[Found]| {
            let looks = second_looks(&game(text), found).unwrap();
            (looks.rivals, looks.sacrifices)
        };
        let greek = "[SetUp \"1\"]\n[FEN \"rnbq1rk1/pppnbppp/4p3/3pP3/3P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 1\"]\n\n1. Bxh7+ *";
        let best = [found(&[(250, "d3h7")]), found(&[(240, "g8h7")])];
        assert_eq!(looks(greek, &best), (vec![0], vec![0, 1]));
        // Where another move is a little better, only what follows can tell.
        let nearly = [found(&[(150, "e1g1")]), found(&[(140, "g8h7")])];
        assert_eq!(looks(greek, &nearly), (vec![], vec![1]));
        // The bishop takes the last pawn. Nobody takes it, because the game is over: a draw.
        let last = "[SetUp \"1\"]\n[FEN \"8/8/8/3k4/4p3/8/2B5/K7 w - - 0 1\"]\n\n1. Bxe4+ *";
        let over = Found::at_the_end(GameStatus::InsufficientMaterial).unwrap();
        let all = [found(&[(0, "c2e4")]), over];
        assert_eq!(looks(last, &all), (vec![0], vec![0]));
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
        // To mate is what everyone wants, however bad the other moves are.
        let mate = game("1. f3 e5 2. g4 Qh4# *");
        let mut all = vec![found(&[(-60, "d8h4"), (100, "a7a6")]); mate.moves.len()];
        all.push(Found::at_the_end(GameStatus::Checkmate).unwrap());
        let label_of = |all: &[Found]| *labels(&review(&mate, all).unwrap()).last().unwrap();
        assert_eq!(label_of(&all), Label::Best);
        all[mate.moves.len()] = found(&[(-60, "e1f1")]);
        assert_eq!(label_of(&all), Label::Great);
    }

    /// The labels of a game with these lines of the engine: the evaluation for White, and the moves.
    fn judged(text: &str, lines: &[(i32, &str)]) -> Vec<Label> {
        let all: Vec<Found> = lines
            .iter()
            .map(|&(cp, moves)| Line {
                score: Eval::Cp(cp),
                moves: moves.split(' ').map(str::to_owned).collect(),
            })
            .map(|line| Found::from_lines(vec![line]).unwrap())
            .collect();
        labels(&review(&game(text), &all).unwrap())
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_blunder_loses_material() {
        let knight = |mv: &str| {
            format!("[SetUp \"1\"]\n[FEN \"4k3/8/2n5/8/8/8/6PP/3Q2K1 b - - 0 1\"]\n\n1... {mv} *")
        };
        let after = |mv: &str, answer| judged(&knight(mv), &[(100, "c6e7 d1d4"), answer]);
        assert_eq!(after("Nd4", (380, "d1d4 e8e7")), [Label::Blunder]);
        // As much worse, but nothing is lost.
        assert_eq!(after("Nb8", (380, "d1d4 e8e7")), [Label::Mistake]);
        // The attack is worth a piece.
        assert_eq!(after("Nb8", (399, "d1d4 e8e7")), [Label::Mistake]);
        assert_eq!(after("Nb8", (400, "d1d4 e8e7")), [Label::Blunder]);

        // Black takes a knight, and White doesn't take back.
        let lets_go = judged(
            "[SetUp \"1\"]\n[FEN \"r3k3/8/2n5/8/3N4/4P3/6PP/6K1 b - - 0 1\"]\n\n1... Nxd4 2. h3 *",
            &[
                (-250, "c6d4 e3d4"),
                (-250, "e3d4 a8a4"),
                (-800, "d4c6 h3h4"),
            ],
        );
        assert_eq!(lets_go, [Label::Best, Label::Blunder]);
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_chance_that_was_just_given_and_let_go_is_a_miss() {
        // Black's king goes where a knight can fork it with the rook, and White plays something else.
        let text =
            "[SetUp \"1\"]\n[FEN \"r2k4/8/8/1N6/8/8/6PP/6K1 b - - 0 1\"]\n\n1... Ke8 2. h3 *";
        let label = |before, forks, after| {
            let lines = [
                (before, "a8a5 b5c3 d8c7"),
                (forks, "b5c7 e8d7 c7a8"),
                (after, "a8b8 b5d4"),
            ];
            judged(text, &lines)[1]
        };
        assert_eq!(label(-200, 600, -200), Label::Miss);
        // No win is needed, and something may be left of it.
        assert_eq!(label(-150, 100, -180), Label::Miss);
        assert_eq!(label(-200, 600, 260), Label::Miss);
        // It was there before.
        assert_eq!(label(250, 250, -30), Label::Mistake);
        assert_eq!(label(600, 600, -200), Label::Blunder);
        // An Inaccuracy gives nothing that has to be used.
        assert_eq!(label(150, 250, 30), Label::Mistake);
        // White has lost some of their own as well, and then as much as a Blunder.
        assert_eq!(label(100, 250, -30), Label::Miss);
        assert_eq!(label(100, 250, -130), Label::Blunder);

        // The same for Black.
        let mirrored = "[SetUp \"1\"]\n[FEN \"6k1/6pp/8/8/1n6/8/8/R2K4 w - - 0 1\"]\n\n1. Ke1 h6 *";
        let label = |before, forks, after| {
            let lines = [
                (before, "a1a4 b4c6 d1c2"),
                (forks, "b4c2 e1d2 c2a1"),
                (after, "a1b1 b4d5"),
            ];
            judged(mirrored, &lines)[1]
        };
        assert_eq!(label(200, -600, 200), Label::Miss);
        assert_eq!(label(-250, -250, 30), Label::Mistake);

        // Nobody knows what Black did before.
        let first = "[SetUp \"1\"]\n[FEN \"r3k3/8/8/1N6/8/8/6PP/6K1 w - - 0 1\"]\n\n1. h3 *";
        let lines = [(250, "b5c7 e8d7 c7a8"), (-30, "a8b8 b5d4")];
        assert_eq!(judged(first, &lines), [Label::Mistake]);
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_mate_in_sight_that_was_just_given_and_let_go_is_a_miss() {
        let text =
            "[SetUp \"1\"]\n[FEN \"r2k4/8/8/1N6/8/8/6PP/6K1 b - - 0 1\"]\n\n1... Ke8 2. h3 *";
        let label = |scores: [Eval; 3]| {
            let lines = ["a8a5 b5c3", "b5c7 e8d7", "a8b8 b5d4"];
            let all = scores.into_iter().zip(lines).map(|(score, moves)| {
                let moves = moves.split(' ').map(str::to_owned).collect();
                Found::from_lines(vec![Line { score, moves }]).unwrap()
            });
            let review = review(&game(text), &all.collect::<Vec<_>>()).unwrap();
            labels(&review)[1]
        };
        let mates = |moves: [i32; 3]| label(moves.map(Eval::Mate));
        assert_eq!(mates([6, 1, 3]), Label::Miss);
        assert_eq!(mates([5, 2, 8]), Label::Miss);
        assert_eq!(
            label([Eval::Cp(900), Eval::Mate(2), Eval::Cp(900)]),
            Label::Miss
        );
        // As near as before, though a move was lost.
        assert_eq!(mates([6, 2, 2]), Label::Excellent);
        // It was in sight before.
        assert_eq!(mates([1, 1, 3]), Label::Excellent);
        // Nobody sees that far.
        assert_eq!(mates([6, 3, 5]), Label::Excellent);
        // The other side mates.
        assert_eq!(mates([-6, -1, -1]), Label::Best);
    }

    // Verifies: FR-REV-03
    #[test]
    fn the_same_loss_weighs_less_at_a_lower_rating() {
        let label = |tags: &str| {
            let text = format!("{tags}\n\n1. a3 *");
            judged(&text, &[(0, "e2e4"), (-130, "e7e5")])[0]
        };
        assert_eq!(label(""), Label::Mistake);
        assert_eq!(label("[WhiteElo \"2300\"]"), Label::Mistake);
        assert_eq!(label("[WhiteElo \"1000\"]"), Label::Inaccuracy);
        // Players meet others of about their strength.
        assert_eq!(label("[BlackElo \"1000\"]"), Label::Inaccuracy);
        let both = "[WhiteElo \"2300\"]\n[BlackElo \"1000\"]";
        assert_eq!(label(both), Label::Mistake);
        for unknown in ["?", "0", "-"] {
            assert_eq!(label(&format!("[WhiteElo \"{unknown}\"]")), Label::Mistake);
        }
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

        // Known theory changes only what the moves are shown as (FR-UI-03): the numbers above stay.
        let kinds = |known| {
            (0..=5)
                .map(|ply| whole.kind(ply, known))
                .collect::<Vec<_>>()
        };
        let judged = |label| Some(Kind::Judged(label));
        let (slip, blunder) = (judged(Label::Inaccuracy), judged(Label::Blunder));
        let best = judged(Label::Best);
        assert_eq!(kinds(0), [None, slip, best, blunder, best, None]);
        assert_eq!(
            kinds(2),
            [None, slip, Some(Kind::Book), blunder, best, None]
        );
        let counts = |is_white, known| {
            let count = |kind| whole.count(is_white, kind, known);
            Kind::ALL.map(count)
        };
        assert_eq!(counts(true, 2), [0, 0, 0, 0, 0, 0, 1, 0, 0, 1]);
        assert_eq!(counts(false, 2), [0, 0, 1, 0, 0, 1, 0, 0, 0, 0]);
        assert_eq!(counts(false, 4), [0, 0, 0, 0, 0, 2, 0, 0, 0, 0]);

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
                [Label::Best, Label::Blunder]
                    .map(|label| review.count(is_white, Kind::Judged(label), 0))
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
