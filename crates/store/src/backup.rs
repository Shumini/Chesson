//! Copies of a library: making one, looking into one, and making a library of one (FR-DAT-03, FR-DAT-04).
//!
//! These work on files, not on an open [`Store`], because a damaged library can't be opened. Where the files are and
//! which of them are kept is up to `chesson-backup`.

use std::{
    ffi::OsString,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, ErrorCode, OpenFlags, params};

use crate::{BUSY_TIMEOUT, Store, StoreError, migrate, settings};

/// When a copy was made, in milliseconds of Unix time. Only copies have this setting and the next.
const MADE_AT: &str = "backup_made_at";
/// By which version of the app.
const MADE_BY: &str = "backup_made_by";

/// What every SQLite file begins with.
const HEADER: &[u8; 16] = b"SQLite format 3\0";

/// How many games in a row can be damaged before [`rescue_games`] gives up.
const GIVE_UP_AFTER: u32 = 100_000;

/// What the player is told about a copy before they restore it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// When it was made, in milliseconds of Unix time. `None` for a library that wasn't made as a copy.
    pub made_at: Option<i64>,
    /// The version of the app that made it.
    pub app_version: Option<String>,
    /// How many games it has.
    pub games: u32,
}

/// Copies the library to the file `to`, as it is at one moment, whatever else reads or writes it meanwhile. A file that
/// is there is replaced once the copy is complete and was read through. `now` is in milliseconds of Unix time.
///
/// # Errors
/// Fails if the library can't be read or is damaged, or if the copy can't be written.
pub fn back_up(library: &Path, to: &Path, app_version: &str, now: i64) -> Result<(), StoreError> {
    copy(&open(library)?, to, |copy| sign(copy, app_version, now))
}

/// Copies the library to the file `to`, for it to go on there. Nothing else may use it meanwhile.
///
/// # Errors
/// Fails if the library can't be read or is damaged, or if the copy can't be written. Then there is no file `to`.
pub fn copy_library(library: &Path, to: &Path) -> Result<(), StoreError> {
    copy(&open(library)?, to, |_| Ok(()))
}

/// What is in a backup, or in any other library that isn't open.
///
/// # Errors
/// Fails if this version of the app can't restore it: [`StoreError::TooNew`], [`StoreError::TooOld`],
/// [`StoreError::NotAProfile`] or [`StoreError::Damaged`].
pub fn contents(backup: &Path) -> Result<Contents, StoreError> {
    contents_with(backup, migrate::STEPS)
}

fn contents_with(backup: &Path, steps: &[&str]) -> Result<Contents, StoreError> {
    let conn = open_to_read(backup)?;
    migrate::check_version(&conn, steps)?;
    let made_at = settings::setting(&conn, MADE_AT)?;
    Ok(Contents {
        made_at: made_at.and_then(|at| at.parse().ok()),
        app_version: settings::setting(&conn, MADE_BY)?,
        games: game_count(&conn)?,
    })
}

impl Store {
    /// How many games there are.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn game_count(&self) -> Result<u32, StoreError> {
        Ok(game_count(&self.conn)?)
    }
}

fn game_count(conn: &Connection) -> rusqlite::Result<u32> {
    let sql = "SELECT count(*) FROM games WHERE deleted_at IS NULL";
    conn.query_row(sql, [], |row| row.get(0))
}

/// Makes a library of a backup, in the file `to`. It keeps what belongs to this computer and not to the player's data,
/// as `current` has it: whether the app is offline, and whether there is a token in the keychain.
///
/// # Errors
/// Fails like [`contents`], or if the library can't be written. Then there is no file `to`.
pub fn unpack(backup: &Path, to: &Path, current: &Path) -> Result<(), StoreError> {
    let backup = open_to_read(backup)?;
    migrate::check_version(&backup, migrate::STEPS)?;
    copy(&backup, to, |library| {
        library.execute(
            "DELETE FROM kv WHERE key IN (?1, ?2)",
            params![MADE_AT, MADE_BY],
        )?;
        keep_settings(library, current)
    })
}

