//! Choosing a puzzle near the player's strength (FR-TAC-01), and the one of a day (FR-TOD-08).

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, types::FromSql};

use crate::packs::{PackError, Packs};

/// How far from the rating a puzzle may be if there is none [as near as wished](Wish::within), tried one after the other
/// until there is one. More than 150 points only when the player has solved everything nearer.
const DISTANCES: [f64; 5] = [150.0, 300.0, 600.0, 1200.0, f64::INFINITY];

/// The rating of the puzzles of the day. It is the same for everybody, or the puzzle would be another one for each.
const DAILY_RATING: f64 = 1500.0;
/// How many puzzles the one of the next day is away. It is a prime number, so that no puzzle comes again before all of
/// them had their day.
const DAILY_STEP: i64 = 1_000_003;

/// A puzzle as it is in a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Puzzle {
    /// Its id at Lichess.
    pub id: String,
    /// The position before the opponent's move.
    pub fen: String,
    /// The moves in UCI notation, the opponent's first.
    pub moves: Vec<String>,
    /// Its rating.
    pub rating: u32,
    /// How uncertain that is.
    pub deviation: u32,
    /// Its themes, as Lichess writes them, such as `mateIn2`.
    pub themes: Vec<String>,
    /// The game that it comes from, as in an address on lichess.org.
    pub game: String,
}

/// Which puzzle the player wants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish<'a> {
    /// The rating it should have, for example the player's.
    pub rating: f64,
    /// How far from that it may be, up to 150 points. If there is none, it can be further away.
    pub within: f64,
    /// With one of these themes. All puzzles if there are none.
    pub themes: &'a [String],
    /// The id of the puzzle before, which comes again only if there is no other.
    pub last: Option<&'a str>,
}

/// A pack that is open for reading. Close it soon, because on Windows a file that is open can't be deleted.
#[derive(Debug)]
pub struct Pack(Connection);

/// Puzzles next to each other in order of rating.
#[derive(Clone, Copy)]
struct Range {
    /// The first and the last puzzle, by number.
    numbers: (i64, i64),
    /// Their ratings.
    ratings: (i64, i64),
}

impl Packs {
    /// Opens the installed pack with the most puzzles. `None` if there is no pack.
    ///
    /// # Errors
    /// Fails if it can't be read.
    pub fn open(&self) -> Result<Option<Pack>, PackError> {
        let packs = self.installed().into_iter();
        let Some(most) = packs.max_by_key(|pack| pack.puzzles) else {
            return Ok(None);
        };
        let conn = Connection::open_with_flags(most.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Some(Pack(conn)))
    }
}

/// Whether the puzzle with this id can be taken.
type Check<'a, E> = &'a dyn Fn(&str) -> Result<bool, E>;

impl Pack {
    /// The themes that its puzzles have, by name.
    ///
    /// # Errors
    /// Fails if the pack can't be read.
    pub fn themes(&self) -> Result<Vec<String>, PackError> {
        let mut stmt = self.0.prepare("SELECT name FROM themes ORDER BY name")?;
        let names = stmt.query_map([], |row| row.get(0))?;
        Ok(names.collect::<Result<_, _>>()?)
    }

