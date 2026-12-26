//! Local storage. One SQLite file per profile, versioned by migrations that
//! only ever move forward, so upgrades never lose data.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod accounts;
mod analyses;
mod backup;
mod edit;
mod export;
mod first_start;
mod games;
mod identity;
mod jobs;
mod last_review;
mod migrate;
mod mistakes;
mod names;
mod open_analysis;
mod plans;
mod puzzles;
mod review_queue;
mod reviews;
mod settings;

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use chesson_core::{ParsedGame, Speed};
use chesson_identity::NAME;
use chesson_training::rating::RatingError;
use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior, params,
};
use thiserror::Error;

pub use accounts::Account;
pub use analyses::{ANALYSIS, AnalysisKey, StoredGame};
pub use backup::{
    Contents, back_up, check, contents, copy_library, empty, holds_nothing, local_time,
    rescue_games, seal, unpack,
};
pub use games::{
    GameCounts, GameFilter, GamePage, GameQuery, GameSort, GameSummary, Outcome, OutcomeCounts,
    PACES, Side, SpeedCount, TimeCounts,
};
use identity::Identity;
pub use identity::plain_name;
pub use jobs::SavedJob;
pub use mistakes::{OwnMistake, OwnMistakes};
pub use names::MyNames;
pub use open_analysis::OpenAnalysis;
pub use plans::{Plan, PlanTask, TaskResult};
pub use puzzles::{PuzzleAttempt, PuzzleHistory, RatedAttempt, RatedPuzzle, ThemeResults};
pub use review_queue::{Candidate, Draft, Look, OpenReview, Selection};
pub use reviews::{Effort, MadeWith, Pass, Search, StoredReview};

/// How long a connection waits for another one to finish writing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Errors from the storage layer.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A query or the connection failed.
    #[error("database error: {0}")]
    Sql(rusqlite::Error),
    /// There is no room to store more. Nothing was half written.
    #[error("the disk is full. Free some space and try again.")]
    DiskFull,
    /// The schema could not be brought up to date. The database is as it was before.
    #[error(
        "the library could not be updated for this version of {NAME}, and was left as it was: {reason}"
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
        "the library was made by a newer version of {NAME} (format {found}, this version reads up to {supported})"
    )]
    TooNew {
        /// The database's schema version.
        found: usize,
        /// The newest schema version this build knows.
        supported: usize,
    },
    /// A test version of the app wrote this copy, whose format no version reads any more (ADR 0013).
    #[error(
        "this was made by an older test version of {NAME} (format {found}), which this version can't read any more"
    )]
    TooOld {
        /// The database's schema version.
        found: usize,
    },
    /// The file is a database, but not one of ours.
    #[error("the file is not a {NAME} library")]
    NotAProfile,
    /// Parts of the file can't be read, or make no sense.
    #[error("the library is damaged")]
    Damaged,
    /// Another program has the library open, so that its file can't be replaced.
    #[error("the library is in use by another program")]
    InUse,
    /// There is no library where one should be.
    #[error("the library is missing")]
    Missing,
    /// A copy of the library, or the file with the games of a damaged one, can't be read or written.
    #[error("the file can't be read or written: {0}")]
    File(std::io::Error),
    /// An analysis can't be stored as a game.
    #[error("the analysis can't be saved: {0}")]
    Analysis(#[from] chesson_core::CoreError),
    /// A puzzle has a rating that no puzzle can have, or the library a rating that no player can have.
    #[error("a puzzle rating is out of range: {0}")]
    Rating(#[from] RatingError),
}

/// Whether the drive gave back less of the file than there is, or an error (NFR-REL-08).
fn is_unreadable(e: &rusqlite::Error) -> bool {
    use rusqlite::ffi;
    const UNREADABLE: [i32; 4] = [
        ffi::SQLITE_IOERR_READ,
        ffi::SQLITE_IOERR_SHORT_READ,
        ffi::SQLITE_IOERR_CORRUPTFS,
        ffi::SQLITE_IOERR_DATA,
    ];
    e.sqlite_error()
        .is_some_and(|e| UNREADABLE.contains(&e.extended_code.get()))
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => Self::DiskFull,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::Damaged,
            _ if is_unreadable(&e) => Self::Damaged,
            _ => Self::Sql(e),
        }
    }
}

/// A game ready to be stored.
#[derive(Debug, Clone)]
pub struct NewGame<'a> {
    /// Where the game came from: [`BY_HAND`], or the site whose account it was fetched from.
    pub source: &'a str,
    /// The game's PGN text, stored as given.
    pub pgn: &'a str,
    /// The game as `chesson-core` read it.
    pub parsed: &'a ParsedGame,
}

