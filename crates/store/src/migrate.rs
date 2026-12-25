//! Brings a database file up to the current schema, without ever risking the data in it.
//!
//! All missing steps run in one transaction, so a failure at any of them, or a power cut, leaves the file exactly as
//! it was (FR-DAT-07). ADR 0013 has the reasons.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::StoreError;

mod version_1;

/// What brings a library from one version to the next.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    /// Statements, from a file in `migrations`.
    Sql(&'static str),
    /// For what SQL alone can't do.
    Rust(fn(&Transaction<'_>) -> rusqlite::Result<()>),
}

/// The schema, one step per version. Steps are only ever added: one that is on `main` is never changed, because
/// libraries went through it. A test compares the files with their checksums.
pub(crate) const STEPS: &[Step] = &[
    Step::Sql(version_1::SCHEMA),
    Step::Rust(version_1::complete),
];

/// Marks a database as ours, in SQLite's `application_id`. Migration 1 sets it. The letters are `Chsn`.
const APPLICATION_ID: i64 = 0x4368_736e;

/// The number of steps the database has been through.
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

/// Applies the steps that are missing. `path` is the database's file, or `None` in memory. A file that holds data
/// is copied to a `backups` folder beside it first.
pub(crate) fn migrate(
    conn: &mut Connection,
    path: Option<&Path>,
    steps: &[Step],
) -> Result<(), StoreError> {
    // Most opens have nothing to do, and needn't wait for a connection that is writing. The transaction makes both
    // reads see the same state.
    if version(&*conn.transaction()?)? == steps.len() {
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
    steps: &[Step],
) -> Result<(), StoreError> {
    // The write lock comes first: another connection may be migrating the same file.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let from = version(&tx)?;
    if from > steps.len() {
        return Err(StoreError::TooNew {
            found: from,
            supported: steps.len(),
        });
    }
    if from == steps.len() {
        return Ok(());
    }
    if from == 1 {
        version_1::check(&tx)?;
    }
    let backup = match path {
        Some(path) if from > 0 => Some(back_up(path, from)?),
        _ => None,
    };
    let apply = || {
        for step in &steps[from..] {
            match step {
                Step::Sql(sql) => tx.execute_batch(sql)?,
                Step::Rust(run) => run(&tx)?,
            }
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
            i64::try_from(steps.len()).unwrap_or(i64::MAX),
        )
    };
    apply()
        .and_then(|()| tx.commit())
        .map_err(|reason| StoreError::Migration { reason, backup })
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
    let backup = folder.join(&name);
    let unfinished = folder.join(format!("{name}.part"));
    match fs::remove_file(&unfinished) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(StoreError::Backup(e)),
        _ => {}
    }
    let target = unfinished.to_str().ok_or_else(|| {
        StoreError::Backup(io::Error::other("the folder's name is not valid text"))
    })?;
    let copied = Connection::open(path).and_then(|conn| conn.execute("VACUUM INTO ?1", [target]));
    copied.map_err(|e| StoreError::Backup(io::Error::other(e)))?;
    fs::rename(&unfinished, &backup).map_err(StoreError::Backup)?;
    Ok(backup)
}
