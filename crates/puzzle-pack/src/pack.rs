//! The pack itself: an SQLite file that the app opens as it is.

use std::path::Path;

use rusqlite::{Connection, params};

use crate::{
    build::{Size, Source},
    database::Database,
};

/// SQLite's `application_id` of a puzzle pack: the letters `ChPz`.
pub const APPLICATION_ID: i32 = 0x4368_507a;

/// SQLite's `user_version` of a puzzle pack. Any change to the tables raises it.
pub const FORMAT: i32 = 1;

/// A puzzle's `number` is its place in order of rating, so that puzzles of about the same strength are stored
/// together. The rating is in `puzzle_themes` too, so that choosing by theme and rating reads one index.
const TABLES: &str = "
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

/// Made after the rows, which is faster and leaves no gaps in the file.
const INDEXES: &str = "
    CREATE UNIQUE INDEX puzzles_by_id ON puzzles (id);
    CREATE INDEX puzzles_by_rating ON puzzles (rating);
    CREATE INDEX puzzle_themes_by_puzzle ON puzzle_themes (puzzle);
";

/// Writes a new pack with the puzzles at these places, which are in order of rating.
pub(crate) fn write(
    path: &Path,
    size: Size,
    version: &str,
    database: &Database,
    chosen: &[usize],
) -> rusqlite::Result<()> {
    let mut conn = Connection::open(path)?;
    // Nothing to protect: if the build stops, the file is thrown away.
    conn.pragma_update(None, "journal_mode", "OFF")?;
    conn.pragma_update(None, "synchronous", "OFF")?;
    conn.pragma_update(None, "application_id", APPLICATION_ID)?;
    conn.pragma_update(None, "user_version", FORMAT)?;
    let tx = conn.transaction()?;
    tx.execute_batch(TABLES)?;
    tx.execute(
        "INSERT INTO pack (name, version, source, licence) VALUES (?1, ?2, ?3, ?4)",
        params![size.pack_name(), version, Source::URL, Source::LICENCE],
    )?;
    {
        let mut puzzle_row = tx.prepare(
            "INSERT INTO puzzles (number, id, fen, moves, rating, deviation, game)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        let mut theme_row = tx.prepare("INSERT INTO themes (number, name) VALUES (?1, ?2)")?;
        let mut by_theme = Vec::new();
        let mut used = vec![false; database.themes.len()];
        for (number, &place) in (1_i64..).zip(chosen) {
            let puzzle = &database.puzzles[place];
            puzzle_row.execute(params![
                number,
                puzzle.id,
                puzzle.fen,
                puzzle.moves,
                puzzle.rating,
                puzzle.deviation,
                puzzle.game,
            ])?;
            for &theme in &puzzle.themes {
                used[usize::from(theme)] = true;
                by_theme.push((theme, puzzle.rating, number));
            }
        }
        for ((number, name), used) in (0_i64..).zip(&database.themes).zip(used) {
            if used {
                theme_row.execute(params![number, name])?;
            }
        }
        let mut puzzle_theme_row =
            tx.prepare("INSERT INTO puzzle_themes (theme, rating, puzzle) VALUES (?1, ?2, ?3)")?;
        // In the order of the table, so that its pages fill up one after the other.
        by_theme.sort_unstable();
        for (theme, rating, puzzle) in by_theme {
            puzzle_theme_row.execute(params![theme, rating, puzzle])?;
        }
    }
    tx.execute_batch(INDEXES)?;
    // Without statistics, SQLite could read all puzzles of a rating to find one of a rare theme.
    tx.execute_batch("ANALYZE")?;
    tx.commit()?;
    conn.close().map_err(|(_, error)| error)
}
