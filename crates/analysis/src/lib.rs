//! Scoring model for game review, version [`SCORING_VERSION`].
//!
//! The model follows the openly documented approach used by Lichess:
//! centipawns become a win probability through a logistic curve, each move
//! is scored by how much win probability it gave away, and a game's accuracy
//! blends a volatility-weighted mean with a harmonic mean. Labels follow what
//! Chess.com publishes about its own: they go by the points that the mover
//! can expect at their rating, and by what the move really lost. See
//! `docs/spec/scoring.md`.

// A pure crate prints nothing: it returns what it has to say. The crate-rules check also bans
// the console handles in `std::io` (docs/specs/crate-rules.md).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod explain;
mod puzzle;
mod rating;
mod review;

use serde::Serialize;

pub use explain::{Explanation, Gain, Insight, MotifRecord, Outcome, Standing, insights};
pub use puzzle::{has_one_answer, possible_puzzles};
pub use rating::estimated_rating;
pub use review::{
    BothSides, Found, GameReview, Line, Moment, ReviewedMove, ReviewedPosition, SecondLooks,
    review, second_looks,
};

/// Bumped whenever any formula or threshold changes, and stored with every review.
pub const SCORING_VERSION: u32 = 6;

/// An engine score from White's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Eval {
    /// Centipawns, positive is good for White.
    Cp(i32),
    /// Mate in N moves; positive means White mates, negative means Black mates.
    /// `Mate(0)` means the side to move is checkmated, as UCI engines report
    /// it, so reading it needs the side to move.
    Mate(i32),
}

impl Eval {
    /// Convert to centipawns for White, mapping mates to large but finite
    /// values so shorter mates rank above longer ones and a delivered mate
    /// ranks above all of them. `white_to_move` only matters for `Mate(0)`.
    pub fn to_cp(self, white_to_move: bool) -> f64 {
        match self {
            Self::Cp(cp) => f64::from(cp),
            Self::Mate(n) => {
                let distance = f64::from(n.unsigned_abs().min(10));
                let white_wins = match n.signum() {
                    0 => !white_to_move,
                    sign => sign > 0,
                };
                let sign = if white_wins { 1.0 } else { -1.0 };
                (21.0 - distance) * 100.0 * sign
            }
        }
    }

    /// In how many moves this side mates. `None` if it doesn't, and once it has.
    pub(crate) fn mates_in(self, for_white: bool) -> Option<u32> {
        let Self::Mate(moves) = self else {
            return None;
        };
        let moves = if for_white { moves } else { -moves };
        u32::try_from(moves).ok().filter(|&moves| moves != 0)
    }

    /// Whether a move that led from this score to `after` gave nothing away: the score is as good for the side that
    /// moved, or the mate is as near as it can be, or as far off as it was.
    fn is_kept_by(self, after: Self, white_moved: bool) -> bool {
        let of_mover = |score: i32| if white_moved { score } else { -score };
        match (self, after) {
            // Whoever moves has given mate.
            (_, Self::Mate(0)) => true,
            (Self::Cp(was), Self::Cp(is)) => of_mover(is) >= of_mover(was),
            (Self::Mate(was), Self::Mate(is)) => match (of_mover(was), of_mover(is)) {
                (was @ 1.., is @ 1..) => is < was,
                (was @ ..=-1, is @ ..=-1) => is <= was,
                (_, is) => is.is_positive(),
            },
            (Self::Cp(_), Self::Mate(is)) => of_mover(is).is_positive(),
            (Self::Mate(was), Self::Cp(_)) => of_mover(was) <= 0,
        }
    }

    /// Win probability for White, 0 to 100. `white_to_move` only matters for
    /// `Mate(0)`.
    pub fn white_win_percent(self, white_to_move: bool) -> f64 {
        win_percent_from_cp(self.to_cp(white_to_move))
    }

    /// Win probability for one side with this rating, 0 to 100.
    pub(crate) fn win_percent(
        self,
        for_white: bool,
        white_to_move: bool,
        rating: Option<u32>,
    ) -> f64 {
        let white = win_percent_at_rating(self.to_cp(white_to_move), rating);
        if for_white { white } else { 100.0 - white }
    }
}

/// How steep the curve from centipawns to win probability is, as Lichess measured it for players of
/// [`STRONG`] and more.
const STEEPEST: f64 = 0.003_682_08;
/// The same for players of [`WEAK`] and less, for whom an advantage means less. `docs/spec/scoring.md` says where it
/// comes from.
const FLATTEST: f64 = 0.0027;
const STRONG: f64 = 2300.0;
const WEAK: f64 = 800.0;

