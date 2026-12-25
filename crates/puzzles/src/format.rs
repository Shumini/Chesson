//! What a puzzle pack is: an SQLite file with these tables. The builder (`crates/puzzle-pack`) writes them.

use std::fmt;

use serde::{Deserialize, Serialize};

/// SQLite's `application_id` of a puzzle pack: the letters `ChPz`.
pub const APPLICATION_ID: i32 = 0x4368_507a;

/// SQLite's `user_version` of a puzzle pack. Any change to the tables raises it, and the app leaves packs with another
/// number alone.
pub const FORMAT: i32 = 1;

/// The tables. A puzzle's `number` is its place in order of rating, from 1 without gaps, so that puzzles of about the
/// same strength are stored together. The rating is in `puzzle_themes` too, so that choosing by theme and rating reads
/// one index.
pub const TABLES: &str = "
    CREATE TABLE pack (
        name TEXT NOT NULL,
        version TEXT NOT NULL,
        source TEXT NOT NULL,
        licence TEXT NOT NULL
    ) STRICT;
    CREATE TABLE puzzles (
        number INTEGER PRIMARY KEY,
        id TEXT NOT NULL,
        fen TEXT NOT NULL,
        moves TEXT NOT NULL,
        rating INTEGER NOT NULL,
        deviation INTEGER NOT NULL,
        game TEXT NOT NULL
    ) STRICT;
    CREATE TABLE themes (
        number INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE
    ) STRICT;
    CREATE TABLE puzzle_themes (
        theme INTEGER NOT NULL REFERENCES themes (number),
        rating INTEGER NOT NULL,
        puzzle INTEGER NOT NULL REFERENCES puzzles (number),
        PRIMARY KEY (theme, rating, puzzle)
    ) STRICT, WITHOUT ROWID;
";

/// The indexes, made after the rows, which is faster and leaves no gaps in the file.
pub const INDEXES: &str = "
    CREATE UNIQUE INDEX puzzles_by_id ON puzzles (id);
    CREATE INDEX puzzles_by_rating ON puzzles (rating);
    CREATE INDEX puzzle_themes_by_puzzle ON puzzle_themes (puzzle);
";

/// Which puzzles a pack has. The name stays the same in every version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackName {
    /// The best of every theme and strength.
    #[serde(rename = "puzzles-starter")]
    Starter,
    /// All that Lichess has.
    #[serde(rename = "puzzles-full")]
    Full,
}

impl PackName {
    /// Every pack, the smallest first.
    pub const ALL: [Self; 2] = [Self::Starter, Self::Full];

    /// The name in files.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Starter => "puzzles-starter",
            Self::Full => "puzzles-full",
        }
    }
}

impl fmt::Display for PackName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The version of a pack: the date of the database it was made from, such as `2026-12-01`. It is part of file names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version(String);

impl Version {
    /// Reads a version. `None` if it isn't a date like `2026-12-01`.
    pub fn new(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('-').collect();
        let number = |text: &str, digits: usize| {
            (text.len() == digits && text.bytes().all(|b| b.is_ascii_digit()))
                .then(|| text.parse::<u32>().ok())
                .flatten()
        };
        let [year, month, day] = parts[..] else {
            return None;
        };
        let is_date = number(year, 4).is_some()
            && number(month, 2).is_some_and(|month| (1..=12).contains(&month))
            && number(day, 2).is_some_and(|day| (1..=31).contains(&day));
        is_date.then(|| Self(text.to_owned()))
    }

    /// The date.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Version {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::new(&text).ok_or_else(|| format!("{text} is not a date like 2026-12-01"))
    }
}

impl From<Version> for String {
    fn from(version: Version) -> Self {
        version.0
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_a_date() {
        let version = |text| Version::new(text).map(String::from);
        assert_eq!(version("2026-12-01").as_deref(), Some("2026-12-01"));
        for text in [
            "",
            "2026-13-01",
            "2026-12-32",
            "2026-12",
            "26-12-01",
            "2026-12-01-1",
            "../2026-12-01",
            "+026-12-01",
        ] {
            assert_eq!(version(text), None, "{text}");
        }
        assert!(Version::new("2026-12-01") > Version::new("2026-09-30"));
    }

    #[test]
    fn packs_are_written_by_their_names() {
        for name in PackName::ALL {
            assert_eq!(serde_json::to_value(name).unwrap(), name.as_str());
        }
    }
}
