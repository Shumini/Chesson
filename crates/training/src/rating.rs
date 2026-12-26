//! The puzzle rating: Glicko-2, as Mark Glickman describes it in
//! [Example of the Glicko-2 system](http://www.glicko.net/glicko/glicko2.pdf).
//!
//! An attempt at a puzzle counts as a game against it: solving it is a win, failing it is a loss. The puzzle's own
//! rating and deviation come from Lichess and never change here.
//!
//! The paper updates a rating once per *rating period*, from all games of that period. [`Rating::after`] is that
//! update. To show a new rating after every puzzle, call it with one attempt at a time.

use std::f64::consts::PI;

use thiserror::Error;

/// Points per unit of the scale that the paper calculates in.
const SCALE: f64 = 173.7178;

/// The rating at the middle of that scale.
const CENTRE: f64 = 1500.0;

/// The paper's system constant τ: how fast the volatility may change. It suggests 0.3 to 1.2, and uses 0.5 itself.
const TAU: f64 = 0.5;

/// How exactly the volatility is found, the paper's ε. The paper suggests 0.000001, but over a few hundred attempts two
/// implementations that stop there drift apart by more than NFR-FUNC-06 allows.
const TOLERANCE: f64 = 1e-12;

/// The largest rating and deviation accepted. Real ones stay far below. Beyond about 60,000 points between a player
/// and a puzzle, the paper's formulas leave the range of `f64`.
const LIMIT: f64 = 10_000.0;

/// A rating, deviation or volatility that no player or puzzle can have.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum RatingError {
    /// The rating is not a number between -10,000 and 10,000.
    #[error("{0} is not a rating")]
    Rating(f64),
    /// The deviation is not above 0 and at most 10,000.
    #[error("{0} is not a rating deviation")]
    Deviation(f64),
    /// The volatility is not above 0 and at most 1.
    #[error("{0} is not a rating volatility")]
    Volatility(f64),
}

/// How strong a player is at puzzles, and how sure that is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    points: f64,
    deviation: f64,
    volatility: f64,
}

impl Default for Rating {
    /// Where every player starts: 1500, with a deviation of 350 and a volatility of 0.06 (assumption A-8).
    fn default() -> Self {
        Self {
            points: CENTRE,
            deviation: 350.0,
            volatility: 0.06,
        }
    }
}

/// How strong a new player says they are, by their rating at Chess.com, Lichess or a club (FR-APP-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// About 800 to 1200.
    Below1200,
    /// About 1200 to 1600.
    Below1600,
    /// About 1600 to 2000.
    Below2000,
    /// 2000 and more.
    From2000,
}

impl Strength {
    /// The puzzle rating to start with: the middle of the band. That is only a guess, so [`Rating::starting_at`] keeps
    /// the deviation of a player that nothing is known about, and the first puzzles move it fast.
    pub fn points(self) -> f64 {
        match self {
            Self::Below1200 => 1000.0,
            Self::Below1600 => 1400.0,
            Self::Below2000 => 1800.0,
            Self::From2000 => 2200.0,
        }
    }
}

impl Rating {
    /// A new player's rating with these points instead of the usual 1500.
    ///
    /// # Errors
    /// Returns an error if no player can have so many.
    pub fn starting_at(points: f64) -> Result<Self, RatingError> {
        let Self {
            deviation,
            volatility,
            ..
        } = Self::default();
        Self::new(points, deviation, volatility)
    }
}

/// One finished attempt at a puzzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attempt {
    rating: f64,
    deviation: f64,
    solved: bool,
}

impl Attempt {
    /// An attempt at a puzzle with this rating and deviation.
    ///
    /// # Errors
    /// Returns an error if no puzzle can have that rating or deviation.
    pub fn new(
        puzzle_rating: f64,
        puzzle_deviation: f64,
        solved: bool,
    ) -> Result<Self, RatingError> {
        check(puzzle_rating, puzzle_deviation)?;
        Ok(Self {
            rating: puzzle_rating,
            deviation: puzzle_deviation,
            solved,
        })
    }
}

impl Rating {
    /// A rating that was stored earlier.
    ///
    /// # Errors
    /// Returns an error if no player can have that rating, deviation or volatility.
    pub fn new(points: f64, deviation: f64, volatility: f64) -> Result<Self, RatingError> {
        check(points, deviation)?;
        if !(volatility > 0.0 && volatility <= 1.0) {
            return Err(RatingError::Volatility(volatility));
        }
        Ok(Self {
            points,
            deviation,
            volatility,
        })
    }

    /// The rating itself, such as 1500.
    pub fn points(&self) -> f64 {
        self.points
    }

    /// The rating deviation, in points. The real strength is within two deviations of the rating 95% of the time.
    pub fn deviation(&self) -> f64 {
        self.deviation
    }

    /// The volatility: how much the player's strength is expected to vary.
    pub fn volatility(&self) -> f64 {
        self.volatility
    }

