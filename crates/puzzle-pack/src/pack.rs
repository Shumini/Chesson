//! The pack itself: an SQLite file that the app opens as it is.

use std::path::Path;

use chesson_puzzles::{
    Version,
    format::{APPLICATION_ID, FORMAT, INDEXES, TABLES},
};
use rusqlite::{Connection, params};

use crate::{
    build::{Size, Source},
    database::Database,
};

/// Writes a new pack with the puzzles at these places, which are in order of rating.
pub(crate) fn write(
    path: &Path,
    size: Size,
    version: &Version,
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
        params![
            size.pack().as_str(),
            version.as_str(),
            Source::URL,
            Source::LICENCE
        ],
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
