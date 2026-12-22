//! Local storage. One SQLite file per profile, versioned by migrations that
//! only ever move forward, so upgrades never lose data.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::path::Path;

use chesson_core::ParsedGame;
use rusqlite::{Connection, OptionalExtension, params};
use rusqlite_migration::{M, Migrations};
use serde::Serialize;
use thiserror::Error;

/// Errors from the storage layer.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A query or the connection failed.
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    /// The schema could not be brought up to date.
    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![M::up(include_str!("../migrations/0001_initial.sql"))])
}

/// A game ready to be stored.
#[derive(Debug, Clone)]
pub struct NewGame<'a> {
    /// Where the game came from, e.g. `pgn`.
    pub source: &'a str,
    /// The game's identifier within its source. A game whose `source` and `source_id` are already stored
    /// is not stored again.
    pub source_id: &'a str,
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
    /// Open (creating if needed) and migrate the database at `path`.
    ///
    /// # Errors
    /// Fails if the file cannot be opened or a migration fails.
    // No busy timeout is set yet; needed before a second connection: https://github.com/Shumini/Chesson/issues/37
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::init(Connection::open(path)?)
    }

    /// An in-memory database, for tests and previews.
    ///
    /// # Errors
    /// Fails if SQLite cannot allocate the database or a migration fails.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, StoreError> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrations().to_latest(&mut conn)?;
        Ok(Self { conn })
    }

    /// Current schema version.
    ///
    /// # Errors
    /// Fails if the version cannot be read.
    pub fn schema_version(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    /// Insert a game and its position index in one transaction. Inserting the
    /// same `(source, source_id)` twice is a no-op that returns the existing id.
    /// The same game from two different sources is not detected yet:
    /// <https://github.com/Shumini/Chesson/issues/29>.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn insert_game(&mut self, game: &NewGame<'_>) -> Result<Inserted, StoreError> {
        let tx = self.conn.transaction()?;
        if let Some(id) = tx
            .query_row(
                "SELECT id FROM games WHERE source = ?1 AND source_id = ?2",
                params![game.source, game.source_id],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(Inserted::AlreadyPresent(id));
        }
        let p = game.parsed;
        let elo = |name: &str| p.header(name).and_then(|v| v.parse::<i64>().ok());
        let date = p
            .header("UTCDate")
            .or_else(|| p.header("Date"))
            .filter(|d| !d.contains('?'))
            .map(|d| d.replace('.', "-"));
        tx.execute(
            "INSERT INTO games (source, source_id, white, black, white_elo, black_elo, result, time_control, played_on, eco, start_fen, pgn, ply_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                game.source,
                game.source_id,
                p.header("White").unwrap_or("?"),
                p.header("Black").unwrap_or("?"),
                elo("WhiteElo"),
                elo("BlackElo"),
                p.result,
                p.header("TimeControl"),
                date,
                p.header("ECO"),
                p.start_fen,
                game.pgn,
                i64::try_from(p.moves.len()).unwrap_or(i64::MAX),
            ],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO game_positions (game_id, ply, key) VALUES (?1, ?2, ?3)",
            )?;
            // Ply 0 is the start position, so games can be found from it too.
            let keys = std::iter::once(p.start_key).chain(p.moves.iter().map(|m| m.key_after));
            for (ply, key) in keys.enumerate() {
                // SQLite integers are signed; store the key's bits unchanged.
                stmt.execute(params![
                    id,
                    i64::try_from(ply).unwrap_or(i64::MAX),
                    i64::from_ne_bytes(key.to_ne_bytes())
                ])?;
            }
        }
        tx.commit()?;
        Ok(Inserted::New(id))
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

    /// Ids of games that reached the position with this Zobrist key.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn games_reaching(&self, key: u64) -> Result<Vec<i64>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT game_id FROM game_positions WHERE key = ?1 ORDER BY game_id",
        )?;
        let rows = stmt.query_map([i64::from_ne_bytes(key.to_ne_bytes())], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chesson_core::{PgnGames, position_key};

    fn parse(pgn: &str) -> ParsedGame {
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        game.parse().unwrap()
    }

    const PGN: &str = "[White \"Alice\"]\n[Black \"Bob\"]\n[WhiteElo \"1500\"]\n[Date \"2026.12.01\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 Nc6 1-0\n";

    #[test]
    fn migrations_are_valid() {
        migrations().validate().unwrap();
        assert_eq!(
            Store::open_in_memory().unwrap().schema_version().unwrap(),
            1
        );
    }

    // Verifies: FR-IMP-08
    #[test]
    fn insert_is_idempotent_and_indexed() {
        let mut store = Store::open_in_memory().unwrap();
        let parsed = parse(PGN);
        let g = NewGame {
            source: "pgn",
            source_id: "abc",
            pgn: PGN,
            parsed: &parsed,
        };
        let Inserted::New(id) = store.insert_game(&g).unwrap() else {
            panic!("expected new")
        };
        assert_eq!(store.insert_game(&g).unwrap(), Inserted::AlreadyPresent(id));

        let games = store.recent_games(10).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].white_elo, Some(1500));
        assert_eq!(games[0].played_on.as_deref(), Some("2026-12-01"));

        let key = position_key(&parsed.fen_at(4).unwrap()).unwrap();
        assert_eq!(store.games_reaching(key).unwrap(), vec![id]);
    }

    #[test]
    fn start_positions_are_indexed() {
        let mut store = Store::open_in_memory().unwrap();
        let standard = parse(PGN);
        let from_fen_pgn = "[FEN \"4k3/8/8/8/8/8/8/4K2R w K - 0 1\"]\n[SetUp \"1\"]\n\n1. O-O *\n";
        let from_fen = parse(from_fen_pgn);
        let empty_pgn = "[Event \"No moves\"]\n\n*\n";
        let empty = parse(empty_pgn);
        let mut insert = |source_id, pgn, parsed| {
            let g = NewGame {
                source: "pgn",
                source_id,
                pgn,
                parsed,
            };
            let Inserted::New(id) = store.insert_game(&g).unwrap() else {
                panic!("expected new")
            };
            id
        };
        let standard_id = insert("standard", PGN, &standard);
        let fen_id = insert("fen", from_fen_pgn, &from_fen);
        let empty_id = insert("empty", empty_pgn, &empty);

        let start = position_key(chesson_core::STARTING_FEN).unwrap();
        assert_eq!(
            store.games_reaching(start).unwrap(),
            vec![standard_id, empty_id]
        );
        let custom = position_key(&from_fen.start_fen).unwrap();
        assert_eq!(store.games_reaching(custom).unwrap(), vec![fen_id]);
    }

    #[test]
    fn opens_a_file_twice_without_remigrating() {
        let dir = std::env::temp_dir().join(format!("chesson-store-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.sqlite");
        drop(Store::open(&path).unwrap());
        assert_eq!(Store::open(&path).unwrap().schema_version().unwrap(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
