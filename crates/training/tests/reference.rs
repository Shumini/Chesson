//! The puzzle rating against `skillratings`, another implementation of Glicko-2. It runs next to ours, so that the
//! two are compared on any sequence of attempts and not only on a few recorded ones.

#![allow(clippy::unwrap_used)]

use chesson_training::rating::{Attempt, Rating};
use proptest::{collection::vec, prelude::*};
use skillratings::{
    Outcomes,
    glicko2::{Glicko2Config, Glicko2Rating, glicko2_rating_period},
};

/// What NFR-FUNC-06 allows.
const TOLERANCE: f64 = 0.000_001;

/// A puzzle's rating and deviation, and whether it was solved.
type Played = (f64, f64, bool);

/// Rates the periods with both implementations, each going on from its own results, so that differences add up.
/// Returns our last rating, or the first period after which the two differ.
fn rate_with_both(
    (points, deviation, volatility): (f64, f64, f64),
    periods: &[Vec<Played>],
) -> Result<Rating, String> {
    let config = Glicko2Config {
        tau: 0.5,
        convergence_tolerance: 1e-12,
    };
    let mut ours = Rating::new(points, deviation, volatility).unwrap();
    let mut theirs = Glicko2Rating {
        rating: points,
        deviation,
        volatility,
    };
    for (number, period) in periods.iter().enumerate() {
        let attempts: Vec<Attempt> = period
            .iter()
            .map(|&(points, deviation, solved)| Attempt::new(points, deviation, solved).unwrap())
            .collect();
        ours = ours.after(&attempts);

        let results: Vec<(Glicko2Rating, Outcomes)> = period
            .iter()
            .map(|&(rating, deviation, solved)| {
                let puzzle = Glicko2Rating {
                    rating,
                    deviation,
                    volatility: 0.06,
                };
                let outcome = if solved {
                    Outcomes::WIN
                } else {
                    Outcomes::LOSS
                };
                (puzzle, outcome)
            })
            .collect();
        theirs = glicko2_rating_period(&theirs, &results, &config);

        let same = [
            (ours.points(), theirs.rating),
            (ours.deviation(), theirs.deviation),
            (ours.volatility(), theirs.volatility),
        ]
        .iter()
        .all(|(ours, theirs)| (ours - theirs).abs() < TOLERANCE);
        if !same {
            return Err(format!("after period {number}: {ours:?} is not {theirs:?}"));
        }
    }
    Ok(ours)
}

/// Puzzles as in the app: near the player's rating, with the deviations Lichess gives them.
fn usual() -> impl Strategy<Value = Played> {
    (1350.0..1650.0, 45.0..110.0, any::<bool>())
}

/// Puzzles of any strength, as in a small theme.
fn unusual() -> impl Strategy<Value = Played> {
    (300.0..3300.0, 30.0..500.0, any::<bool>())
}

// Verifies: NFR-FUNC-06, FR-TAC-02
#[test]
fn the_example_in_the_paper_gives_the_papers_result() {
    let period = vec![
        (1400.0, 30.0, true),
        (1550.0, 100.0, false),
        (1700.0, 300.0, false),
    ];
    let after = rate_with_both((1500.0, 200.0, 0.06), &[period]).unwrap();
    // The paper calculates with rounded numbers and prints 1464.06, 151.52 and 0.05999.
    assert!((after.points() - 1464.06).abs() < 0.02);
    assert!((after.deviation() - 151.52).abs() < 0.01);
    assert!((after.volatility() - 0.05999).abs() < 0.00001);
}

proptest! {
    // Verifies: NFR-FUNC-06, FR-TAC-02
    #[test]
    fn a_new_player_solving_one_puzzle_after_the_other(attempts in vec(usual(), 1..400)) {
        let periods: Vec<Vec<Played>> = attempts.into_iter().map(|attempt| vec![attempt]).collect();
        rate_with_both((1500.0, 350.0, 0.06), &periods).map_err(TestCaseError::fail)?;
    }

    // Verifies: NFR-FUNC-06, FR-TAC-02
    #[test]
    fn any_player_and_any_periods(
        player in (400.0..3200.0, 40.0..500.0, 0.02..0.12),
        // Not without attempts: there `skillratings` stops the deviation at 350, which the paper does not.
        periods in vec(vec(unusual(), 1..6), 1..100),
    ) {
        rate_with_both(player, &periods).map_err(TestCaseError::fail)?;
    }
}
