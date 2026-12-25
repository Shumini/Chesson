//! Step 2: gives every library of version 1 the same schema.
//!
//! Until 25 December 2026 migration 1 was changed in place, while builds with it were in use. So the number 1 doesn't
//! say what a library has. This step looks at the library instead, and completes it to what migration 1 makes now. A
//! library that has everything goes through unchanged.

use std::collections::BTreeSet;

use chesson_core::{longest_opening, theory};
use rusqlite::{Connection, Transaction, params};

use crate::StoreError;

/// Migration 1.
pub(super) const SCHEMA: &str = include_str!("../../migrations/0001_initial.sql");

/// The tables that every library with games in it has had from the start.
const FIRST_TABLES: [&str; 3] = ["games", "game_positions", "kv"];

/// The columns of `games` that came later. They can be empty, have a default or are found again.
const LATER_COLUMNS: [&str; 3] = ["excluded", "deleted_at", "opening"];

/// Refuses a library of version 1 that [`complete`] can't bring up to date without losing something. No build of the
/// app that could import games made one.
pub(super) fn check(conn: &Connection) -> Result<(), StoreError> {
    let full = full()?;
    for (kind, table, _) in objects(&full)? {
        if kind != "table" {
            continue;
        }
        let has: BTreeSet<_> = columns(conn, &table)?.into_iter().collect();
        if has.is_empty() && !FIRST_TABLES.contains(&table.as_str()) {
            continue;
        }
        let wanted: BTreeSet<_> = columns(&full, &table)?.into_iter().collect();
        let can_be_added =
            |column: &String| table == "games" && LATER_COLUMNS.contains(&column.as_str());
        if !has.is_subset(&wanted) || !wanted.difference(&has).all(can_be_added) {
            return Err(StoreError::TooOld);
        }
    }
    Ok(())
}

/// Adds what the library lacks.
pub(super) fn complete(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let full = full()?;
    let objects = objects(&full)?;
    let has = columns(tx, "games")?;
    let wanted = columns(&full, "games")?;
    if has != wanted
        && let Some((_, _, sql)) = objects.iter().find(|(_, name, _)| name == "games")
    {
        rebuild_games(tx, sql, &has)?;
        if !has.iter().any(|column| column == "opening") {
            name_openings(tx)?;
        }
    }
    let knows_deleted = !columns(tx, "deleted_games")?.is_empty();
    // Late, because the indexes of `games` went with the old table, and are made faster when its rows are there.
    let mut is_there = tx.prepare("SELECT 1 FROM sqlite_schema WHERE type = ?1 AND name = ?2")?;
    for (kind, name, sql) in &objects {
        if !is_there.exists([kind, name])? {
            tx.execute_batch(sql)?;
        }
    }
    if !knows_deleted {
        // Before that table, a deletion was only marked. The mark goes with the game when the app removes it for good, and
        // the next sync would bring the game back.
        tx.execute_batch(
            "INSERT INTO deleted_games (content_key, site_id, started_at)
             SELECT content_key, site_id, started_at FROM games WHERE deleted_at IS NOT NULL",
        )?;
    }
    Ok(())
}

/// An empty library with all that migration 1 makes.
fn full() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

/// The type, name and SQL of everything in the schema, in the order it was made. Leaves out what SQLite adds itself.
fn objects(conn: &Connection) -> rusqlite::Result<Vec<(String, String, String)>> {
    conn.prepare(
        "SELECT type, name, sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY rowid",
    )?
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
    .collect()
}

/// The names of a table's columns in their order. None if there is no such table.
fn columns(conn: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?
        .query_map([table], |row| row.get(0))?
        .collect()
}

/// Moves the games into a table made with `sql`. Adding the columns to the old one would put them after the PGN, where
/// they are slow to read. The references to `games` stay as they are, in the order of steps that SQLite recommends
/// for this: <https://www.sqlite.org/lang_altertable.html#otheralter>.
fn rebuild_games(tx: &Transaction<'_>, sql: &str, has: &[String]) -> rusqlite::Result<()> {
    let new = sql.replacen("games", "games_new", 1);
    let kept = has.join(", ");
    tx.execute_batch(&format!(
        "DROP VIEW IF EXISTS counted_games;
         {new};
         INSERT INTO games_new ({kept}) SELECT {kept} FROM games;
         DROP TABLE games;
         ALTER TABLE games_new RENAME TO games;"
    ))
}

/// Finds the opening of every game by its positions, as `Store::insert_games` does. The code of the opening is
/// replaced too, because it came from the PGN before.
fn name_openings(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let games: Vec<i64> = tx
        .prepare("SELECT id FROM games")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut positions =
        tx.prepare("SELECT key FROM game_positions WHERE game_id = ?1 AND ply <= ?2 ORDER BY ply")?;
    let mut update = tx.prepare("UPDATE games SET eco = ?2, opening = ?3 WHERE id = ?1")?;
    let last = i64::try_from(longest_opening()).unwrap_or(i64::MAX);
    for game in games {
        let keys: Vec<u64> = positions
            .query_map([game, last], |row| {
                Ok(row.get::<_, i64>(0)?.cast_unsigned())
            })?
            .collect::<Result<_, _>>()?;
        let opening = theory(keys).opening;
        update.execute(params![
            game,
            opening.map(|opening| opening.eco),
            opening.map(|opening| opening.name)
        ])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