    /// The rating after a rating period with these attempts. Their order makes no difference.
    ///
    /// A period without attempts leaves the rating as it is and makes it less certain.
    #[must_use]
    pub fn after(self, attempts: &[Attempt]) -> Self {
        // The names of the paper: µ, φ and σ are the player's, µj and φj the opponent's.
        // Step 2: to the scale of the paper.
        let mu = (self.points - CENTRE) / SCALE;
        let phi = self.deviation / SCALE;

        // Steps 3 and 4. `information` is 1/v, and `surprise` the sum that step 4 and step 7 share.
        let mut information = 0.0;
        let mut surprise = 0.0;
        for attempt in attempts {
            let g = g(attempt.deviation / SCALE);
            let advantage = g * (mu - (attempt.rating - CENTRE) / SCALE);
            let to_solve = logistic(advantage);
            // Not `1.0 - to_solve`, which rounds to 0 when the player is far stronger than the puzzle.
            let to_fail = logistic(-advantage);
            information += g * g * to_solve * to_fail;
            surprise += if attempt.solved {
                g * to_fail
            } else {
                -g * to_solve
            };
        }

        // Step 5. A period without attempts skips it.
        let sigma = if attempts.is_empty() {
            self.volatility
        } else {
            let v = information.recip();
            new_volatility(self.volatility, phi, v, v * surprise)
        };

        // Steps 6 and 7. Without attempts, `information` is 0 and only step 6 has an effect.
        let phi_squared = ((phi * phi + sigma * sigma).recip() + information).recip();
        let mu = mu + phi_squared * surprise;

        // Step 8: back to points.
        Self {
            points: mu * SCALE + CENTRE,
            deviation: phi_squared.sqrt() * SCALE,
            volatility: sigma,
        }
    }
}

/// Refuses a rating or deviation that is out of range or not a number.
fn check(rating: f64, deviation: f64) -> Result<(), RatingError> {
    if !(-LIMIT..=LIMIT).contains(&rating) {
        return Err(RatingError::Rating(rating));
    }
    if !(deviation > 0.0 && deviation <= LIMIT) {
        return Err(RatingError::Deviation(deviation));
    }
    Ok(())
}

/// The paper's g(φ): how much a result counts, which is less the less certain the opponent's rating is.
fn g(phi: f64) -> f64 {
    (1.0 + 3.0 * phi * phi / (PI * PI)).sqrt().recip()
}

fn logistic(x: f64) -> f64 {
    (1.0 + (-x).exp()).recip()
}

/// Step 5 of the paper: the volatility σ′ that explains the results best. It is the root of `f`, found with the
/// Illinois variant of regula falsi.
fn new_volatility(sigma: f64, phi: f64, v: f64, delta: f64) -> f64 {
    let start = (sigma * sigma).ln();
    let spread = phi * phi + v;
    let excess = delta * delta - spread;
    let f = |x: f64| {
        let e = x.exp();
        e * (excess - e) / (2.0 * (spread + e).powi(2)) - (x - start) / (TAU * TAU)
    };

    // The root lies between `near` and `far`. Where the paper goes down in steps of τ until `f` is not negative, one
    // step is enough: there the first part of `f` is above -1/2 and the second is 1/τ, which is 2.
    let mut near = start;
    let mut far = if excess > 0.0 {
        excess.ln()
    } else {
        start - TAU
    };
    let mut f_near = f(near);
    let mut f_far = f(far);
    while (far - near).abs() > TOLERANCE {
        let next = near + (near - far) * f_near / (f_far - f_near);
        let f_next = f(next);
        if f_next * f_far <= 0.0 {
            near = far;
            f_near = f_far;
        } else {
            f_near /= 2.0;
        }
        far = next;
        f_far = f_next;
    }
    (near / 2.0).exp()
}

#[cfg(test)]
mod tests {
    use proptest::{collection::vec, prelude::*};

    use super::*;

