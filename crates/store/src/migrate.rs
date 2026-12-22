//! Brings a database file up to the current schema, without ever risking the data in it.
//!
//! All missing steps run in one transaction, so a failure at any of them, or a power cut, leaves the file exactly as
//! it was (FR-DAT-07). ADR 0013 has the reasons.

use std::{
    fs,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, TransactionBehavior};

use crate::StoreError;

/// The schema, one step per version. Steps are only ever added: a released step is never changed.
pub(crate) const STEPS: &[&str] = &[include_str!("../migrations/0001_initial.sql")];

/// The number of steps the database has been through.
pub(crate) fn version(conn: &Connection) -> Result<usize, StoreError> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    usize::try_from(version).map_err(|_| StoreError::NotAProfile)
}

/// Applies the steps that are missing. `path` is the database's file, or `None` in memory. A file that holds data
/// is copied to a `backups` folder beside it first.
pub(crate) fn migrate(
    conn: &mut Connection,
    path: Option<&Path>,
    steps: &[&str],
) -> Result<(), StoreError> {
    let from = version(conn)?;
    if from > steps.len() {
        return Err(StoreError::TooNew {
            found: from,
            supported: steps.len(),
        });
    }
    if from == steps.len() {
        return Ok(());
    }
    if from == 0 && !is_empty(conn)? {
        return Err(StoreError::NotAProfile);
    }
    let backup = match path {
        Some(path) if from > 0 => Some(back_up(conn, path, from)?),
        _ => None,
    };
    // Rebuilding a table needs the references to it left alone meanwhile. They are checked before the commit.
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let migrated = apply(conn, steps);
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrated.map_err(|reason| StoreError::Migration { reason, backup })
}

fn apply(conn: &mut Connection, steps: &[&str]) -> rusqlite::Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Read again: another connection may have migrated the file while this one waited for the lock.
    let done: u32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for step in steps.iter().skip(done as usize) {
        tx.execute_batch(step)?;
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
        u32::try_from(steps.len()).unwrap_or(u32::MAX).max(done),
    )?;
    tx.commit()
}

fn is_empty(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(!conn
        .prepare("SELECT 1 FROM sqlite_schema LIMIT 1")?
        .exists([])?)
}

/// Copies the database to `backups/<name>-v<version>.<extension>`. An older copy of the same version is replaced
/// once the new one is complete.
fn back_up(conn: &Connection, path: &Path, version: usize) -> Result<PathBuf, StoreError> {
    let folder = path.with_file_name("backups");
    fs::create_dir_all(&folder).map_err(StoreError::Backup)?;
    let part =
        |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let name = format!(
        "{}-v{version}.{}",
        part(path.file_stem()),
        part(path.extension())
    );
    let backup = folder.join(&name);
    let unfinished = folder.join(format!("{name}.part"));
    match fs::remove_file(&unfinished) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(StoreError::Backup(e)),
        _ => {}
    }
    let target = unfinished.to_str().ok_or_else(|| {
        StoreError::Backup(std::io::Error::other("the folder's name is not valid text"))
    })?;
    conn.execute("VACUUM INTO ?1", [target])?;
    fs::rename(&unfinished, &backup).map_err(StoreError::Backup)?;
    Ok(backup)
}