    /// Chooses a puzzle at random among those near the wished rating. The ones that the player has tried come again
    /// only when there are no others. `None` if the pack is empty, or has none of the themes.
    ///
    /// # Errors
    /// Fails if the pack can't be read, or if `is_tried` fails.
    pub fn choose<E: From<PackError>>(
        &self,
        wish: &Wish<'_>,
        is_tried: impl Fn(&str) -> Result<bool, E>,
    ) -> Result<Option<Puzzle>, E> {
        let pools = self.pools(wish.themes)?;
        let is_new = |id: &str| Ok(!is_tried(id)?);
        let is_other = |id: &str| Ok(wish.last != Some(id));
        let is_any = |_: &str| Ok(true);
        let rounds: [Check<'_, E>; 3] = [&is_new, &is_other, &is_any];
        for is_good in rounds {
            for distance in [wish.within].into_iter().chain(DISTANCES) {
                let Some(near) = self.near(wish.rating, distance)? else {
                    continue;
                };
                for &pool in &pools {
                    if let Some(number) = self.find(pool, near, is_good)? {
                        return Ok(Some(self.read(number)?));
                    }
                }
            }
        }
        Ok(None)
    }

    /// The puzzle of a day, `YYYY-MM-DD`. It is the same wherever this version of the pack is. `None` if the pack is empty,
    /// or that is no day.
    ///
    /// # Errors
    /// Fails if the pack can't be read.
    pub fn daily(&self, day: &str) -> Result<Option<Puzzle>, PackError> {
        let sql = "SELECT unixepoch(?1) / 86400";
        let day: Option<i64> = self.0.query_row(sql, [day], |row| row.get(0))?;
        let Some(day) = day else {
            return Ok(None);
        };
        for distance in DISTANCES {
            if let Some(near) = self.near(DAILY_RATING, distance)? {
                let (first, last) = near.numbers;
                let place = (day * DAILY_STEP).rem_euclid(last - first + 1);
                return self.read(first + place).map(Some);
            }
        }
        Ok(None)
    }

    /// Where to look: under each of these themes in a random order, or everywhere.
    fn pools(&self, themes: &[String]) -> Result<Vec<Option<i64>>, PackError> {
        if themes.is_empty() {
            return Ok(vec![None]);
        }
        let mut stmt = self
            .0
            .prepare("SELECT number FROM themes WHERE name = ?1")?;
        let mut pools = Vec::with_capacity(themes.len());
        for theme in themes {
            // Another version of the pack may have had it.
            if let Some(number) = stmt.query_row([theme], |row| row.get(0)).optional()? {
                pools.push(Some(number));
            }
        }
        if let Ok(count @ 1..) = i64::try_from(pools.len()) {
            let first = usize::try_from(self.random(count)?).unwrap_or(0);
            pools.rotate_left(first);
        }
        Ok(pools)
    }

    /// The puzzles at most this far from a rating. `None` if there are none.
    fn near(&self, rating: f64, distance: f64) -> Result<Option<Range>, PackError> {
        let end = |sql: &str, limit: f64| {
            let end = self.0.prepare_cached(sql)?.query_row([limit], two);
            end.optional()
        };
        let first = end(
            "SELECT number, rating FROM puzzles WHERE rating >= ?1 ORDER BY rating, number LIMIT 1",
            rating - distance,
        )?;
        let last = end(
            "SELECT number, rating FROM puzzles WHERE rating <= ?1 ORDER BY rating DESC, number DESC LIMIT 1",
            rating + distance,
        )?;
        let (Some(first), Some(last)) = (first, last) else {
            return Ok(None);
        };
        Ok((first.0 <= last.0).then_some(Range {
            numbers: (first.0, last.0),
            ratings: (first.1, last.1),
        }))
    }

    /// The first good puzzle from a random place on, going on from the start when the end is reached.
    fn find<E: From<PackError>>(
        &self,
        pool: Option<i64>,
        near: Range,
        is_good: Check<'_, E>,
    ) -> Result<Option<i64>, E> {
        let (first, last) = near.numbers;
        let start = first + self.random(last - first + 1)?;
        let rating = self
            .0
            .prepare_cached("SELECT rating FROM puzzles WHERE number = ?1")
            .and_then(|mut stmt| stmt.query_row([start], |row| row.get(0)))
            .map_err(PackError::from)?;
        let from_start = Range {
            numbers: (start, last),
            ratings: (rating, near.ratings.1),
        };
        let before_start = Range {
            numbers: (first, start - 1),
            ratings: (near.ratings.0, rating),
        };
        for range in [from_start, before_start] {
            if let Some(number) = self.first_in(pool, range, is_good)? {
                return Ok(Some(number));
            }
        }
        Ok(None)
    }

    fn first_in<E: From<PackError>>(
        &self,
        pool: Option<i64>,
        range: Range,
        is_good: Check<'_, E>,
    ) -> Result<Option<i64>, E> {
        let sql = match pool {
            Some(_) => {
                "SELECT number, id FROM puzzle_themes JOIN puzzles ON number = puzzle
                 WHERE puzzle BETWEEN ?1 AND ?2 AND theme = ?3 AND puzzle_themes.rating BETWEEN ?4 AND ?5
                 ORDER BY puzzle_themes.rating, puzzle"
            }
            None => "SELECT number, id FROM puzzles WHERE number BETWEEN ?1 AND ?2 ORDER BY number",
        };
        let ((first, last), (lowest, highest)) = (range.numbers, range.ratings);
        let mut stmt = self.0.prepare_cached(sql).map_err(PackError::from)?;
        let mut rows = match pool {
            Some(theme) => stmt.query([first, last, theme, lowest, highest]),
            None => stmt.query([first, last]),
        }
        .map_err(PackError::from)?;
        while let Some(row) = rows.next().map_err(PackError::from)? {
            let (number, id): (i64, String) = two(row).map_err(PackError::from)?;
            if is_good(&id)? {
                return Ok(Some(number));
            }
        }
        Ok(None)
    }

    fn read(&self, number: i64) -> Result<Puzzle, PackError> {
        let themes = self
            .0
            .prepare(
                "SELECT name FROM puzzle_themes JOIN themes ON number = theme WHERE puzzle = ?1 ORDER BY name",
            )?
            .query_map([number], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(self.0.query_row(
            "SELECT id, fen, moves, rating, deviation, game FROM puzzles WHERE number = ?1",
            [number],
            |row| {
                let moves: String = row.get(2)?;
                Ok(Puzzle {
                    id: row.get(0)?,
                    fen: row.get(1)?,
                    moves: moves.split_whitespace().map(str::to_owned).collect(),
                    rating: row.get(3)?,
                    deviation: row.get(4)?,
                    themes,
                    game: row.get(5)?,
                })
            },
        )?)
    }

    /// A number from 0 up to but without `count`, which is above 0.
    fn random(&self, count: i64) -> Result<i64, PackError> {
        let sql = "SELECT (random() & 0x7fffffffffffffff) % ?1";
        let mut stmt = self.0.prepare_cached(sql)?;
        Ok(stmt.query_row([count], |row| row.get(0))?)
    }
}

fn two<A: FromSql, B: FromSql>(row: &Row<'_>) -> rusqlite::Result<(A, B)> {
    Ok((row.get(0)?, row.get(1)?))
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::HashSet};

    use super::*;
    use crate::{
        PackName,
        testing::{PUZZLES, VERSION, write_many, write_pack},
    };

    /// A pack of so many puzzles, five for each rating from 1000 on. Every tenth has the theme `rare`.
    fn pack(puzzles: u32) -> (tempfile::TempDir, Pack) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack");
        write_many(&path, puzzles, |i| {
            let themes: &[&str] = if i % 10 == 0 {
                &["common", "rare"]
            } else {
                &["common"]
            };
            (1000 + i / 5, themes)
        });
        (dir, Pack(Connection::open(path).unwrap()))
    }

