//! Time spent per move, worked out from the clock times in a game.

use crate::ParsedGame;

impl ParsedGame {
    /// Milliseconds spent on each half-move, from the clocks and the `TimeControl` tag. `None` where the PGN
    /// doesn't say enough, such as without a time control or after a player was given extra time.
    pub fn time_spent(&self) -> Vec<Option<u64>> {
        let clocks: Vec<_> = self.moves.iter().map(|ply| ply.clock_ms).collect();
        time_spent(self.header("TimeControl"), &clocks)
    }
}

/// As [`ParsedGame::time_spent`], from the parts of a stored game: the clock after each half-move.
pub fn time_spent(time_control: Option<&str>, clocks: &[Option<u64>]) -> Vec<Option<u64>> {
    let stages = time_control.and_then(parse_stages);
    let spent = |ply: usize, now: u64| {
        let stages = stages.as_ref()?;
        let first = stages.first()?;
        let Some(previous) = ply.checked_sub(2) else {
            // On Lichess the clock doesn't run on the first move, and no time is added for it either.
            if now == first.base_ms {
                return Some(0);
            }
            return difference(first.base_ms + first.increment_ms, now);
        };
        if first.moves == Some(1) {
            // Correspondence chess: the full time is given again for every move.
            return difference(first.base_ms, now);
        }
        let increment_ms = increment_at(stages, ply / 2 + 1)?;
        difference((*clocks.get(previous)?)?.checked_add(increment_ms)?, now)
    };
    clocks
        .iter()
        .enumerate()
        .map(|(ply, now)| spent(ply, (*now)?))
        .collect()
}

/// `before - now`. Clocks are often rounded to seconds, so up to a second too many counts as no time.
fn difference(before: u64, now: u64) -> Option<u64> {
    (now <= before.saturating_add(1000)).then(|| before.saturating_sub(now))
}

/// One stage of a PGN `TimeControl` tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stage {
    /// How many moves it lasts, or `None` for the rest of the game.
    moves: Option<usize>,
    base_ms: u64,
    increment_ms: u64,
}

/// Reads `300`, `180+2`, `40/7200:3600` or `1/259200`.
fn parse_stages(tag: &str) -> Option<Vec<Stage>> {
    // A year is more than any time control, and keeps the sums far from overflow.
    let ms = |seconds: &str| {
        let seconds: u32 = seconds.parse().ok()?;
        (seconds <= 366 * 24 * 3600).then(|| u64::from(seconds) * 1000)
    };
    tag.split(':')
        .map(|stage| {
            let (moves, time) = match stage.trim().split_once('/') {
                Some((moves, time)) => (Some(moves.parse().ok()?), time),
                None => (None, stage.trim()),
            };
            let (base, increment) = time.split_once('+').unwrap_or((time, "0"));
            Some(Stage {
                moves,
                base_ms: ms(base)?,
                increment_ms: ms(increment)?,
            })
        })
        .collect()
}

/// The time added after a player's move with this number. `None` around the change to the next stage: its time is
/// added on one move or the next, and nobody can tell which part of it was used. Also `None` after the last stage.
fn increment_at(stages: &[Stage], number: usize) -> Option<u64> {
    let mut end = 0_usize;
    for stage in stages {
        let start = end;
        let Some(moves) = stage.moves else {
            return (start == 0 || number > start + 1).then_some(stage.increment_ms);
        };
        end = start.checked_add(moves)?;
        if number < end {
            return (start == 0 || number > start + 1).then_some(stage.increment_ms);
        }
        if number == end {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PgnGames;

    fn spent(control: &str, clocks: &[u64]) -> Vec<Option<u64>> {
        let clocks: Vec<_> = clocks.iter().map(|&s| Some(s * 1000)).collect();
        let seconds = |ms: Option<u64>| ms.map(|ms| ms / 1000);
        time_spent(Some(control), &clocks)
            .into_iter()
            .map(seconds)
            .collect()
    }

    // Verifies: FR-IMP-12
    #[test]
    fn clock_comments_give_the_time_spent_per_move() {
        let pgn = "[TimeControl \"180+2\"]\n\n1. e4 {[%clk 0:03:01.2]} e5 {[%clk 0:03:02]} \
                   2. Nf3 {[%clk 0:02:55]} Nc6 {[%clk 0:03:00.5]} 3. Bb5 a6 {[%clk 0:02:50]} *";
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        assert_eq!(
            game.parse().unwrap().time_spent(),
            [
                Some(800),
                Some(0),
                Some(8200),
                Some(3500),
                None,
                Some(12_500)
            ]
        );
    }

    #[test]
    fn absurd_clocks_are_not_added_up() {
        let clocks = [Some(u64::MAX), None, Some(1)];
        assert_eq!(time_spent(Some("60+1"), &clocks), [None, None, None]);
    }

    #[test]
    fn time_controls_are_read_as_sites_write_them() {
        // Lichess: the first moves are free. Then White thinks 5 s, Black loses to rounding.
        assert_eq!(
            spent("180+2", &[180, 180, 177, 183]),
            [Some(0), Some(0), Some(5), Some(0)]
        );
        // Chess.com daily games: three days for every move.
        assert_eq!(
            spent("1/259200", &[259_000, 259_200, 200_000, 100]),
            [Some(200), Some(0), Some(59_200), Some(259_100)]
        );
        // The second stage adds an hour and an increment after move 2. How much of the hour went on moves 2 and 3
        // is unknown.
        let clocks = [7000, 7000, 6900, 6900, 10_000, 10_000, 9985, 10_020];
        assert_eq!(
            spent("2/7200:3600+30", &clocks),
            [
                Some(200),
                Some(200),
                None,
                None,
                None,
                None,
                Some(45),
                Some(10)
            ]
        );
        for unknown in ["-", "?", "", "blitz", "99999999999+1"] {
            assert_eq!(spent(unknown, &[60, 60]), [None, None], "{unknown}");
        }
    }
}
