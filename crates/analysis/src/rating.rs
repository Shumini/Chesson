//! From accuracy to an estimated rating (FR-REV-04). `docs/spec/scoring.md` says where the numbers come from.

/// The accuracy at which the line reaches a rating of zero.
const ZERO_AT: f64 = 64.0;
/// How many rating points one point of accuracy is worth.
const PER_POINT: f64 = 100.0;
/// A side that made fewer moves gets no rating.
const FEWEST_MOVES: usize = 10;
const LOWEST: f64 = 100.0;
const HIGHEST: f64 = 3000.0;
/// One game says too little for anything finer.
const STEP: f64 = 50.0;

/// The rating at which players usually reach this accuracy (0 to 100), in steps of 50 from 100 to 3000. `None` if the
/// side made fewer than ten moves.
pub fn estimated_rating(accuracy: f64, moves: usize) -> Option<u32> {
    if moves < FEWEST_MOVES {
        return None;
    }
    let rating = ((accuracy - ZERO_AT) * PER_POINT).clamp(LOWEST, HIGHEST);
    // Between 100 and 3000, so nothing is cut off.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rating = ((rating / STEP).round() * STEP) as u32;
    Some(rating)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    // Verifies: FR-REV-04
    #[test]
    fn worked_examples_of_the_scoring_spec() {
        for (accuracy, moves, rating) in [
            (74.0, 40, Some(1000)),
            (80.6, 40, Some(1650)),
            (84.0, 25, Some(2000)),
            (97.3, 30, Some(3000)),
            (58.0, 30, Some(100)),
            (92.0, 9, None),
        ] {
            assert_eq!(estimated_rating(accuracy, moves), rating, "{accuracy}");
        }
    }

    proptest! {
        #[test]
        fn better_play_never_lowers_the_rating(a in 0.0..=100.0, b in 0.0..=100.0) {
            let (low, high) = if a < b { (a, b) } else { (b, a) };
            let (low, high) = (estimated_rating(low, 30).unwrap(), estimated_rating(high, 30).unwrap());
            prop_assert!(low <= high && low >= 100 && high <= 3000);
        }
    }
}