/// The [`source`](NewGame::source) of games the player imports themselves, from a file or pasted text.
pub const BY_HAND: &str = "pgn";

/// Outcome of inserting a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inserted {
    /// The game was stored under this new row id.
    New(i64),
    /// An unfinished copy was stored under this row id. It now has the new moves and result.
    Continued(i64),
    /// The game was already stored, under this row id.
    AlreadyPresent(i64),
    /// The player deleted this game, so fetching it from their account again leaves it out.
    LeftOut,
}

/// How many bytes the database at `path` takes up, with the changes that SQLite keeps in a file beside it for a while.
///
/// # Errors
/// Fails if the database can't be found or read.
pub fn size_on_disk(path: &Path) -> std::io::Result<u64> {
    let mut waiting = path.as_os_str().to_owned();
    waiting.push("-wal");
    let waiting = std::fs::metadata(waiting).map_or(0, |file| file.len());
    Ok(std::fs::metadata(path)?.len() + waiting)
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
        Self::open_with_backups(path, &path.with_file_name("backups"))
    }

    /// The same, with another folder for that copy.
    ///
    /// # Errors
    /// Fails like [`open`](Self::open).
    pub fn open_with_backups(path: &Path, backups: &Path) -> Result<Self, StoreError> {
        Self::init(
            Connection::open(path)?,
            Some((path, backups)),
            migrate::STEPS,
        )
    }

    /// An in-memory database, for tests and previews.
    ///
    /// # Errors
    /// Fails if SQLite cannot allocate the database or a migration fails.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?, None, migrate::STEPS)
    }

    /// Every connection is set up here. `file` is the database's, and the folder for the copy before a migration.
    fn init(
        mut conn: Connection,
        file: Option<(&Path, &Path)>,
        steps: &[&str],
    ) -> Result<Self, StoreError> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        games::add_functions(&conn)?;
        // First, so that a file that isn't ours is refused before anything in it changes.
        migrate::migrate(&mut conn, file, steps)?;
        use_wal(&conn)?;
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

    /// A number that is another one after something else than this has written to the library, such as another thread. Quick
    /// to ask.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn writes_of_others(&self) -> Result<i64, StoreError> {
        let mut version = self.conn.prepare_cached("PRAGMA data_version")?;
        Ok(version.query_row([], |row| row.get(0))?)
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
        if game.source == BY_HAND
            && let Some(key) = export::analysis_key(p)
        {
            return Self::insert_analysis(tx, game, key);
        }
        let identity = Identity::of(p);
        edit::forget_same(tx, &identity)?;
        let same = Self::find_same(tx, &identity)?;
        if game.source == BY_HAND {
            edit::want_again(tx, &identity)?;
        } else {
            let is_there = match same {
                Some(id) => !edit::is_deleted(tx, id)?,
                None => false,
            };
            if !is_there && edit::was_deleted(tx, &identity)? {
                return Ok(Inserted::LeftOut);
            }
        }
        if let Some(id) = same {
            // The player deleted this game a moment ago and now imports it again.
            let restored = edit::restore(tx, id)?;
            if Self::continues(tx, id, p)? {
                if let Some(finished) = Self::find_same_content(tx, &identity, Some(id))? {
                    // The whole game was stored from another copy, before anything linked it to this one.
                    tx.prepare_cached(
                        "UPDATE games SET excluded = 1
                         WHERE id = ?1 AND (SELECT excluded FROM games WHERE id = ?2)",
                    )?
                    .execute([finished, id])?;
                    Self::remove_copy(tx, id, finished)?;
                    Self::complete(tx, finished, p, &identity)?;
                    return Ok(if edit::restore(tx, finished)? {
                        Inserted::New(finished)
                    } else {
                        Inserted::AlreadyPresent(finished)
                    });
                }
                Self::write_game(tx, Some(id), game, &identity)?;
                return Ok(if restored {
                    Inserted::New(id)
                } else {
                    Inserted::Continued(id)
                });
            }
            Self::complete(tx, id, p, &identity)?;
            return Ok(if restored {
                Inserted::New(id)
            } else {
                Inserted::AlreadyPresent(id)
            });
        }
        Ok(Inserted::New(Self::write_game(tx, None, game, &identity)?))
    }

    /// Writes a game and its positions, as a new one or over the game with this id, which keeps what the new copy
    /// doesn't know. Its PGN text stays too unless the copy has more moves. Returns the game's id.
    fn write_game(
        tx: &Transaction<'_>,
        id: Option<i64>,
        game: &NewGame<'_>,
        identity: &Identity,
    ) -> Result<i64, StoreError> {
        let p = game.parsed;
        if let Some(id) = id {
            // What an engine made of the game before it got more moves is out of date.
            for table in ["reviews", "review_drafts"] {
                tx.prepare_cached(&format!("DELETE FROM {table} WHERE game_id = ?1"))?
                    .execute([id])?;
            }
        }
        let elo = |name: &str| p.header(name).and_then(|v| v.parse::<i64>().ok());
        let opening = chesson_core::theory(p.keys()).opening;
        let id: i64 = tx
            .prepare_cached(
                "INSERT INTO games (id, source, site_id, content_key, white, black, white_elo, black_elo, result, time_control, speed, played_on, started_at, eco, opening, start_fen, pgn, ply_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                 ON CONFLICT (id) DO UPDATE SET
                    source = excluded.source, site_id = coalesce(excluded.site_id, site_id),
                    content_key = excluded.content_key,
                    white = coalesce(nullif(excluded.white, '?'), white),
                    black = coalesce(nullif(excluded.black, '?'), black),
                    white_elo = coalesce(excluded.white_elo, white_elo),
                    black_elo = coalesce(excluded.black_elo, black_elo), result = excluded.result,
                    time_control = coalesce(excluded.time_control, time_control),
                    speed = coalesce(excluded.speed, speed),
                    played_on = coalesce(excluded.played_on, played_on),
                    started_at = coalesce(excluded.started_at, started_at),
                    eco = excluded.eco, opening = excluded.opening,
                    pgn = CASE WHEN excluded.ply_count > ply_count THEN excluded.pgn ELSE pgn END,
                    ply_count = excluded.ply_count
                 RETURNING id",
            )?
            .query_row(
                params![
                    id,
                    game.source,
                    identity.site_id,
                    identity.content_key,
                    identity::player(p, "White"),
                    identity::player(p, "Black"),
                    elo("WhiteElo"),
                    elo("BlackElo"),
                    p.result,
                    p.header("TimeControl"),
                    p.speed().map(Speed::as_str),
                    identity::played_on(p),
                    identity.started_at,
                    opening.map(|opening| opening.eco),
                    opening.map(|opening| opening.name),
                    p.start_fen,
                    game.pgn,
                    i64::try_from(p.moves.len()).unwrap_or(i64::MAX),
                ],
                |r| r.get(0),
            )?;
        let mut stmt = tx.prepare_cached(
            "INSERT INTO game_positions (game_id, ply, key, clock_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT DO UPDATE SET clock_ms = coalesce(excluded.clock_ms, clock_ms)",
        )?;
        for (ply, (key, clock_ms)) in positions(p).enumerate() {
            stmt.execute(params![
                id,
                i64::try_from(ply).unwrap_or(i64::MAX),
                key,
                clock_ms
            ])?;
        }
        Ok(id)
    }

    /// Whether the stored game has no result yet, and this one goes on from its last move or ends it.
    fn continues(tx: &Transaction<'_>, id: i64, game: &ParsedGame) -> Result<bool, StoreError> {
        let result: String = tx
            .prepare_cached("SELECT result FROM games WHERE id = ?1")?
            .query_row([id], |r| r.get(0))?;
        if result != "*" {
            return Ok(false);
        }
        let stored: Vec<i64> = tx
            .prepare_cached("SELECT key FROM game_positions WHERE game_id = ?1 ORDER BY ply")?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let adds = game.moves.len() + 1 > stored.len() || game.result != "*";
        let mut keys = positions(game).map(|(key, _)| key);
        Ok(adds && stored.into_iter().all(|key| keys.next() == Some(key)))
    }

    /// Adds to a stored game what only this copy of it knows: its id and start time, which tell it apart from
    /// others from now on, and its clocks.
    fn complete(
        tx: &Transaction<'_>,
        id: i64,
        game: &ParsedGame,
        identity: &Identity,
    ) -> Result<(), StoreError> {
        tx.prepare_cached(
            "UPDATE games SET site_id = coalesce(site_id, ?2), started_at = coalesce(started_at, ?3)
             WHERE id = ?1 AND (site_id IS NULL OR started_at IS NULL)",
        )?
        .execute(params![id, identity.site_id, identity.started_at])?;
        if game.moves.iter().all(|ply| ply.clock_ms.is_none()) {
            return Ok(());
        }
        let lacks_clocks = tx
            .prepare_cached(
                "SELECT 1 FROM games WHERE id = ?1 AND content_key = ?2 AND NOT EXISTS
                 (SELECT 1 FROM game_positions WHERE game_id = ?1 AND clock_ms IS NOT NULL)",
            )?
            .exists(params![id, identity.content_key])?;
        if lacks_clocks {
            tx.prepare_cached(
                "UPDATE games SET time_control = coalesce(?2, time_control), speed = coalesce(?3, speed)
                 WHERE id = ?1",
            )?
            .execute(params![
                id,
                game.header("TimeControl"),
                game.speed().map(Speed::as_str)
            ])?;
            let mut stmt = tx.prepare_cached(
                "UPDATE game_positions SET clock_ms = ?3 WHERE game_id = ?1 AND ply = ?2",
            )?;
            for (ply, (_, clock_ms)) in positions(game).enumerate() {
                stmt.execute(params![
                    id,
                    i64::try_from(ply).unwrap_or(i64::MAX),
                    clock_ms
                ])?;
            }
        }
        Ok(())
    }

    /// Removes one of two copies of a game. The one that is kept takes its place.
    fn remove_copy(tx: &Transaction<'_>, id: i64, kept: i64) -> Result<(), StoreError> {
        plans::replace_game(tx, id, kept)?;
        tx.prepare_cached("DELETE FROM games WHERE id = ?1")?
            .execute([id])?;
        last_review::replace(tx, id, kept)
    }

    /// The stored game that is the same as this one, if any. A deleted one only if there is no other.
    fn find_same(tx: &Transaction<'_>, game: &Identity) -> Result<Option<i64>, StoreError> {
        if let Some(site_id) = &game.site_id {
            let same: Option<(i64, bool)> = tx
                .prepare_cached("SELECT id, deleted_at IS NOT NULL FROM games WHERE site_id = ?1")?
                .query_row([site_id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            if let Some((id, deleted)) = same {
                if deleted
                    && let Some(kept) = Self::find_same_content(tx, game, Some(id))?
                    && !edit::is_deleted(tx, kept)?
                {
                    // The player deleted one of two copies. The one they kept takes over the id at the site.
                    Self::remove_copy(tx, id, kept)?;
                    return Ok(Some(kept));
                }
                return Ok(Some(id));
            }
        }
        Self::find_same_content(tx, game, None)
    }

    /// The stored game with the same content that nothing tells apart from this one, rather one that isn't
    /// deleted. Leaves out the game `except`.
    fn find_same_content(
        tx: &Transaction<'_>,
        game: &Identity,
        except: Option<i64>,
    ) -> Result<Option<i64>, StoreError> {
        // Two games with ids were already compared by them.
        let sql = if game.site_id.is_some() {
            "SELECT id FROM games WHERE content_key = ?1 AND site_id IS NULL AND id IS NOT ?3
             AND (started_at IS NULL OR ?2 IS NULL OR started_at = ?2)
             ORDER BY deleted_at IS NOT NULL, started_at IS ?2 DESC, id LIMIT 1"
        } else {
            "SELECT id FROM games WHERE content_key = ?1 AND id IS NOT ?3
             AND (started_at IS NULL OR ?2 IS NULL OR started_at = ?2)
             ORDER BY deleted_at IS NOT NULL, started_at IS ?2 DESC, id LIMIT 1"
        };
        Ok(tx
            .prepare_cached(sql)?
            .query_row(params![game.content_key, game.started_at, except], |r| {
                r.get(0)
            })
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
}

/// Key and clock of each position of the main line, as SQLite stores them. Position 0 is the start position, so games
/// can be found from it too, once positions can be searched.
fn positions(game: &ParsedGame) -> impl Iterator<Item = (i64, Option<i64>)> + '_ {
    let start = std::iter::once((game.start_key.cast_signed(), None));
    start.chain(game.moves.iter().map(|ply| {
        let clock = ply.clock_ms.and_then(|ms| i64::try_from(ms).ok());
        (ply.key_after.cast_signed(), clock)
    }))
}

/// Switches the file to a write-ahead log, which lets reads go on during a write. SQLite doesn't wait for other
/// connections here, whatever the busy timeout says.
fn use_wal(conn: &Connection) -> rusqlite::Result<()> {
    let started = Instant::now();
    loop {
        match conn.pragma_update(None, "journal_mode", "WAL") {
            Err(e)
                if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
                    && started.elapsed() < BUSY_TIMEOUT =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests;
