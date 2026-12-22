//! Local storage. One SQLite file per profile, versioned by migrations that
//! only ever move forward, so upgrades never lose data.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod identity;
mod migrate;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use chesson_core::ParsedGame;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use thiserror::Error;

use identity::Identity;

/// How long a connection waits for another one to finish writing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Errors from the storage layer.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A query or the connection failed.
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    /// The schema could not be brought up to date. The database is as it was before.
    #[error(
        "the library could not be updated for this version of Chesson, and was left as it was: {reason}"
    )]
    Migration {
        /// What went wrong.
        reason: rusqlite::Error,
        /// The copy made before the attempt, unless the database was new.
        backup: Option<PathBuf>,
    },
    /// The database was not migrated because it could not be copied first.
    #[error("the library could not be backed up before updating it: {0}")]
    Backup(std::io::Error),
    /// A newer version of the app wrote this database.
    #[error(
        "the library was made by a newer version of Chesson (format {found}, this version reads up to {supported})"
    )]
    TooNew {
        /// The database's schema version.
        found: usize,
        /// The newest schema version this build knows.
        supported: usize,
    },
    /// The file is a database, but not one of ours.
    #[error("the file is not a Chesson library")]
    NotAProfile,
}

/// A game ready to be stored.
#[derive(Debug, Clone)]
pub struct NewGame<'a> {
    /// Where the game came from, e.g. `pgn`.
    pub source: &'a str,
    /// The game's PGN text, stored as given.
    pub pgn: &'a str,
    /// The game as `chesson-core` read it.
    pub parsed: &'a ParsedGame,
}

/// Summary row for game lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    /// The game's row id.
    pub id: i64,
    /// Where the game came from, as in [`NewGame::source`].
    pub source: String,
    /// White's name, from the `White` tag, or `?` when the tag is missing.
    pub white: String,
    /// Black's name, from the `Black` tag, or `?` when the tag is missing.
    pub black: String,
    /// White's rating, from the `WhiteElo` tag.
    pub white_elo: Option<i64>,
    /// Black's rating, from the `BlackElo` tag.
    pub black_elo: Option<i64>,
    /// `1-0`, `0-1`, `1/2-1/2` or `*`.
    pub result: String,
    /// The date the game was played, `YYYY-MM-DD`, from the `UTCDate` tag or else `Date`;
    /// `None` when neither tag is present or the date is partly unknown (`?`).
    pub played_on: Option<String>,
    /// Half-moves in the main line.
    pub ply_count: i64,
}

/// Outcome of inserting a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inserted {
    /// The game was stored under this new row id.
    New(i64),
    /// The game was already stored, under this row id; nothing changed.
    AlreadyPresent(i64),
}

