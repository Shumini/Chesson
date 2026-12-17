//! Scoring model for game review, version [`SCORING_VERSION`].
//!
//! The model follows the openly documented approach used by Lichess:
//! centipawns become a win probability through a logistic curve, each move
//! is scored by how much win probability it gave away, and a game's accuracy
//! blends a volatility-weighted mean with a harmonic mean. Label thresholds
//! are our own and are measured in win-probability points, so a label means
//! the same thing in quiet and sharp positions. See `docs/spec/scoring.md`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use serde::Serialize;

/// Bumped whenever any formula or threshold changes, and stored with every review.
pub const SCORING_VERSION: u32 = 1;

/// An engine score from White's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Eval {
    /// Centipawns, positive is good for White.
    Cp(i32),
    /// Mate in N moves; positive means White mates, negative means Black mates.
    /// `Mate(0)` is a finished checkmate and is avoided: use `Cp` extremes instead.
    Mate(i32),
}

impl Eval {
    /// Convert to centipawns, mapping mates to large but finite values so
    /// shorter mates rank above longer ones.
    pub fn to_cp(self) -> f64 {
        match self {
            Self::Cp(cp) => f64::from(cp),
            Self::Mate(n) => {
                let distance = f64::from(n.unsigned_abs().min(10));
                (21.0 - distance) * 100.0 * f64::from(n.signum())
            }
        }
    }

    /// Win probability for White, 0 to 100.
    pub fn white_win_percent(self) -> f64 {
        win_percent_from_cp(self.to_cp())
    }
}

/// Logistic curve from centipawns to win probability (0 to 100).
pub fn win_percent_from_cp(cp: f64) -> f64 {
    let cp = cp.clamp(-1000.0, 1000.0);
    50.0 + 50.0 * (2.0 / (1.0 + (-0.003_682_08 * cp).exp()) - 1.0)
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
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

/// Upper bounds, in win-probability points lost, for each label.
/// A loss below `excellent` is Excellent, below `good` is Good, below
/// `inaccuracy` is an Inaccuracy, below `blunder` is a Mistake, and anything
/// larger is a Blunder.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Thresholds {
    pub excellent: f64,
    pub good: f64,
    pub inaccuracy: f64,
    pub blunder: f64,
}

impl Thresholds {
    pub const V1: Self = Self {
        excellent: 2.0,
        good: 5.0,
        inaccuracy: 10.0,
        blunder: 30.0,
    };
}

impl Default for Thresholds {
    fn default() -> Self {
        Self::V1
    }
}

/// Label a move from the mover's win-probability loss.
pub fn label_for(loss: f64, played_best: bool, t: Thresholds) -> Label {
    if played_best || loss < 0.5 {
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
    pub accuracy: f64,
    pub label: Label,
}

/// Judge one move. `before` and `after` are White-POV evaluations of the
/// positions before and after the move; `white_moved` says who played it.
pub fn judge_move(
    before: Eval,
    after: Eval,
    white_moved: bool,
    played_best: bool,
    t: Thresholds,
) -> MoveVerdict {
    let flip = |w: f64| if white_moved { w } else { 100.0 - w };
    let win_before = flip(before.white_win_percent());
    let win_after = flip(after.white_win_percent());
    let loss = (win_before - win_after).max(0.0);
    MoveVerdict {
        win_before,
        win_after,
        accuracy: move_accuracy(win_before, win_after),
        label: label_for(loss, played_best, t),
    }
}

/// Accuracy per side for a whole game.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameAccuracy {
    pub white: Option<f64>,
    pub black: Option<f64>,
}

/// Game accuracy from the White-POV evaluation of every position, starting
/// with the initial position (so `evals.len()` is plies + 1). White moves first.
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
    let wins: Vec<f64> = evals.iter().map(|e| e.white_win_percent()).collect();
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
        let white_moved = (i % 2 == 0) == white_first;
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
        assert!((Eval::Cp(0).white_win_percent() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn mates_rank_by_distance() {
        assert!(Eval::Mate(1).to_cp() > Eval::Mate(5).to_cp());
        assert!(Eval::Mate(-1).to_cp() < Eval::Mate(-5).to_cp());
        assert!(Eval::Mate(3).white_win_percent() > 97.0);
    }

    #[test]
    fn perfect_move_scores_about_hundred() {
        assert!(move_accuracy(60.0, 60.0) > 99.9);
        assert!(
            move_accuracy(60.0, 70.0) > 99.9,
            "gaining never costs accuracy"
        );
    }

    #[test]
    fn labels_follow_thresholds() {
        let t = Thresholds::V1;
        assert_eq!(label_for(0.0, false, t), Label::Best);
        assert_eq!(label_for(1.0, false, t), Label::Excellent);
        assert_eq!(label_for(4.0, false, t), Label::Good);
        assert_eq!(label_for(7.0, false, t), Label::Inaccuracy);
        assert_eq!(label_for(15.0, false, t), Label::Mistake);
        assert_eq!(label_for(25.0, false, t), Label::Mistake);
        assert_eq!(label_for(45.0, false, t), Label::Blunder);
        assert_eq!(label_for(45.0, true, t), Label::Best);
    }

    #[test]
    fn hanging_a_queen_is_a_blunder_for_black_too() {
        let v = judge_move(Eval::Cp(0), Eval::Cp(900), false, false, Thresholds::V1);
        assert_eq!(v.label, Label::Blunder);
        assert!(v.accuracy < 20.0);
    }

    #[test]
    fn flawless_game_is_near_hundred() {
        let evals = vec![Eval::Cp(20); 41];
        let acc = game_accuracy(&evals, true);
        assert!(acc.white.unwrap() > 99.0 && acc.black.unwrap() > 99.0);
    }

    proptest! {
        #[test]
        fn win_percent_is_monotonic_and_bounded(a in -5000i32..5000, b in -5000i32..5000) {
            let (wa, wb) = (Eval::Cp(a).white_win_percent(), Eval::Cp(b).white_win_percent());
            prop_assert!((0.0..=100.0).contains(&wa));
            if a < b { prop_assert!(wa <= wb); }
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