/// Makes a new library in the file `to`, with nothing but what [`unpack`] keeps as well.
///
/// # Errors
/// Fails if the library can't be written. Then there is no file `to`.
pub fn empty(to: &Path, current: &Path) -> Result<(), StoreError> {
    copy(&Store::open_in_memory()?.conn, to, |library| {
        keep_settings(library, current)
    })
}

/// Copies the settings of this computer. If `current` can't be read, those of the copy stay. Then it isn't known either
/// whether there is a token, so the app has to look for one.
fn keep_settings(library: &Connection, current: &Path) -> Result<(), StoreError> {
    let kept = open(current)
        .and_then(|conn| migrate::settings_of_this_computer(&conn).map_err(StoreError::from));
    let kept = match kept {
        Ok(kept) => {
            for name in migrate::OF_THIS_COMPUTER {
                library.execute("DELETE FROM kv WHERE key = ?1", [name])?;
            }
            kept
        }
        Err(_) => vec![(migrate::HAS_TOKEN.to_owned(), "1".to_owned())],
    };
    for (name, value) in kept {
        library.execute(
            "INSERT OR REPLACE INTO kv (key, value) VALUES (?1, ?2)",
            (name, value),
        )?;
    }
    Ok(())
}

/// Turns the library itself into a backup: one file, with nothing beside it. Nothing else may have it open.
///
/// # Errors
/// Fails if it is damaged, or with [`StoreError::InUse`]. Then it is still a library.
pub fn seal(library: &Path, app_version: &str, now: i64) -> Result<(), StoreError> {
    let conn = open(library)?;
    migrate::check_version(&conn, migrate::STEPS)?;
    read_through(&conn)?;
    let sealed = sign(&conn, app_version, now).and_then(|()| {
        let mode = conn.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
        Ok::<String, StoreError>(mode)
    });
    match sealed {
        Ok(mode) if mode == "delete" => conn.close().map_err(|(_, e)| e.into()),
        Err(StoreError::Sql(e)) if e.sqlite_error_code() != Some(ErrorCode::DatabaseBusy) => {
            Err(e.into())
        }
        Ok(_) | Err(StoreError::Sql(_)) => Err(StoreError::InUse),
        Err(e) => Err(e),
    }
}

/// Reads the whole library and looks for damage (NFR-REL-08). Takes a few seconds for a gigabyte.
///
/// # Errors
/// Fails with [`StoreError::Damaged`] if there is any.
pub fn check(library: &Path) -> Result<(), StoreError> {
    read_through(&open(library)?)
}

/// Whether the player has done nothing yet that a backup would be for.
///
/// # Errors
/// Fails if the library can't be read.
pub fn holds_nothing(library: &Path) -> Result<bool, StoreError> {
    Ok(open(library)?.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM games) AND NOT EXISTS (SELECT 1 FROM puzzle_attempts)
            AND NOT EXISTS (SELECT 1 FROM accounts)",
        [],
        |row| row.get(0),
    )?)
}

/// Hands over the PGN text of every game that can still be read in a damaged library, and says how many there were.
///
/// # Errors
/// Fails if nothing can be read, or if `write` fails.
pub fn rescue_games(
    library: &Path,
    mut write: impl FnMut(&str) -> io::Result<()>,
) -> Result<u32, StoreError> {
    let conn = open(library)?;
    let mut next = conn.prepare("SELECT min(id) FROM games WHERE id > ?1")?;
    let mut game = conn.prepare("SELECT pgn FROM games WHERE id = ?1 AND deleted_at IS NULL")?;
    // The last one is found from the other end of the table, which may be all that is damaged.
    let last = conn.query_row("SELECT max(id) FROM games", [], |row| row.get(0));
    let last = last.unwrap_or(Some(i64::MAX)).unwrap_or(0);
    let (mut id, mut rescued, mut damaged) = (0_i64, 0, 0);
    while id < last && damaged < GIVE_UP_AFTER {
        match next.query_row([id], |row| row.get(0)) {
            Ok(Some(next)) => id = next,
            Ok(None) => break,
            // Where the way to the next game is damaged, each number is tried.
            Err(_) => (id, damaged) = (id + 1, damaged + 1),
        }
        match game.query_row([id], |row| row.get::<_, String>(0)) {
            Ok(pgn) => {
                write(&pgn).map_err(file_error)?;
                (rescued, damaged) = (rescued + 1, 0);
            }
            // Deleted by the player, or never there.
            Err(rusqlite::Error::QueryReturnedNoRows) => {}
            Err(_) => damaged += 1,
        }
    }
    if rescued == 0 && damaged > 0 {
        return Err(StoreError::Damaged);
    }
    Ok(rescued)
}