/// Logistic curve from centipawns to win probability (0 to 100).
pub fn win_percent_from_cp(cp: f64) -> f64 {
    win_percent(cp, STEEPEST)
}

/// Win probability (0 to 100) of a player with this rating. Without one, it is [`win_percent_from_cp`].
pub fn win_percent_at_rating(cp: f64, rating: Option<u32>) -> f64 {
    let steepness = rating.map_or(STEEPEST, |rating| {
        let share = (f64::from(rating) - WEAK) / (STRONG - WEAK);
        FLATTEST + (STEEPEST - FLATTEST) * share.clamp(0.0, 1.0)
    });
    win_percent(cp, steepness)
}

fn win_percent(cp: f64, steepness: f64) -> f64 {
    let cp = cp.clamp(-1000.0, 1000.0);
    50.0 + 50.0 * (2.0 / (1.0 + (-steepness * cp).exp()) - 1.0)
}

/// Accuracy of a single move (0 to 100) from the win probability the mover
/// had before and after it, both from the mover's point of view.
pub fn move_accuracy(win_before: f64, win_after: f64) -> f64 {
    let loss = (win_before - win_after).max(0.0);
    (103.166_810_071_164_9 * (-0.043_544_153_867_539_51 * loss).exp() - 3.166_924_740_191_411)
        .clamp(0.0, 100.0)
}

/// How a move is labelled in the review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Label {
    /// Gives up material and is still the best or nearly the best move.
    Brilliant,
    /// The only good move.
    Great,
    /// The engine's best move, or another one that gives nothing away.
    Best,
    /// Lost less than [`Thresholds::excellent`].
    Excellent,
    /// Lost less than [`Thresholds::good`].
    Good,
    /// Lost less than [`Thresholds::inaccuracy`].
    Inaccuracy,
    /// Lost less than [`Thresholds::blunder`], or more without losing material or allowing a mate.
    Mistake,
    /// Let a chance go that the other side's mistake had just given.
    Miss,
    /// Lost [`Thresholds::blunder`] or more, with material or a mate.
    Blunder,
}

impl Label {
    /// Every label, best first.
    pub const ALL: [Self; 9] = [
        Self::Brilliant,
        Self::Great,
        Self::Best,
        Self::Excellent,
        Self::Good,
        Self::Inaccuracy,
        Self::Mistake,
        Self::Miss,
        Self::Blunder,
    ];

    /// The name it is stored under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brilliant => "brilliant",
            Self::Great => "great",
            Self::Best => "best",
            Self::Excellent => "excellent",
            Self::Good => "good",
            Self::Inaccuracy => "inaccuracy",
            Self::Mistake => "mistake",
            Self::Miss => "miss",
            Self::Blunder => "blunder",
        }
    }

    /// The label with this name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|label| label.as_str() == name)
    }

    /// PGN's numeric code for the mark of this label (FR-UI-03): 3 is `!!`, 1 is `!`, 6 is `?!`, 2 is `?` and 4 is
    /// `??`. The moves in between have none.
    pub fn glyph(self) -> Option<u8> {
        match self {
            Self::Brilliant => Some(3),
            Self::Great => Some(1),
            Self::Best | Self::Excellent | Self::Good => None,
            Self::Inaccuracy => Some(6),
            Self::Mistake | Self::Miss => Some(2),
            Self::Blunder => Some(4),
        }
    }
}

/// What a review shows for a move (FR-UI-03): how good it was, or that it is known theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A Best, Excellent or Good move of a known opening.
    Book,
    /// Any other move, by its label.
    Judged(Label),
}

impl Kind {
    /// Every kind, in the order in which a review counts them.
    pub const ALL: [Self; 10] = [
        Self::Judged(Label::Brilliant),
        Self::Judged(Label::Great),
        Self::Judged(Label::Best),
        Self::Judged(Label::Excellent),
        Self::Judged(Label::Good),
        Self::Book,
        Self::Judged(Label::Inaccuracy),
        Self::Judged(Label::Mistake),
        Self::Judged(Label::Miss),
        Self::Judged(Label::Blunder),
    ];