    fn wish(rating: f64, themes: &[String]) -> Wish<'_> {
        Wish {
            rating,
            within: 100.0,
            themes,
            last: None,
        }
    }

    #[allow(clippy::unnecessary_wraps, reason = "`choose` asks for a result")]
    fn not_tried(_: &str) -> Result<bool, PackError> {
        Ok(false)
    }

    fn themes(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    // Verifies: FR-TAC-01
    #[test]
    fn puzzles_are_near_the_rating_until_there_are_no_new_ones() {
        // Rated 1000 to 1599.
        let (_dir, pack) = pack(3000);
        for (themes, near) in [(themes(&[]), 1505), (themes(&["rare"]), 151)] {
            let tried = RefCell::new(HashSet::new());
            let is_tried = |id: &str| Ok::<_, PackError>(tried.borrow().contains(id));
            for _ in 0..near {
                let puzzle = pack.choose(&wish(1300.0, &themes), is_tried).unwrap();
                let puzzle = puzzle.unwrap();
                assert!(puzzle.rating.abs_diff(1300) <= 150, "{puzzle:?}");
                assert!(themes.iter().all(|theme| puzzle.themes.contains(theme)));
                assert!(tried.borrow_mut().insert(puzzle.id));
            }
            // Only now is it worth going further.
            let puzzle = pack.choose(&wish(1300.0, &themes), is_tried).unwrap();
            let distance = puzzle.unwrap().rating.abs_diff(1300);
            assert!((151..=300).contains(&distance), "{distance}");
        }
    }

    // Verifies: FR-TAC-07
    #[test]
    fn puzzles_get_harder_if_they_have_to_be_near() {
        // Rated 1000 to 1599.
        let (_dir, pack) = pack(3000);
        for start in [1000, 1010] {
            let mut last = 0;
            for rating in (start..1600).step_by(40) {
                let wish = Wish {
                    within: 20.0,
                    ..wish(rating.into(), &[])
                };
                let puzzle = pack.choose(&wish, not_tried).unwrap().unwrap();
                assert!(puzzle.rating.abs_diff(rating) <= 20, "{rating}: {puzzle:?}");
                assert!(puzzle.rating >= last);
                last = puzzle.rating;
            }
        }
        // Rather an easier one than none.
        let wish = Wish {
            within: 20.0,
            ..wish(1900.0, &[])
        };
        let puzzle = pack.choose(&wish, not_tried).unwrap().unwrap();
        assert!(puzzle.rating >= 1300);
    }

    // Verifies: FR-TAC-03
    #[test]
    fn every_chosen_theme_gets_its_turn() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack");
        write_pack(&path, PackName::Starter, VERSION, &PUZZLES);
        let pack = Pack(Connection::open(path).unwrap());
        assert_eq!(pack.themes().unwrap().len(), 8);
        // One puzzle each, and a theme that this pack doesn't have.
        let both = themes(&["hangingPiece", "rookEndgame", "unheardOf"]);
        let mut seen = HashSet::new();
        for _ in 0..200 {
            let wish = wish(1650.0, &both);
            seen.insert(pack.choose(&wish, not_tried).unwrap().unwrap().id);
        }
        assert_eq!(seen, ["00008", "0008Q"].map(str::to_owned).into());

        let unknown = themes(&["unheardOf"]);
        let none = pack.choose(&wish(1650.0, &unknown), not_tried).unwrap();
        assert_eq!(none, None);
    }

    // Verifies: FR-TOD-08
    #[test]
    fn a_day_has_the_same_puzzle_everywhere_and_the_next_one_another() {
        // Rated 1000 to 1999, so 1505 of them are near enough.
        let (_dir, here) = pack(5000);
        let (_dir, there) = pack(5000);
        let mut seen = HashSet::new();
        for day in 0..1505 {
            let sql = "SELECT date('2026-12-26', ?1 || ' days')";
            let date: String = here.0.query_row(sql, [day], |row| row.get(0)).unwrap();
            let puzzle = here.daily(&date).unwrap().unwrap();
            assert!(puzzle.rating.abs_diff(1500) <= 150, "{puzzle:?}");
            assert_eq!(there.daily(&date).unwrap().as_ref(), Some(&puzzle));
            assert!(seen.insert(puzzle.id), "{date}");
        }
        // Any puzzle is better than none, but not on a day that doesn't exist.
        let (_dir, easy) = pack(10);
        assert!(easy.daily("1969-07-20").unwrap().is_some());
        assert_eq!(easy.daily("someday").unwrap(), None);
        let (_dir, empty) = pack(0);
        assert_eq!(empty.daily("2026-12-26").unwrap(), None);
    }

    #[test]
    fn the_puzzle_before_comes_again_only_if_it_is_the_only_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack");
        write_pack(&path, PackName::Starter, VERSION, &PUZZLES);
        let pack = Pack(Connection::open(path).unwrap());
        let all_tried = |_: &str| Ok::<_, PackError>(true);
        for (theme, expected) in [("endgame", "0008Q"), ("hangingPiece", "00008")] {
            let themes = themes(&[theme]);
            for last in ["0000D", "00008"] {
                let wish = Wish {
                    rating: 1500.0,
                    within: 100.0,
                    themes: &themes,
                    last: Some(last),
                };
                let puzzle = pack.choose(&wish, all_tried).unwrap().unwrap();
                if theme == "hangingPiece" || last == "0000D" {
                    assert_eq!(puzzle.id, expected);
                }
            }
        }
    }

    #[test]
    fn a_puzzle_comes_with_all_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack");
        write_pack(&path, PackName::Starter, VERSION, &PUZZLES);
        let pack = Pack(Connection::open(path).unwrap());
        // Far away from every rating there still is one.
        let wish = wish(6000.0, &[]);
        let puzzle = pack.choose(&wish, not_tried).unwrap().unwrap();
        let (id, fen, moves, rating, deviation, themes, game) = PUZZLES
            .into_iter()
            .find(|known| known.0 == puzzle.id)
            .unwrap();
        assert_eq!(puzzle.fen, fen);
        assert_eq!(puzzle.moves.join(" "), moves);
        assert_eq!((puzzle.rating, puzzle.deviation), (rating, deviation));
        assert_eq!(puzzle.themes, themes);
        assert_eq!((puzzle.id.as_str(), puzzle.game.as_str()), (id, game));
    }

    #[test]
    fn the_pack_with_the_most_puzzles_is_used() {
        let folder = tempfile::tempdir().unwrap();
        let packs = Packs::new(folder.path().to_owned(), crate::PublicKey::CHESSON);
        assert!(packs.open().unwrap().is_none());
        let write = |pack: PackName, puzzles| {
            let path = folder.path().join(format!("{pack}-{VERSION}.sqlite"));
            write_pack(&path, pack, VERSION, puzzles);
        };
        write(PackName::Starter, &PUZZLES[..1]);
        write(PackName::Full, &PUZZLES);
        let pack = packs.open().unwrap().unwrap();
        assert_eq!(pack.themes().unwrap().len(), 8);
    }
}
