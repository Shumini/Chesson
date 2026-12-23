//! Kinds of time control.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ParsedGame, time_spent::parse_stages};

/// How fast a game is, by the limits Lichess uses. The time that counts is the first stage's, plus its increment for
/// 40 moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    /// Under 3 minutes.
    Bullet,
    /// From 3 minutes.
    Blitz,
    /// From 8 minutes.
    Rapid,
    /// From 25 minutes.
    Classical,
    /// Days for each move.
    Daily,
}

impl Speed {
    /// Every speed, fastest first.
    pub const ALL: [Self; 5] = [
        Self::Bullet,
        Self::Blitz,
        Self::Rapid,
        Self::Classical,
        Self::Daily,
    ];

    /// The speed of a PGN `TimeControl` tag, such as `180+2`. `None` when the tag names no time.
    pub fn of(time_control: &str) -> Option<Self> {
        let stages = parse_stages(time_control)?;
        let first = stages.first()?;
        if first.moves == Some(1) {
            return Some(Self::Daily);
        }
        let seconds = (first.base_ms + 40 * first.increment_ms) / 1000;
        Some(match seconds {
            0 => return None,
            1..180 => Self::Bullet,
            180..480 => Self::Blitz,
            480..1500 => Self::Rapid,
            _ => Self::Classical,
        })
    }

    /// Its name in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Blitz => "blitz",
            Self::Rapid => "rapid",
            Self::Classical => "classical",
            Self::Daily => "daily",
        }
    }

    /// The speed with this [name](Self::as_str).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|speed| speed.as_str() == name)
    }
}

/// A time control that is the same for the whole game, as almost all are online. Those with less time come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pace {
    /// So many seconds for the game, and so many more after each move.
    Clock {
        /// The time each player starts with.
        seconds: u64,
        /// What each move adds.
        increment: u64,
    },
    /// So many days for each move.
    Days(u64),
}

impl Pace {
    /// The pace in a PGN `TimeControl` tag. `None` for one with several stages, or without a time.
    pub fn of(time_control: &str) -> Option<Self> {
        const DAY: u64 = 24 * 3600;
        let stages = parse_stages(time_control)?;
        let [stage] = stages.as_slice() else {
            return None;
        };
        let (seconds, increment) = (stage.base_ms / 1000, stage.increment_ms / 1000);
        match stage.moves {
            None if seconds + increment > 0 => Some(Self::Clock { seconds, increment }),
            Some(1) if increment == 0 && seconds > 0 && seconds % DAY == 0 => {
                Some(Self::Days(seconds / DAY))
            }
            _ => None,
        }
    }
}

/// Writes it as a `TimeControl` tag, always in the same way: `180`, `180+2` or `1/86400`.
impl fmt::Display for Pace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clock {
                seconds,
                increment: 0,
            } => write!(f, "{seconds}"),
            Self::Clock { seconds, increment } => write!(f, "{seconds}+{increment}"),
            Self::Days(days) => write!(f, "1/{}", days * 24 * 3600),
        }
    }
}

impl ParsedGame {
    /// The game's speed, from its `TimeControl` tag. Lichess leaves that empty (`-`) for correspondence games, which
    /// it names in the `Event` tag.
    pub fn speed(&self) -> Option<Speed> {
        let time_control = self.header("TimeControl")?;
        if time_control == "-" {
            let event = self.header("Event")?.to_lowercase();
            return event.contains("correspondence").then_some(Speed::Daily);
        }
        Speed::of(time_control)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PgnGames;

    #[test]
    fn time_controls_have_a_speed() {
        for (tag, speed) in [
            ("60", Some(Speed::Bullet)),
            ("120+1", Some(Speed::Bullet)),
            ("180", Some(Speed::Blitz)),
            ("180+2", Some(Speed::Blitz)),
            ("300+5", Some(Speed::Rapid)),
            ("600", Some(Speed::Rapid)),
            ("0+30", Some(Speed::Rapid)),
            ("900+15", Some(Speed::Classical)),
            ("40/7200:3600", Some(Speed::Classical)),
            ("1/259200", Some(Speed::Daily)),
            ("?", None),
            ("-", None),
            ("", None),
            ("0", None),
        ] {
            assert_eq!(Speed::of(tag), speed, "{tag:?}");
        }
        for speed in Speed::ALL {
            assert_eq!(Speed::from_name(speed.as_str()), Some(speed));
        }
    }

    // Verifies: FR-DB-01
    #[test]
    fn a_pace_is_the_same_however_the_tag_writes_it() {
        for (tag, pace) in [
            ("60", Some("60")),
            ("60+0", Some("60")),
            ("60+1", Some("60+1")),
            (" 180+2 ", Some("180+2")),
            ("0+30", Some("0+30")),
            ("1/86400", Some("1/86400")),
            ("1/259200", Some("1/259200")),
            // Not whole days, several stages, a stage that ends, and no time.
            ("1/3600", None),
            ("1/86400+5", None),
            ("1/0", None),
            ("40/7200:3600", None),
            ("40/7200", None),
            ("0", None),
            ("-", None),
            ("?", None),
        ] {
            let found = Pace::of(tag).map(|pace| pace.to_string());
            assert_eq!(found.as_deref(), pace, "{tag:?}");
        }
        let days = Pace::of("1/259200");
        assert_eq!(days, Some(Pace::Days(3)));
        let mut paces =
            ["1/86400", "180+2", "600", "180", "60+1"].map(|tag| Pace::of(tag).unwrap());
        paces.sort();
        assert_eq!(
            paces.map(|pace| pace.to_string()),
            ["60+1", "180", "180+2", "600", "1/86400"]
        );
    }

    #[test]
    fn lichess_correspondence_games_are_daily() {
        for (event, speed) in [
            ("Casual correspondence game", Some(Speed::Daily)),
            ("Club match", None),
        ] {
            let pgn = format!("[Event \"{event}\"]\n[TimeControl \"-\"]\n\n1. e4 *");
            let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
            assert_eq!(game.parse().unwrap().speed(), speed);
        }
    }
}
