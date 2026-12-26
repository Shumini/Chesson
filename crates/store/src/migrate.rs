//! Brings a database file up to the current schema, without ever risking the data in it.
//!
//! All missing steps run in one transaction, so a failure at any of them, or a power cut, leaves the file exactly as
//! it was (FR-DAT-07). ADR 0013 has the reasons.

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{StoreError, backup};

/// The schema, one file of statements per version, from [`FIRST_VERSION`] on.
///
/// Until Chesson launches there is only the first. It is changed in place, and `FIRST_VERSION` goes up by one each time,
/// so that a library of a test version starts again.
// Tracked in #149: from the launch on, a step that is on `main` never changes.
pub(crate) const STEPS: &[&str] = &[include_str!("../migrations/0001_initial.sql")];

/// The version of a library that has been through the first step.
pub(crate) const FIRST_VERSION: usize = 7;

/// Marks a database as ours, in SQLite's `application_id`. Migration 1 sets it. The letters are `Chsn`.
const APPLICATION_ID: i64 = 0x4368_736e;

/// Notes that there is a token for Lichess in the keychain.
pub(crate) const HAS_TOKEN: &str = "lichess_token";

/// The settings that are about this computer and not about the player: whether the app stays offline (FR-DAT-08), and
/// that there is a token in the keychain, which could otherwise not be removed any more.
pub(crate) const OF_THIS_COMPUTER: [&str; 2] = ["offline", HAS_TOKEN];

/// Those that were ever set.
pub(crate) fn settings_of_this_computer(
    conn: &Connection,
) -> rusqlite::Result<Vec<(String, String)>> {
    conn.prepare("SELECT key, value FROM kv WHERE key IN (?1, ?2)")?
        .query_map(OF_THIS_COMPUTER, |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// The version of a library that has been through all these steps.
fn latest(steps: &[&str]) -> usize {
    FIRST_VERSION + steps.len() - 1
}

/// The version of the schema that the database has, 0 if there is nothing in it yet.
///
/// # Errors
/// Fails if the database holds something else than a Chesson library.
pub(crate) fn version(conn: &Connection) -> Result<usize, StoreError> {
    let pragma = |name| conn.pragma_query_value(None, name, |r| r.get::<_, i64>(0));
    let version = usize::try_from(pragma("user_version")?).map_err(|_| StoreError::NotAProfile)?;
    let ours = if version == 0 {
        // Nothing in it yet.
        !conn
            .prepare("SELECT 1 FROM sqlite_schema LIMIT 1")?
            .exists([])?
    } else {
        pragma("application_id")? == APPLICATION_ID
    };
    if ours {
        Ok(version)
    } else {
        Err(StoreError::NotAProfile)
    }
}

/// Whether this version of the app can bring a copy of a library up to date without losing what is in it.
pub(crate) fn check_version(conn: &Connection, steps: &[&str]) -> Result<(), StoreError> {
    let (found, supported) = (version(conn)?, latest(steps));
    if found == 0 {
        Err(StoreError::NotAProfile)
    } else if found < FIRST_VERSION {
        Err(StoreError::TooOld { found })
    } else if found > supported {
        Err(StoreError::TooNew { found, supported })
    } else {
        Ok(())
    }
}

/// Applies the steps that are missing. A library from before [`FIRST_VERSION`] starts again, empty. `path` is the database's file, or `None` in memory. A file that holds data
/// is copied to a `backups` folder beside it first.
pub(crate) fn migrate(
    conn: &mut Connection,
    path: Option<&Path>,
    steps: &[&str],
) -> Result<(), StoreError> {
    // Most opens have nothing to do, and needn't wait for a connection that is writing. The transaction makes both
    // reads see the same state.
    if version(&*conn.transaction()?)? == latest(steps) {
        return Ok(());
    }
    // Rebuilding a table needs the references to it left alone meanwhile. They are checked before the commit.
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let migrated = apply_missing(conn, path, steps);
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrated
}

fn apply_missing(
    conn: &mut Connection,
    path: Option<&Path>,
    steps: &[&str],
) -> Result<(), StoreError> {
    // The write lock comes first: another connection may be migrating the same file.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let from = version(&tx)?;
    let latest = latest(steps);
    if from > latest {
        return Err(StoreError::TooNew {
            found: from,
            supported: latest,
        });
    }
    if from == latest {
        return Ok(());
    }
    let backup = match path {
        Some(path) if from > 0 => Some(back_up(path, from)?),
        _ => None,
    };
    let apply = || {
        let kept = if (1..FIRST_VERSION).contains(&from) {
            clear(&tx)?
        } else {
            Vec::new()
        };
        for step in &steps[(from + 1).saturating_sub(FIRST_VERSION)..] {
            tx.execute_batch(step)?;
        }
        for (key, value) in kept {
            tx.execute("INSERT INTO kv (key, value) VALUES (?1, ?2)", (key, value))?;
        }
        if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
                Some("a row refers to one that is gone".to_owned()),
            ));
        }
        tx.pragma_update(
            None,
            "user_version",
            i64::try_from(latest).unwrap_or(i64::MAX),
        )
    };
    apply()
        .and_then(|()| tx.commit())
        .map_err(|reason| StoreError::Migration { reason, backup })
}

/// Removes everything from a library that a test version of the app made, for the current schema to take its place. The
/// player's games are in the backup, and can be imported again.
///
/// Returns the settings that go on.
fn clear(tx: &Transaction<'_>) -> rusqlite::Result<Vec<(String, String)>> {
    let kept = settings_of_this_computer(tx)?;
    // Indexes go with their tables. The tables of SQLite itself stay.
    let drop: Vec<String> = tx
        .prepare(
            "SELECT format('DROP %s \"%w\"', type, name) FROM sqlite_schema
             WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
             ORDER BY type DESC",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    tx.execute_batch(&drop.join(";"))?;
    Ok(kept)
}

/// Copies the database to `backups/<name>-v<version>.<extension>`. An older copy of the same version is replaced
/// once the new one is complete. The caller holds the write lock, so the copy is made over a second connection,
/// which only reads.
fn back_up(path: &Path, version: usize) -> Result<PathBuf, StoreError> {
    let folder = path.with_file_name("backups");
    fs::create_dir_all(&folder).map_err(StoreError::Backup)?;
    let part = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let name = format!(
        "{}-v{version}.{}",
        part(path.file_stem()),
        part(path.extension())
    );
    let backup = folder.join(name);
    backup::copy(&Connection::open(path)?, &backup, |_| Ok(())).map_err(|e| match e {
        StoreError::Damaged => e,
        StoreError::File(e) => StoreError::Backup(e),
        e => StoreError::Backup(std::io::Error::other(e)),
    })?;
    Ok(backup)
}