/// The date and time at this moment where the player is, as in `2026-12-26-093015`. SQLite knows the time zone.
///
/// # Errors
/// Fails if SQLite can't tell.
pub fn local_time(now: i64) -> Result<String, StoreError> {
    let sql = "SELECT strftime('%Y-%m-%d-%H%M%S', ?1 / 1000, 'unixepoch', 'localtime')";
    Ok(Connection::open_in_memory()?.query_row(sql, [now], |row| row.get(0))?)
}

/// Copies a whole database, as it is at one moment, to the file `to`. `change` can change the copy before it gets that
/// name, so that no half-made copy ever has it.
pub(crate) fn copy(
    from: &Connection,
    to: &Path,
    change: impl FnOnce(&Connection) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let unfinished = beside(to, ".part");
    let copied = remove(&unfinished)
        .map_err(file_error)
        .and_then(|()| copy_to(from, &unfinished, change))
        .and_then(|()| fs::rename(&unfinished, to).map_err(file_error));
    if copied.is_err() {
        // What can't be removed now is replaced by the next copy.
        let _ = remove(&unfinished);
    }
    copied
}

fn copy_to(
    from: &Connection,
    to: &Path,
    change: impl FnOnce(&Connection) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let target = to
        .to_str()
        .ok_or_else(|| file_error(io::Error::other("the folder's name is not valid text")))?;
    from.execute("VACUUM INTO ?1", [target])?;
    let copy = open(to)?;
    change(&copy)?;
    read_through(&copy)?;
    copy.close().map_err(|(_, e)| StoreError::from(e))?;
    // The name must not reach the disk before what is in the file does.
    let file = fs::File::options().write(true).open(to);
    file.and_then(|file| file.sync_all()).map_err(file_error)
}

/// Writes down when a copy was made, and by which version of the app.
fn sign(copy: &Connection, app_version: &str, now: i64) -> Result<(), StoreError> {
    copy.execute(
        "INSERT OR REPLACE INTO kv (key, value) VALUES (?1, ?2), (?3, ?4)",
        params![MADE_AT, now.to_string(), MADE_BY, app_version],
    )?;
    Ok(())
}

fn read_through(conn: &Connection) -> Result<(), StoreError> {
    let found: String = conn.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if found == "ok" {
        Ok(())
    } else {
        Err(StoreError::Damaged)
    }
}

/// Opens a library that is there, without bringing it up to date.
fn open(library: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(library, flags)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    Ok(conn)
}