    /// The kind of a move with this label. `is_theory` says whether it leads to a position of a known opening.
    ///
    /// Theory has dubious moves too. One that is an Inaccuracy or worse is shown as that, and so is one that is
    /// Brilliant or Great.
    pub fn of(label: Label, is_theory: bool) -> Self {
        match label {
            Label::Best | Label::Excellent | Label::Good if is_theory => Self::Book,
            _ => Self::Judged(label),
        }
    }
}

/// Upper bounds, in win-probability points lost, for each label.
/// A loss below `excellent` is Excellent, below `good` is Good, below
/// `inaccuracy` is an Inaccuracy, below `blunder` is a Mistake, and anything
/// larger is a Blunder.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Thresholds {
    /// Losses below this are Excellent.
    pub excellent: f64,
    /// Losses below this are Good.
    pub good: f64,
    /// Losses below this are an Inaccuracy.
    pub inaccuracy: f64,
    /// Losses below this are a Mistake; this or more is a Blunder.
    pub blunder: f64,
}

impl Thresholds {
    /// The thresholds of this scoring version, as published in `docs/spec/scoring.md`.
    pub const CURRENT: Self = Self {
        excellent: 2.0,
        good: 5.0,
        inaccuracy: 10.0,
        blunder: 20.0,
    };
}

impl Default for Thresholds {
    fn default() -> Self {
        Self::CURRENT
    }
}

/// Label a move from the mover's win-probability loss. `is_best` says that no move is better. [`review`] adds
/// Brilliant, Great and Miss, and says which Blunders are only Mistakes: those need more than the loss.
pub fn label_for(loss: f64, is_best: bool, t: Thresholds) -> Label {
    if is_best {
        Label::Best
    } else if loss < t.excellent {
        Label::Excellent
    } else if loss < t.good {
        Label::Good
    } else if loss < t.inaccuracy {
        Label::Inaccuracy
    } else if loss < t.blunder {
        Label::Mistake
    } else {
        Label::Blunder
    }
}

/// Verdict on one move.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveVerdict {
    /// Mover's win probability before the move.
    pub win_before: f64,
    /// Mover's win probability after the move.
    pub win_after: f64,
    /// The points lost for a player of the mover's rating ([`win_percent_at_rating`]).
    pub loss: f64,
    /// Accuracy of the move, 0 to 100 ([`move_accuracy`]).
    pub accuracy: f64,
    /// The label that `loss` earns under the thresholds used.
    pub label: Label,
}

/// Judge one move. `before` and `after` are White-POV evaluations of the
/// positions before and after the move; `white_moved` says who played it, and
/// `rating` how strong they are. An `after` of `Mate(0)` means the move
/// delivered mate.
pub fn judge_move(
    before: Eval,
    after: Eval,
    white_moved: bool,
    rating: Option<u32>,
    played_best: bool,
    t: Thresholds,
) -> MoveVerdict {
    let win = |rating| {
        [
            before.win_percent(white_moved, white_moved, rating),
            after.win_percent(white_moved, !white_moved, rating),
        ]
    };
    let [win_before, win_after] = win(None);
    let [expected, left] = win(rating);
    let loss = (expected - left).max(0.0);
    MoveVerdict {
        win_before,
        win_after,
        loss,
        accuracy: move_accuracy(win_before, win_after),
        label: label_for(
            loss,
            played_best || before.is_kept_by(after, white_moved),
            t,
        ),
    }
}

/// Accuracy per side for a whole game.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameAccuracy {
    /// White's accuracy, 0 to 100, or `None` if White made no move.
    pub white: Option<f64>,
    /// Black's accuracy, 0 to 100, or `None` if Black made no move.
    pub black: Option<f64>,
}

