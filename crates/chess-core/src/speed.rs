//! Kinds of time control.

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