/// Handle to one profile database.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open (creating if needed) and migrate the database at `path`. Before migrating a database that holds data, a
    /// copy is made in a `backups` folder beside it.
    ///
    /// # Errors
    /// Fails if the file cannot be opened or a migration fails.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref();
        Self::init(Connection::open(path)?, Some(path), migrate::STEPS)
    }

    /// An in-memory database, for tests and previews.
    ///
    /// # Errors
    /// Fails if SQLite cannot allocate the database or a migration fails.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?, None, migrate::STEPS)
    }

    /// Every connection is set up here.
    fn init(mut conn: Connection, path: Option<&Path>, steps: &[&str]) -> Result<Self, StoreError> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        // First, so that a file that isn't ours is refused before anything in it changes.
        migrate::migrate(&mut conn, path, steps)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(Self { conn })
    }

    /// Current schema version.
    ///
    /// # Errors
    /// Fails if the version cannot be read.
    pub fn schema_version(&self) -> Result<usize, StoreError> {
        migrate::version(&self.conn)
    }

    /// Insert games with their positions and clocks, all in one transaction, and say for each what happened. A game that
    /// is already stored, from this source or another, is not stored again. The rules for that are in
    /// `docs/specs/game-library.md`.
    ///
    /// # Errors
    /// Fails on database errors. Then none of the games is stored.
    pub fn insert_games(&mut self, games: &[NewGame<'_>]) -> Result<Vec<Inserted>, StoreError> {
        // Immediate: reading first and asking for the write lock later fails if another connection wrote between.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let inserted = games
            .iter()
            .map(|game| Self::insert_game(&tx, game))
            .collect::<Result<_, _>>()?;
        tx.commit()?;
        Ok(inserted)
    }

    fn insert_game(tx: &Transaction<'_>, game: &NewGame<'_>) -> Result<Inserted, StoreError> {
        let p = game.parsed;
        let identity = Identity::of(p);
        if let Some(id) = Self::find_same(tx, &identity)? {
            // A copy with an id or a start time tells the stored game apart from others from now on.
            tx.prepare_cached(
                "UPDATE games SET site_id = coalesce(site_id, ?2), started_at = coalesce(started_at, ?3)
                 WHERE id = ?1 AND (site_id IS NULL OR started_at IS NULL)",
            )?
            .execute(params![id, identity.site_id, identity.started_at])?;
            return Ok(Inserted::AlreadyPresent(id));
        }
        let elo = |name: &str| p.header(name).and_then(|v| v.parse::<i64>().ok());
        tx.prepare_cached(
            "INSERT INTO games (source, site_id, content_key, white, black, white_elo, black_elo, result, time_control, played_on, started_at, eco, start_fen, pgn, ply_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )?
        .execute(params![
            game.source,
            identity.site_id,
            identity.content_key,
            p.header("White").unwrap_or("?"),
            p.header("Black").unwrap_or("?"),
            elo("WhiteElo"),
            elo("BlackElo"),
            p.result,
            p.header("TimeControl"),
            identity::played_on(p),
            identity.started_at,
            p.header("ECO"),
            p.start_fen,
            game.pgn,
            i64::try_from(p.moves.len()).unwrap_or(i64::MAX),
        ])?;
        let id = tx.last_insert_rowid();
        let mut stmt = tx.prepare_cached(
            "INSERT INTO game_positions (game_id, ply, key, clock_ms) VALUES (?1, ?2, ?3, ?4)",
        )?;
        // Ply 0 is the start position, so games can be found from it too, once positions can be searched.
        let start = std::iter::once((p.start_key, None));
        let moves = p.moves.iter().map(|m| (m.key_after, m.clock_ms));
        for (ply, (key, clock_ms)) in start.chain(moves).enumerate() {
            // SQLite integers are signed; store the key's bits unchanged.
            stmt.execute(params![
                id,
                i64::try_from(ply).unwrap_or(i64::MAX),
                key.cast_signed(),
                clock_ms.and_then(|ms| i64::try_from(ms).ok()),
            ])?;
        }
        Ok(Inserted::New(id))
    }

    /// The stored game that is the same as this one, if any.
    fn find_same(tx: &Transaction<'_>, game: &Identity) -> Result<Option<i64>, StoreError> {
        if let Some(site_id) = &game.site_id {
            let id = tx
                .prepare_cached("SELECT id FROM games WHERE site_id = ?1")?
                .query_row([site_id], |r| r.get(0))
                .optional()?;
            if id.is_some() {
                return Ok(id);
            }
        }
        Ok(tx
            .prepare_cached(
                "SELECT id FROM games WHERE content_key = ?1
                 AND (site_id IS NULL OR ?2 IS NULL)
                 AND (started_at IS NULL OR ?3 IS NULL OR started_at = ?3)
                 ORDER BY id LIMIT 1",
            )?
            .query_row(
                params![game.content_key, game.site_id, game.started_at],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// The clock time in milliseconds after each half-move of a game, where the PGN has it.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn clocks(&self, game_id: i64) -> Result<Vec<Option<u64>>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT clock_ms FROM game_positions WHERE game_id = ?1 AND ply > 0 ORDER BY ply",
        )?;
        let rows = stmt.query_map([game_id], |r| {
            Ok(r.get::<_, Option<i64>>(0)?
                .and_then(|ms| u64::try_from(ms).ok()))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Most recently played games first.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn recent_games(&self, limit: u32) -> Result<Vec<GameSummary>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, source, white, black, white_elo, black_elo, result, played_on, ply_count
             FROM games ORDER BY played_on DESC NULLS LAST, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(GameSummary {
                id: r.get(0)?,
                source: r.get(1)?,
                white: r.get(2)?,
                black: r.get(3)?,
                white_elo: r.get(4)?,
                black_elo: r.get(5)?,
                result: r.get(6)?,
                played_on: r.get(7)?,
                ply_count: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests;