/// Opens a file that the player chose, without writing anything in it or beside it.
fn open_to_read(file: &Path) -> Result<Connection, StoreError> {
    let mut start = Vec::new();
    let read = fs::File::open(file)
        .and_then(|file| io::Read::read_to_end(&mut io::Read::take(file, 16), &mut start));
    read.map_err(file_error)?;
    if start != HEADER {
        return Err(StoreError::NotAProfile);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let has = |ending| fs::metadata(beside(file, ending)).is_ok_and(|beside| beside.len() > 0);
    let conn = match address(file) {
        // A library that was copied by hand says that there may be changes in a file beside it. SQLite would make that
        // file, unless it hears that nothing changes the library.
        Some(address) if !has("-wal") && !has("-journal") => {
            Connection::open_with_flags(address, flags | OpenFlags::SQLITE_OPEN_URI)?
        }
        _ => Connection::open_with_flags(file, flags)?,
    };
    conn.busy_timeout(BUSY_TIMEOUT)?;
    Ok(conn)
}

/// The address of a file that nothing changes, as SQLite reads it. `None` for a path that can't be written as one.
fn address(file: &Path) -> Option<String> {
    let path = if cfg!(windows) {
        let path = file.to_str()?.replace('\\', "/");
        // A drive. Folders of other computers have no such address.
        if path.chars().nth(1) != Some(':') {
            return None;
        }
        format!("/{path}")
    } else {
        file.to_str()?.to_owned()
    };
    if !path.starts_with('/') {
        return None;
    }
    let mut address = "file:".to_owned();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.:".contains(&byte) {
            address.push(byte.into());
        } else {
            // Writing to a string can't fail.
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address.push_str("?immutable=1");
    Some(address)
}

/// What a file that can't be read or written gives.
pub(crate) fn file_error(e: io::Error) -> StoreError {
    if e.kind() == io::ErrorKind::StorageFull {
        StoreError::DiskFull
    } else {
        StoreError::File(e)
    }
}

/// The file with this ending after the whole name of another.
fn beside(file: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(file);
    name.push(ending);
    name.into()
}

/// Removes a file, if it is there.
fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Seek, SeekFrom, Write},
        sync::atomic::{AtomicBool, Ordering},
    };

    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::migrate::{FIRST_VERSION, STEPS};

    const NOW: i64 = 1_798_277_400_000;
    const NEXT: &str = "ALTER TABLE games ADD COLUMN note TEXT;";

    /// A library with so many games, one with the number of each in its text.
    fn library(folder: &TempDir, games: u32) -> PathBuf {
        let path = folder.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        let tx = store.conn.transaction().unwrap();
        for number in 1..=games {
            add(&tx, number);
        }
        tx.commit().unwrap();
        path
    }

    fn add(conn: &Connection, number: u32) {
        let pgn = format!("[Round \"{number}\"]\n\n1. e4 {{{}}} *", "x".repeat(300));
        conn.execute(
            "INSERT INTO games (source, content_key, ply_count, start_fen, pgn) VALUES ('pgn', ?1, 1, '', ?2)",
            params![number.to_le_bytes(), pgn],
        )
        .unwrap();
    }

    fn files_in(folder: &TempDir) -> Vec<String> {
        let files = fs::read_dir(folder.path()).unwrap();
        let mut files: Vec<_> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    /// Writes nonsense over a part of the file.
    fn damage(file: &Path, from: u64, bytes: usize) {
        let mut file = fs::File::options().write(true).open(file).unwrap();
        file.seek(SeekFrom::Start(from)).unwrap();
        file.write_all(&vec![0xA5; bytes]).unwrap();
    }

    // Verifies: FR-DAT-03, FR-DAT-04
    #[test]
    fn a_backup_says_what_is_in_it_and_becomes_a_library_again() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 3);
        // The backup has what SQLite has not yet written to the library's own file.
        let mut store = Store::open(&library).unwrap();
        store.set_page_choice("board", "maple").unwrap();
        store
            .conn
            .execute("UPDATE games SET deleted_at = 1 WHERE id = 1", [])
            .unwrap();

        // Characters that mean something in the address of a file. Windows has no `?` in names.
        let question = if cfg!(windows) { "" } else { "?" };
        let backup = folder
            .path()
            .join(format!("Mein Backup 100%{question} #1.sqlite"));
        fs::write(&backup, "an older one").unwrap();
        back_up(&library, &backup, "1.2.3", NOW).unwrap();
        let expected = Contents {
            made_at: Some(NOW),
            app_version: Some("1.2.3".to_owned()),
            games: 2,
        };
        assert_eq!(contents(&backup).unwrap(), expected);

        let restored = folder.path().join("restored.sqlite");
        unpack(&backup, &restored, &library).unwrap();
        // One file each, without anything beside it.
        assert_eq!(files_in(&folder).len(), 5, "{:?}", files_in(&folder));
        let restored = Store::open(&restored).unwrap();
        let choices = [("board".to_owned(), "maple".to_owned())];
        assert_eq!(restored.page_choices().unwrap(), choices);
        // It is a library, not a backup.
        assert_eq!(restored.setting(MADE_AT).unwrap(), None);
        assert_eq!(restored.setting(MADE_BY).unwrap(), None);
    }

    // Verifies: FR-DAT-03
    #[test]
    fn a_backup_is_of_one_moment_while_others_write() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 2_000);
        let mut store = Store::open(&library).unwrap();
        store.set_setting("games", "2000").unwrap();
        let (is_done, has_written) = (AtomicBool::new(false), AtomicBool::new(false));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for number in 2_001.. {
                    let tx = store.conn.transaction().unwrap();
                    add(&tx, number);
                    tx.execute("UPDATE kv SET value = ?1 WHERE key = 'games'", [number])
                        .unwrap();
                    tx.commit().unwrap();
                    has_written.store(true, Ordering::Relaxed);
                    if is_done.load(Ordering::Relaxed) {
                        break;
                    }
                }
            });
            while !has_written.load(Ordering::Relaxed) {
                std::thread::yield_now();
            }
            for number in 0..5 {
                let backup = folder.path().join(format!("{number}.sqlite"));
                let made = back_up(&library, &backup, "1", NOW);
                if made.is_err() {
                    is_done.store(true, Ordering::Relaxed);
                }
                made.unwrap();
                let conn = open(&backup).unwrap();
                let counted = settings::setting(&conn, "games").unwrap().unwrap();
                let games = contents(&backup).unwrap().games;
                assert_eq!(games.to_string(), counted);
                assert!(games > 2_000);
            }
            is_done.store(true, Ordering::Relaxed);
        });
    }

    // Verifies: FR-DAT-04
    #[test]
    fn a_backup_of_an_older_version_is_brought_up_to_date() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 2);
        let backup = folder.path().join("backup.sqlite");
        back_up(&library, &backup, "0.1.0", NOW).unwrap();
        let steps = [STEPS, &[NEXT]].concat();
        assert_eq!(contents_with(&backup, &steps).unwrap().games, 2);

        let restored = folder.path().join("restored.sqlite");
        unpack(&backup, &restored, &library).unwrap();
        let conn = Connection::open(&restored).unwrap();
        let store = Store::init(conn, Some((&restored, folder.path())), &steps).unwrap();
        assert_eq!(store.schema_version().unwrap(), FIRST_VERSION + 1);
        let games: u32 = store
            .conn
            .query_row("SELECT count(*) FROM games WHERE note IS NULL", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(games, 2);
    }

    // Verifies: FR-DAT-04
    #[test]
    fn what_this_version_cannot_restore_is_refused() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 200);
        let of_version = |version: usize| {
            let backup = folder.path().join(format!("v{version}.sqlite"));
            back_up(&library, &backup, "9", NOW).unwrap();
            let version = i64::try_from(version).unwrap();
            let conn = open(&backup).unwrap();
            conn.pragma_update(None, "user_version", version).unwrap();
            backup
        };
        let newest = FIRST_VERSION + STEPS.len() - 1;
        let newer = of_version(newest + 1);
        assert!(matches!(contents(&newer), Err(StoreError::TooNew { .. })));
        let to = folder.path().join("restored.sqlite");
        let refused = unpack(&newer, &to, &library);
        assert!(matches!(refused, Err(StoreError::TooNew { .. })));
        // What a test version made (ADR 0013).
        let older = of_version(FIRST_VERSION - 1);
        assert!(matches!(contents(&older), Err(StoreError::TooOld { .. })));

        for (name, text) in [("empty", ""), ("text", "1. e4 e5 2. Nf3 Nc6 3. Bb5 *")] {
            let file = folder.path().join(name);
            fs::write(&file, text).unwrap();
            assert!(matches!(contents(&file), Err(StoreError::NotAProfile)));
        }
        let damaged = of_version(newest);
        damage(&damaged, 60_000, 20_000);
        let refused = unpack(&damaged, &to, &library);
        assert!(matches!(refused, Err(StoreError::Damaged)), "{refused:?}");
        assert!(!to.exists());
        assert!(!beside(&to, ".part").exists());
    }

    #[test]
    fn a_library_that_was_copied_by_hand_can_be_read_and_nothing_is_written_beside_it() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 2);
        drop(Store::open(&library).unwrap());
        let elsewhere = tempdir().unwrap();
        let copied = elsewhere.path().join("library.sqlite");
        fs::copy(&library, &copied).unwrap();
        let expected = Contents {
            made_at: None,
            app_version: None,
            games: 2,
        };
        assert_eq!(contents(&copied).unwrap(), expected);
        assert_eq!(files_in(&elsewhere), ["library.sqlite"]);
    }

    #[test]
    fn what_belongs_to_this_computer_stays() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 1);
        let mut store = Store::open(&library).unwrap();
        store.set_setting("lichess_token", "1").unwrap();
        let backup = folder.path().join("backup.sqlite");
        back_up(&library, &backup, "1", NOW).unwrap();
        // Since then the player has removed the token and has taken the app offline.
        store.conn.execute("DELETE FROM kv", []).unwrap();
        store.set_setting("offline", "1").unwrap();

        let to = folder.path().join("new.sqlite");
        let settings = |current: &Path| {
            unpack(&backup, &to, current).unwrap();
            let unpacked = Store::open(&to).unwrap();
            let setting = |name| unpacked.setting(name).unwrap();
            (setting("offline"), setting("lichess_token"))
        };
        assert_eq!(settings(&library), (Some("1".to_owned()), None));
        // Without a library to ask, the backup knows best.
        let missing = folder.path().join("missing.sqlite");
        assert_eq!(settings(&missing), (None, Some("1".to_owned())));

        empty(&to, &library).unwrap();
        let new = Store::open(&to).unwrap();
        assert_eq!(new.setting("offline").unwrap().as_deref(), Some("1"));
        assert!(holds_nothing(&to).unwrap());
        assert!(!holds_nothing(&library).unwrap());
    }

    #[test]
    fn a_library_is_sealed_only_when_nothing_else_uses_it() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 2);
        let store = Store::open(&library).unwrap();
        assert!(matches!(seal(&library, "1", NOW), Err(StoreError::InUse)));
        drop(store);
        seal(&library, "1", NOW).unwrap();
        assert_eq!(files_in(&folder), ["library.sqlite"]);
        assert_eq!(contents(&library).unwrap().made_at, Some(NOW));
    }

    // Verifies: NFR-REL-08
    #[test]
    fn damage_is_found_and_the_other_games_are_rescued() {
        let folder = tempdir().unwrap();
        let library = library(&folder, 1_000);
        drop(Store::open(&library).unwrap());
        check(&library).unwrap();
        let games = || {
            let mut games = Vec::new();
            let rescued = rescue_games(&library, |pgn| {
                games.push(pgn.to_owned());
                Ok(())
            })?;
            assert_eq!(usize::try_from(rescued).unwrap(), games.len());
            Ok::<_, StoreError>(games)
        };
        assert_eq!(games().unwrap().len(), 1_000);

        let size = fs::metadata(&library).unwrap().len();
        damage(&library, size / 2, 20_000);
        assert!(matches!(check(&library), Err(StoreError::Damaged)));
        let backup = folder.path().join("backup.sqlite");
        assert!(back_up(&library, &backup, "1", NOW).is_err());
        assert!(!backup.exists());
        let rescued = games().unwrap();
        assert!((900..1_000).contains(&rescued.len()), "{}", rescued.len());
        assert!(rescued[0].contains("\"1\""));
        assert!(rescued.last().unwrap().contains("\"1000\""));

        // The start of the file says where everything else is.
        damage(&library, 0, 4_096);
        assert!(matches!(check(&library), Err(StoreError::Damaged)));
        assert!(matches!(Store::open(&library), Err(StoreError::Damaged)));
        assert!(matches!(games(), Err(StoreError::Damaged)));
    }

    #[test]
    fn the_time_of_day_is_part_of_a_name() {
        let time = local_time(NOW).unwrap();
        assert_eq!(time.len(), "2026-12-26-093015".len());
        assert!(time.starts_with("2026-12-2"), "{time}");
    }
}
