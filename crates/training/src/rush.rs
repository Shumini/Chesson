//! Puzzle rush: as many puzzles as possible in one run, each harder than the one before.
//!
//! A run ends when the time is up or with the third miss. This crate has no clock: whoever calls says how much time has
//! passed since the player's first move.

use std::time::Duration;

/// How many misses end a run.
pub const MISSES: u32 = 3;

/// The rating of the first puzzle.
pub const FIRST_RATING: u32 = 600;
/// By how much the rating rises with each puzzle.
const STEP: f64 = 40.0;
/// From here on it rises no more: the packs have few puzzles above.
const HARDEST: f64 = 2800.0;

/// How long a run may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Three minutes.
    ThreeMinutes,
    /// Five minutes.
    FiveMinutes,
    /// As long as the player likes.
    Survival,
}

impl Kind {
    /// All of them, the shortest first.
    pub const ALL: [Self; 3] = [Self::ThreeMinutes, Self::FiveMinutes, Self::Survival];

    /// Its name in the library.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ThreeMinutes => "three_minutes",
            Self::FiveMinutes => "five_minutes",
            Self::Survival => "survival",
        }
    }

    /// The kind with this name in the library.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// How much time there is. `None` for no limit.
    pub fn limit(self) -> Option<Duration> {
        match self {
            Self::ThreeMinutes => Some(Duration::from_mins(3)),
            Self::FiveMinutes => Some(Duration::from_mins(5)),
            Self::Survival => None,
        }
    }
}

/// Why a run is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The time is up.
    TimeUp,
    /// That was one miss too many.
    Missed,
    /// The player didn't want to go on.
    Stopped,
}

/// A run, as far as it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    kind: Kind,
    solved: u32,
    missed: u32,
    end: Option<End>,
}

impl Run {
    /// A run that begins.
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            solved: 0,
            missed: 0,
            end: None,
        }
    }

    /// How long it may take.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// How many puzzles were solved, which is the score.
    pub fn solved(&self) -> u32 {
        self.solved
    }

    /// How many were missed.
    pub fn missed(&self) -> u32 {
        self.missed
    }

    /// Why it is over. `None` while it goes on.
    pub fn end(&self) -> Option<End> {
        self.end
    }

    /// The rating that the puzzle on the board should have. It is the same for every player, so that a score says the same
    /// about each of them.
    pub fn rating(&self) -> f64 {
        (f64::from(FIRST_RATING) + STEP * f64::from(self.solved + self.missed)).min(HARDEST)
    }

    /// How much time is left after so much of it. `None` without a limit.
    pub fn left(&self, passed: Duration) -> Option<Duration> {
        Some(self.kind.limit()?.saturating_sub(passed))
    }

    /// Ends the run if its time is up.
    pub fn look_at_clock(&mut self, passed: Duration) {
        if self.left(passed) == Some(Duration::ZERO) {
            self.end.get_or_insert(End::TimeUp);
        }
    }

    /// Counts a puzzle that the player has solved or missed. Nothing counts any more once the run is over.
    pub fn count(&mut self, solved: bool) {
        if self.end.is_some() {
            return;
        }
        if solved {
            self.solved += 1;
            return;
        }
        self.missed += 1;
        if self.missed == MISSES {
            self.end = Some(End::Missed);
        }
    }

    /// Ends the run because the player wants that.
    pub fn stop(&mut self) {
        self.end.get_or_insert(End::Stopped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    // Verifies: FR-TAC-07
    #[test]
    fn the_third_miss_ends_a_run() {
        for kind in Kind::ALL {
            let mut run = Run::new(kind);
            assert_eq!(run.kind(), kind);
            for (solved, score, misses) in [
                (true, 1, 0),
                (false, 1, 1),
                (true, 2, 1),
                (false, 2, 2),
                (true, 3, 2),
            ] {
                run.count(solved);
                assert_eq!((run.solved(), run.missed()), (score, misses));
                assert_eq!(run.end(), None);
            }
            run.count(false);
            assert_eq!(run.end(), Some(End::Missed));
            // Nothing counts after that, and the reason stays.
            let over = run.clone();
            run.count(true);
            run.count(false);
            run.stop();
            run.look_at_clock(SECOND * 999);
            assert_eq!(run, over);
        }
    }

    // Verifies: FR-TAC-07
    #[test]
    fn a_run_ends_when_the_time_is_up() {
        for (kind, seconds) in [(Kind::ThreeMinutes, 180), (Kind::FiveMinutes, 300)] {
            let mut run = Run::new(kind);
            run.count(true);
            assert_eq!(run.left(SECOND), Some(SECOND * (seconds - 1)));
            run.look_at_clock(Duration::from_millis(u64::from(seconds) * 1000 - 1));
            assert_eq!(run.end(), None);
            run.look_at_clock(SECOND * seconds);
            assert_eq!(run.end(), Some(End::TimeUp));
            assert_eq!(run.left(SECOND * 999), Some(Duration::ZERO));
            run.count(true);
            assert_eq!(run.solved(), 1);
        }
        let mut run = Run::new(Kind::Survival);
        run.look_at_clock(SECOND * 100_000);
        assert_eq!((run.end(), run.left(SECOND)), (None, None));
    }

    // Verifies: FR-TAC-07
    #[test]
    fn each_puzzle_is_harder_than_the_one_before() {
        let mut run = Run::new(Kind::Survival);
        assert!((run.rating() - 600.0).abs() < 1e-9);
        for puzzle in 1..=70 {
            let before = run.rating();
            // Whether the one before was solved makes no difference.
            run.count(puzzle != 5);
            let is_harder = run.rating() > before;
            assert_eq!(is_harder, puzzle <= 55, "{puzzle}: {}", run.rating());
        }
        assert!((run.rating() - 2800.0).abs() < 1e-9);
    }

    #[test]
    fn the_player_can_stop() {
        let mut run = Run::new(Kind::FiveMinutes);
        run.count(true);
        run.stop();
        assert_eq!((run.solved(), run.end()), (1, Some(End::Stopped)));
    }

    #[test]
    fn a_kind_is_found_by_its_name() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_name(kind.as_str()), Some(kind));
        }
        assert_eq!(Kind::from_name("rated"), None);
    }
}