/// Game accuracy from the White-POV evaluation of every position, starting
/// with the initial position (so `evals.len()` is plies + 1). `white_first`
/// says who moves in the initial position; a final `Mate(0)` means the last
/// move delivered mate.
///
/// Each move's accuracy is weighted by how volatile the game was around it,
/// so a slip in a sharp phase counts more than in a dead-drawn one; the
/// weighted mean is then averaged with the harmonic mean, which punishes
/// single blunders.
pub fn game_accuracy(evals: &[Eval], white_first: bool) -> GameAccuracy {
    if evals.len() < 2 {
        return GameAccuracy {
            white: None,
            black: None,
        };
    }
    let white_to_move = |ply: usize| ply.is_multiple_of(2) == white_first;
    let wins: Vec<f64> = evals
        .iter()
        .enumerate()
        .map(|(ply, e)| e.white_win_percent(white_to_move(ply)))
        .collect();
    let plies = wins.len() - 1;
    let window = (plies / 10).clamp(2, 8);
    let weights: Vec<f64> = (0..plies)
        .map(|i| {
            let start = i
                .saturating_sub(window / 2)
                .min(wins.len().saturating_sub(window));
            let slice = &wins[start..(start + window).min(wins.len())];
            std_dev(slice).clamp(0.5, 12.0)
        })
        .collect();

    let mut sides: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for i in 0..plies {
        let white_moved = white_to_move(i);
        let (before, after) = if white_moved {
            (wins[i], wins[i + 1])
        } else {
            (100.0 - wins[i], 100.0 - wins[i + 1])
        };
        sides[usize::from(!white_moved)].push((move_accuracy(before, after), weights[i]));
    }
    let score = |v: &[(f64, f64)]| -> Option<f64> {
        if v.is_empty() {
            return None;
        }
        let total_w: f64 = v.iter().map(|(_, w)| w).sum();
        let weighted = v.iter().map(|(a, w)| a * w).sum::<f64>() / total_w;
        #[allow(clippy::cast_precision_loss)]
        let n = v.len() as f64;
        let harmonic = n / v.iter().map(|(a, _)| 1.0 / a.max(1.0)).sum::<f64>();
        Some(f64::midpoint(weighted, harmonic))
    };
    GameAccuracy {
        white: score(&sides[0]),
        black: score(&sides[1]),
    }
}