    // Verifies: FR-APP-02
    #[test]
    fn a_new_player_starts_in_the_middle_of_their_band() {
        let bands = [
            (Strength::Below1200, 1000.0),
            (Strength::Below1600, 1400.0),
            (Strength::Below2000, 1800.0),
            (Strength::From2000, 2200.0),
        ];
        for (strength, points) in bands {
            let rating = Rating::starting_at(strength.points()).unwrap();
            assert!(close(rating.points(), points));
            // As unsure as without the answer.
            assert!(close(rating.deviation(), Rating::default().deviation()));
        }
        assert_eq!(Rating::starting_at(1500.0), Ok(Rating::default()));
        assert!(Rating::starting_at(20_000.0).is_err());
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// Any player the app can meet, and far beyond.
    fn players() -> impl Strategy<Value = Rating> {
        (0.0..4000.0, 20.0..500.0, 0.01..0.15).prop_map(|(rating, deviation, volatility)| {
            Rating::new(rating, deviation, volatility).unwrap()
        })
    }

    fn attempts() -> impl Strategy<Value = Attempt> {
        (0.0..4000.0, 20.0..500.0, any::<bool>()).prop_map(|(rating, deviation, solved)| {
            Attempt::new(rating, deviation, solved).unwrap()
        })
    }

    // Verifies: FR-TAC-02
    #[test]
    fn a_new_player_starts_as_assumption_a_8_says() {
        let new = Rating::default();
        assert_eq!(new, Rating::new(1500.0, 350.0, 0.06).unwrap());
        assert_eq!(
            [new.points(), new.deviation(), new.volatility()],
            [1500.0, 350.0, 0.06]
        );
    }

    #[test]
    fn values_that_no_rating_can_have_are_refused() {
        for rating in [f64::NAN, f64::INFINITY, 10_000.1, -10_000.1] {
            assert!(matches!(
                Rating::new(rating, 350.0, 0.06),
                Err(RatingError::Rating(_))
            ));
            assert!(matches!(
                Attempt::new(rating, 80.0, true),
                Err(RatingError::Rating(_))
            ));
        }
        for deviation in [f64::NAN, 0.0, -1.0, 10_000.1] {
            assert!(matches!(
                Rating::new(1500.0, deviation, 0.06),
                Err(RatingError::Deviation(_))
            ));
            assert!(matches!(
                Attempt::new(1500.0, deviation, true),
                Err(RatingError::Deviation(_))
            ));
        }
        for volatility in [f64::NAN, 0.0, -0.06, 1.1] {
            assert!(matches!(
                Rating::new(1500.0, 350.0, volatility),
                Err(RatingError::Volatility(_))
            ));
        }
    }

    #[test]
    fn the_largest_values_accepted_still_give_a_rating() {
        for solved in [true, false] {
            let player = Rating::new(-LIMIT, LIMIT, 1.0).unwrap();
            let after = player.after(&[Attempt::new(LIMIT, LIMIT, solved).unwrap()]);
            assert!(after.points.is_finite() && after.deviation > 0.0 && after.volatility > 0.0);
        }
    }

    proptest! {
        // Verifies: FR-TAC-02
        #[test]
        fn solving_raises_the_rating_and_failing_lowers_it(player in players(), attempt in attempts()) {
            let solved = player.after(&[Attempt { solved: true, ..attempt }]);
            let failed = player.after(&[Attempt { solved: false, ..attempt }]);
            prop_assert!(solved.points > player.points);
            prop_assert!(failed.points < player.points);
        }

        #[test]
        fn a_harder_puzzle_gains_more_and_costs_less(
            player in players(),
            // Further from the player's rating the change levels off, and rounding can tip it.
            gap in -1000.0..1000.0,
            harder_by in 50.0..400.0,
            deviation in 45.0..200.0,
        ) {
            let against = |rating, solved| {
                player.after(&[Attempt::new(rating, deviation, solved).unwrap()]).points
            };
            let easy = player.points + gap;
            prop_assert!(against(easy + harder_by, true) > against(easy, true));
            prop_assert!(against(easy + harder_by, false) > against(easy, false));
        }

        #[test]
        fn every_result_is_a_rating_that_can_be_stored(
            player in players(),
            periods in vec(vec(attempts(), 0..5), 1..50),
        ) {
            let after = periods.iter().fold(player, |player, period| player.after(period));
            prop_assert_eq!(Rating::new(after.points, after.deviation, after.volatility), Ok(after));
        }

        #[test]
        fn the_order_within_a_period_makes_no_difference(
            player in players(),
            period in vec(attempts(), 2..8),
        ) {
            let there = player.after(&period);
            let back = player.after(&period.iter().rev().copied().collect::<Vec<_>>());
            prop_assert!(close(there.points, back.points));
            prop_assert!(close(there.deviation, back.deviation));
            prop_assert!(close(there.volatility, back.volatility));
        }

        #[test]
        fn a_period_without_attempts_only_makes_the_rating_less_certain(player in players()) {
            let after = player.after(&[]);
            prop_assert!(close(after.points, player.points));
            // Step 6 of the paper, in points.
            prop_assert!(close(after.deviation, player.deviation.hypot(player.volatility * SCALE)));
            prop_assert!(close(after.volatility, player.volatility));
        }

        #[test]
        fn the_same_results_mirrored_give_the_mirrored_rating(
            player in players(),
            period in vec(attempts(), 1..5),
        ) {
            let mirror = |rating: f64| 2.0 * CENTRE - rating;
            let mirrored: Vec<Attempt> = period
                .iter()
                .map(|a| Attempt { rating: mirror(a.rating), solved: !a.solved, ..*a })
                .collect();
            let after = player.after(&period);
            let other = Rating { points: mirror(player.points), ..player }.after(&mirrored);
            prop_assert!(close(after.points, mirror(other.points)));
            prop_assert!(close(after.deviation, other.deviation));
        }
    }
}