fn std_dev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn even_position_is_fifty_percent() {
        assert!((Eval::Cp(0).white_win_percent(true) - 50.0).abs() < 1e-9);
    }

    // Verifies: FR-REV-03
    #[test]
    fn an_advantage_means_less_at_a_lower_rating() {
        let win = |cp, rating| win_percent_at_rating(cp, Some(rating));
        for (rating, expected) in [(800, 69.21), (1550, 72.26), (2300, 75.11)] {
            assert!((win(300.0, rating) - expected).abs() < 0.01, "{rating}");
            assert!((win(-300.0, rating) - (100.0 - expected)).abs() < 0.01);
        }
        // Outside of what was measured, nothing changes any more.
        assert!((win(300.0, 100) - win(300.0, 800)).abs() < 1e-9);
        assert!((win(300.0, 2900) - win(300.0, 2300)).abs() < 1e-9);
        // Without a rating, the curve is that of the graph.
        let unknown = win_percent_at_rating(300.0, None);
        assert!((unknown - win_percent_from_cp(300.0)).abs() < 1e-9);
    }

    #[test]
    fn mates_rank_by_distance() {
        assert!(Eval::Mate(1).to_cp(true) > Eval::Mate(5).to_cp(true));
        assert!(Eval::Mate(-1).to_cp(true) < Eval::Mate(-5).to_cp(true));
        assert!(Eval::Mate(3).white_win_percent(true) > 97.0);
    }

    #[test]
    fn mates_have_the_published_centipawns() {
        for (moves, cp) in [(1, 2000.0), (5, 1600.0), (10, 1100.0), (11, 1100.0)] {
            assert!((Eval::Mate(moves).to_cp(true) - cp).abs() < 1e-9);
            assert!((Eval::Mate(-moves).to_cp(true) + cp).abs() < 1e-9);
        }
    }

    #[test]
    fn mate_in_zero_means_the_side_to_move_is_mated() {
        // Black to move and mated: White has won.
        assert!(Eval::Mate(0).to_cp(false) > Eval::Mate(1).to_cp(true));
        assert!(
            (Eval::Mate(0).white_win_percent(false) - Eval::Mate(1).white_win_percent(true)).abs()
                < 1e-9
        );
        // White to move and mated: Black has won.
        assert!(Eval::Mate(0).to_cp(true) < Eval::Mate(-1).to_cp(false));
        assert!(Eval::Mate(0).white_win_percent(true) < 3.0);
    }

    #[test]
    fn perfect_move_scores_about_hundred() {
        assert!(move_accuracy(60.0, 60.0) > 99.9);
        assert!(
            move_accuracy(60.0, 70.0) > 99.9,
            "gaining never costs accuracy"
        );
    }

    // Verifies: FR-REV-03
    #[test]
    fn labels_follow_thresholds() {
        let t = Thresholds::CURRENT;
        assert_eq!(label_for(0.0, true, t), Label::Best);
        assert_eq!(label_for(0.0, false, t), Label::Excellent);
        assert_eq!(label_for(1.0, false, t), Label::Excellent);
        assert_eq!(label_for(4.0, false, t), Label::Good);
        assert_eq!(label_for(7.0, false, t), Label::Inaccuracy);
        assert_eq!(label_for(15.0, false, t), Label::Mistake);
        assert_eq!(label_for(20.0, false, t), Label::Blunder);
        assert_eq!(label_for(45.0, false, t), Label::Blunder);
        assert_eq!(label_for(45.0, true, t), Label::Best);
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_loss_at_a_threshold_gets_the_worse_label() {
        let t = Thresholds::CURRENT;
        assert_eq!(label_for(t.excellent, false, t), Label::Good);
        assert_eq!(label_for(t.good, false, t), Label::Inaccuracy);
        assert_eq!(label_for(t.inaccuracy, false, t), Label::Mistake);
        assert_eq!(label_for(t.blunder, false, t), Label::Blunder);
    }

    // Verifies: FR-UI-03
    #[test]
    fn known_theory_is_shown_as_book_unless_the_move_has_a_mark() {
        for label in Label::ALL {
            assert_eq!(Kind::of(label, false), Kind::Judged(label));
            let is_book = Kind::of(label, true) == Kind::Book;
            assert_eq!(is_book, label.glyph().is_none(), "{label:?}");
        }
    }

    // Verifies: FR-UI-03
    #[test]
    fn labels_have_their_names_and_marks() {
        for label in Label::ALL {
            assert_eq!(Label::from_name(label.as_str()), Some(label));
        }
        assert_eq!(Label::from_name("book"), None);
        let marks: Vec<_> = Label::ALL.into_iter().map(Label::glyph).collect();
        assert_eq!(
            marks,
            [
                Some(3),
                Some(1),
                None,
                None,
                None,
                Some(6),
                Some(2),
                Some(2),
                Some(4)
            ]
        );
    }

    // Verifies: FR-REV-03
    #[test]
    fn only_a_move_that_gives_nothing_away_is_best() {
        use Eval::{Cp, Mate};
        // For White. Black's scores are the same with the other sign.
        for (before, after, is_best) in [
            (Cp(30), Cp(30), true),
            (Cp(30), Cp(29), false),
            (Cp(900), Cp(870), false),
            // A mate is kept if it comes a move nearer, by the side that mates, or no nearer, by the other one.
            (Mate(5), Mate(4), true),
            (Mate(5), Mate(5), false),
            (Mate(2), Mate(8), false),
            (Mate(5), Cp(2000), false),
            (Cp(2000), Mate(9), true),
            (Mate(-3), Mate(-3), true),
            (Mate(-3), Mate(-2), false),
            (Mate(-3), Cp(-2000), true),
            (Mate(-3), Mate(4), true),
            (Mate(1), Mate(0), true),
        ] {
            let other = |score| match score {
                Cp(cp) => Cp(-cp),
                Mate(moves) => Mate(-moves),
            };
            for (before, after, is_white) in
                [(before, after, true), (other(before), other(after), false)]
            {
                let v = judge_move(before, after, is_white, None, false, Thresholds::CURRENT);
                let case = format!("{before:?} {after:?} {v:?}");
                assert_eq!(v.label == Label::Best, is_best, "{case}");
            }
        }
    }

    #[test]
    fn hanging_a_queen_is_a_blunder_for_black_too() {
        let v = judge_move(
            Eval::Cp(0),
            Eval::Cp(900),
            false,
            None,
            false,
            Thresholds::CURRENT,
        );
        assert_eq!(v.label, Label::Blunder);
        assert!(v.accuracy < 20.0);
    }

    #[test]
    fn delivering_mate_is_the_best_move() {
        // White mates in one and does it: Black is to move and mated.
        let v = judge_move(
            Eval::Mate(1),
            Eval::Mate(0),
            true,
            None,
            false,
            Thresholds::CURRENT,
        );
        assert_eq!(v.label, Label::Best, "{v:?}");
        // Black mates in one and does it: White is to move and mated.
        let v = judge_move(
            Eval::Mate(-1),
            Eval::Mate(0),
            false,
            None,
            false,
            Thresholds::CURRENT,
        );
        assert_eq!(v.label, Label::Best, "{v:?}");
    }

    #[test]
    fn mating_move_ends_a_game_without_penalty() {
        // Fool's mate: 1. f3 e5 2. g4 Qh4#, with White to move and mated at the end.
        let evals = [
            Eval::Cp(20),
            Eval::Cp(-60),
            Eval::Cp(-60),
            Eval::Mate(-1),
            Eval::Mate(0),
        ];
        let acc = game_accuracy(&evals, true);
        assert!(acc.black.unwrap() > 99.0, "{acc:?}");
        assert!(acc.white.unwrap() < 50.0, "{acc:?}");
    }

    #[test]
    fn flawless_game_is_near_hundred() {
        let evals = vec![Eval::Cp(20); 41];
        let acc = game_accuracy(&evals, true);
        assert!(acc.white.unwrap() > 99.0 && acc.black.unwrap() > 99.0);
    }

    /// The expected numbers come from a separate program that follows `docs/spec/scoring.md`.
    // Verifies: FR-REV-04
    #[test]
    fn game_accuracy_matches_the_published_formula() {
        let check = |evals: &[i32], white: f64, black: f64| {
            let evals: Vec<Eval> = evals.iter().copied().map(Eval::Cp).collect();
            let accuracy = game_accuracy(&evals, true);
            assert!(
                (accuracy.white.unwrap() - white).abs() < 1e-3,
                "{accuracy:?}"
            );
            assert!(
                (accuracy.black.unwrap() - black).abs() < 1e-3,
                "{accuracy:?}"
            );
        };
        check(&[20, -80, 50, -300, -40, -600], 28.7236, 44.3600);
        // Long enough for windows of 5, 8 and again 8 positions.
        for (positions, white, black) in [
            (51, 80.4778, 78.7761),
            (81, 75.1476, 74.3775),
            (121, 73.1616, 72.2676),
        ] {
            let evals: Vec<i32> = (0..positions).map(|i| i * i * 37 % 401 - 200).collect();
            check(&evals, white, black);
        }
    }

    #[test]
    fn a_side_without_a_move_has_no_accuracy() {
        let none = GameAccuracy {
            white: None,
            black: None,
        };
        assert_eq!(game_accuracy(&[], true), none);
        assert_eq!(game_accuracy(&[Eval::Cp(20)], true), none);
        let one_move = game_accuracy(&[Eval::Cp(20), Eval::Cp(20)], false);
        assert_eq!(one_move.white, None);
        assert!(one_move.black.is_some());
    }

    proptest! {
        #[test]
        fn win_percent_is_monotonic_and_bounded(a in -5000i32..5000, b in -5000i32..5000) {
            let (wa, wb) = (Eval::Cp(a).white_win_percent(true), Eval::Cp(b).white_win_percent(true));
            prop_assert!((0.0..=100.0).contains(&wa));
            if a < b { prop_assert!(wa <= wb); }
        }

        #[test]
        fn delivered_mate_outranks_every_other_eval(n in any::<i32>(), cp in any::<i32>()) {
            // A mate on the board ranks with or above any mate in N...
            prop_assert!(Eval::Mate(0).to_cp(false) >= Eval::Mate(n).to_cp(true));
            prop_assert!(Eval::Mate(0).to_cp(true) <= Eval::Mate(n).to_cp(false));
            // ...and no score gives a higher win probability.
            let (won, lost) = (Eval::Mate(0).white_win_percent(false), Eval::Mate(0).white_win_percent(true));
            for white_to_move in [true, false] {
                for other in [Eval::Mate(n), Eval::Cp(cp)] {
                    let w = other.white_win_percent(white_to_move);
                    prop_assert!((0.0..=100.0).contains(&w));
                    prop_assert!(lost <= w && w <= won);
                }
            }
        }

        #[test]
        fn delivering_mate_is_never_penalised(
            before in prop_oneof![any::<i32>().prop_map(Eval::Cp), any::<i32>().prop_map(Eval::Mate)],
            white_moved in any::<bool>(),
        ) {
            let v = judge_move(before, Eval::Mate(0), white_moved, None, false, Thresholds::CURRENT);
            prop_assert_eq!(v.label, Label::Best);
            prop_assert!(v.accuracy > 99.9);
        }

        #[test]
        fn accuracies_stay_in_range(evals in proptest::collection::vec(-3000i32..3000, 2..120)) {
            let evals: Vec<Eval> = evals.into_iter().map(Eval::Cp).collect();
            let acc = game_accuracy(&evals, true);
            for v in [acc.white, acc.black].into_iter().flatten() {
                prop_assert!((0.0..=100.0).contains(&v));
            }
        }
    }
}
