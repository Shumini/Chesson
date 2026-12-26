use std::{sync::Barrier, time::Duration};

use chesson_core::PgnGames;
use chesson_store::NewGame;
use tempfile::{TempDir, tempdir};

use super::*;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// 2026-12-26 09:30 UTC.
const NOW: i64 = 1_798_277_400_000;

/// A library in a new folder, with so many games.
fn library(games: u32) -> (TempDir, LibraryFile) {
    let folder = tempdir().unwrap();
    let library = LibraryFile::new(folder.path(), "1.2.3");
    add_games(&library, 1..=games);
    (folder, library)
}

fn add_games(library: &LibraryFile, numbers: impl IntoIterator<Item = u32>) {
    let mut store = library.open().unwrap();
    for number in numbers {
        let pgn = format!("[White \"Player {number}\"]\n\n1. e4 e5 *");
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let parsed = game.parse().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &parsed,
        };
        store.insert_games(&[game]).unwrap();
    }
}

/// The next start of the app.
fn restarted(folder: &TempDir) -> (LibraryFile, Result<Start, BackupError>) {
    let library = LibraryFile::new(folder.path(), "1.2.3");
    let started = library.start_with(NOW + DAY, Duration::from_millis(100));
    (library, started)
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    files
}

fn destroy(library: &LibraryFile) {
    fs::write(library.path(), "SQLite format 3\0 and then nonsense").unwrap();
}

// Verifies: FR-DAT-03
#[test]
fn a_backup_is_made_every_day_and_the_last_seven_are_kept() {
    let (_folder, library) = library(1);
    for day in 0..10 {
        let morning = NOW + day * DAY;
        assert!(library.back_up_daily(morning).unwrap());
        // Once a day is enough.
        assert!(!library.back_up_daily(morning + HOUR).unwrap());
        add_games(&library, [u32::try_from(day).unwrap() + 2]);
    }
    let backups = library.backups();
    let games: Vec<_> = backups.iter().map(|backup| backup.contents.games).collect();
    assert_eq!(games, [10, 9, 8, 7, 6, 5, 4]);
    assert!(backups.iter().all(|backup| backup.kind == Kind::Daily));
    assert_eq!(files_in(&library.backups_folder()).len(), 7);
    let newest = &backups[0];
    assert_eq!(newest.contents.made_at, Some(NOW + 9 * DAY));
    assert_eq!(newest.contents.app_version.as_deref(), Some("1.2.3"));
}

#[test]
fn an_empty_library_is_not_backed_up() {
    let (_folder, library) = library(0);
    assert!(!library.back_up_daily(NOW).unwrap());
    assert!(!library.backups_folder().exists());
}

// Verifies: NFR-SAFE-02
#[test]
fn a_daily_backup_leaves_room_on_the_disk() {
    let (_folder, library) = library(1);
    let made = library.back_up_daily_with(NOW, |_| Ok(ROOM));
    assert!(matches!(made, Err(BackupError::NoRoom)));
    assert_eq!(library.backups(), []);
}

#[test]
fn the_latest_backup_stays_when_the_clock_is_wrong() {
    let (_folder, library) = library(1);
    let made = |now| {
        assert!(library.back_up_daily(now).unwrap());
        let backups = files_in(&library.backups_folder());
        let latest = files::DAILY.name(&chesson_store::local_time(now).unwrap()[..files::DAY]);
        assert!(backups.contains(&latest), "{latest} of {backups:?}");
        assert!(backups.len() <= 7, "{backups:?}");
        backups
    };
    // It was a year ahead for a week.
    for day in 365..372 {
        made(NOW + day * DAY);
    }
    for day in 0..6 {
        made(NOW + day * DAY);
    }
    // Then it falls back by years.
    made(NOW - 2_000 * DAY);
    let backups = made(NOW + 6 * DAY);
    let from_now = backups
        .iter()
        .filter(|name| name.as_str() < "library-2027-06");
    assert_eq!(from_now.count(), 7, "{backups:?}");
}

#[test]
fn of_two_chessons_one_makes_the_backup_of_the_day() {
    let (folder, _library) = library(3);
    let together = Barrier::new(4);
    let made: Vec<bool> = std::thread::scope(|scope| {
        let backups: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let library = LibraryFile::new(folder.path(), "1.2.3");
                    together.wait();
                    library.back_up_daily(NOW).unwrap()
                })
            })
            .collect();
        backups.into_iter().map(|b| b.join().unwrap()).collect()
    });
    assert_eq!(made.iter().filter(|made| **made).count(), 1);
}

#[test]
fn what_an_interrupted_backup_left_is_removed() {
    let (_folder, library) = library(1);
    let backups = library.backups_folder();
    fs::create_dir_all(&backups).unwrap();
    let left = backups.join("library-2026-12-01.sqlite.part");
    fs::write(&left, "half").unwrap();
    // The player's own file has nothing to do with it, and neither has the copy that a new version made (FR-DAT-07).
    for other in ["notes.txt", "library-v7.sqlite"] {
        fs::write(backups.join(other), "").unwrap();
    }
    library.back_up_daily(NOW).unwrap();
    assert!(!left.exists());
    assert_eq!(files_in(&backups).len(), 3);
}

// Verifies: FR-DAT-03, UF-16
#[test]
fn the_player_backs_up_to_a_file_with_the_date_and_the_number_of_games_in_its_name() {
    let (_folder, library) = library(2);
    let name = library.suggested_name(NOW).unwrap();
    assert!(name.starts_with("chesson-2026-12-2"), "{name}");
    assert!(name.ends_with("-2-games.sqlite"), "{name}");
    let elsewhere = tempdir().unwrap();
    let file = elsewhere.path().join(name);
    library.back_up_to(&file, NOW).unwrap();
    assert_eq!(look_into(&file).unwrap().games, 2);
    assert_eq!(files_in(elsewhere.path()).len(), 1);
}

#[test]
fn a_library_that_was_copied_by_hand_has_a_date_too() {
    let (_folder, library) = library(1);
    let elsewhere = tempdir().unwrap();
    let copied = elsewhere.path().join("library.sqlite");
    fs::copy(library.path(), &copied).unwrap();
    assert!(look_into(&copied).unwrap().made_at.unwrap() > NOW - 365 * DAY);
}

#[test]
fn a_file_of_the_player_never_replaces_one_of_the_app() {
    let (folder, library) = library(2);
    library.back_up_daily(NOW).unwrap();
    let daily = library.backups_folder().join(&library.backups()[0].name);
    let around = folder.path().join("backups/../library.sqlite");
    for file in [library.path(), daily, around] {
        let refused = library.back_up_to(&file, NOW);
        assert!(matches!(refused, Err(BackupError::OwnFolder)));
        let refused = library.rescue_games(&file);
        assert!(matches!(refused, Err(BackupError::OwnFolder)));
    }
    assert_eq!(library.games().unwrap(), 2);
}

// Verifies: FR-DAT-04
#[test]
fn a_backup_takes_the_place_of_the_library_at_the_next_start() {
    let (folder, library) = library(2);
    library.back_up_daily(NOW).unwrap();
    add_games(&library, [3]);
    let backup = library.backup(&library.backups()[0].name).unwrap();
    library.prepare_restore(&backup, NOW + HOUR).unwrap();
    // Until then the app goes on with the library, and nothing of it is lost.
    add_games(&library, [4]);
    drop(library);

    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.games().unwrap(), 2);
    let replaced = &library.backups()[0];
    assert_eq!(replaced.kind, Kind::BeforeRestore);
    assert_eq!(replaced.contents.games, 4);

    // And back again.
    let backup = library.backup(&replaced.name).unwrap();
    library.prepare_restore(&backup, NOW + 2 * HOUR).unwrap();
    drop(library);
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.games().unwrap(), 4);
    drop(library);
    assert_eq!(restarted(&folder).1.unwrap(), Start::Same);
}

// Verifies: FR-DAT-04
#[test]
fn a_backup_that_cannot_be_restored_is_refused_and_changes_nothing() {
    let (folder, library) = library(2);
    let elsewhere = tempdir().unwrap();
    let file = elsewhere.path().join("backup.sqlite");
    fs::write(&file, "1. e4 *").unwrap();
    assert!(matches!(look_into(&file), Err(BackupError::NotABackup)));
    let refused = library.prepare_restore(&file, NOW);
    assert!(matches!(refused, Err(BackupError::NotABackup)));
    assert!(matches!(
        library.backup("library-2026-12-26.sqlite"),
        Err(BackupError::Gone)
    ));
    assert!(matches!(
        library.backup("../library.sqlite"),
        Err(BackupError::Gone)
    ));
    drop(library);
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Same);
    assert_eq!(library.games().unwrap(), 2);
}

// Verifies: FR-DAT-04
#[test]
fn a_start_that_was_cut_off_goes_on_the_next_time() {
    // After each step of a start in which the library is replaced.
    for steps in 0..3 {
        let (folder, library) = library(2);
        library.back_up_daily(NOW).unwrap();
        add_games(&library, [3]);
        let backup = library.backup(&library.backups()[0].name).unwrap();
        library.prepare_restore(&backup, NOW).unwrap();
        let time = chesson_store::local_time(NOW).unwrap();
        if steps > 0 {
            chesson_store::seal(&library.path(), "1.2.3", NOW).unwrap();
        }
        if steps > 1 {
            let backup = files::BEFORE_RESTORE.name(&time);
            fs::rename(library.path(), library.backups_folder().join(backup)).unwrap();
            // An app that starts without replacing it finds no library, and makes none.
            assert!(matches!(library.open(), Err(StoreError::Missing)));
            // Beside the new library, this would destroy it.
            fs::write(folder.path().join("library.sqlite-wal"), "changes").unwrap();
        }
        drop(library);
        let (library, started) = restarted(&folder);
        assert_eq!(started.unwrap(), Start::Replaced);
        assert_eq!(library.games().unwrap(), 2);
        assert_eq!(library.backups().len(), 2);
        let replaced = library
            .backups()
            .into_iter()
            .find(|b| b.kind == Kind::BeforeRestore);
        assert_eq!(replaced.unwrap().contents.games, 3);
        let changes = format!("set-aside-{time}.sqlite-wal");
        assert_eq!(library.backups_folder().join(changes).exists(), steps > 1);
    }
}

#[test]
fn a_library_in_use_is_not_replaced() {
    let (folder, library) = library(2);
    assert_eq!(library.start(NOW).unwrap(), Start::Same);
    library.back_up_daily(NOW).unwrap();
    add_games(&library, [3]);
    let backup = library.backup(&library.backups()[0].name).unwrap();
    library.prepare_restore(&backup, NOW).unwrap();

    // A second Chesson.
    let (second, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::InUse);
    assert_eq!(second.games().unwrap(), 3);
    drop((library, second));
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.games().unwrap(), 2);
}

#[test]
fn a_lock_that_cannot_be_used_changes_nothing() {
    let (folder, library) = library(2);
    fs::create_dir(folder.path().join("library.lock")).unwrap();
    let (library, started) = {
        drop(library);
        restarted(&folder)
    };
    assert_eq!(started.unwrap(), Start::Same);

    library.prepare_empty(NOW).unwrap();
    let (library, started) = restarted(&folder);
    assert!(started.is_err());
    // The player has heard that nothing changed, and that stays so.
    fs::remove_dir(folder.path().join("library.lock")).unwrap();
    drop(library);
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Same);
    assert_eq!(library.games().unwrap(), 2);
}

#[test]
fn of_two_that_start_together_one_replaces_the_library() {
    let (folder, library) = library(2);
    library.prepare_empty(NOW).unwrap();
    drop(library);
    let together = Barrier::new(4);
    let mut started: Vec<Start> = std::thread::scope(|scope| {
        let starts: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let library = LibraryFile::new(folder.path(), "1.2.3");
                    together.wait();
                    let started = library.start(NOW).unwrap();
                    assert_eq!(library.games().unwrap(), 0);
                    // It is done with the library before the others give up.
                    drop(library);
                    started
                })
            })
            .collect();
        starts.into_iter().map(|s| s.join().unwrap()).collect()
    });
    started.sort_by_key(|start| *start == Start::Same);
    assert_eq!(started[0], Start::Replaced);
    assert!(started[1..].iter().all(|start| *start == Start::Same));
}

// Verifies: NFR-REL-08
#[test]
fn a_damaged_library_is_set_aside() {
    let (folder, library) = library(2);
    library.back_up_daily(NOW).unwrap();
    destroy(&library);
    assert!(matches!(library.check(), Err(StoreError::Damaged)));
    // Nothing makes it worse from now on.
    assert!(matches!(library.open(), Err(StoreError::Damaged)));

    let backup = library.backup(&library.backups()[0].name).unwrap();
    library.prepare_restore(&backup, NOW).unwrap();
    drop(library);
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.games().unwrap(), 2);
    let aside: Vec<_> = files_in(&library.backups_folder())
        .into_iter()
        .filter(|name| name.starts_with("set-aside-"))
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
}

// Verifies: NFR-REL-08
#[test]
fn a_library_that_is_gone_is_not_taken_for_an_empty_one() {
    let (_folder, library) = library(2);
    // Without a backup, there never was one as far as the app knows.
    library.back_up_daily(NOW).unwrap();
    fs::remove_file(library.path()).unwrap();
    assert!(matches!(library.open(), Err(StoreError::Missing)));
    fs::write(library.path(), "").unwrap();
    assert!(matches!(library.open(), Err(StoreError::Missing)));
    assert!(matches!(
        library.back_up_daily(NOW + DAY),
        Err(BackupError::Store(_))
    ));
    // Even if this version of the app can't read the backup.
    for backup in files_in(&library.backups_folder()) {
        fs::write(library.backups_folder().join(backup), "of a test version").unwrap();
    }
    assert_eq!(library.backups(), []);
    assert!(matches!(library.open(), Err(StoreError::Missing)));
}

// Verifies: NFR-REL-08, UF-16
#[test]
fn without_a_backup_the_player_saves_the_games_and_starts_again() {
    let (folder, library) = library(20);
    let elsewhere = tempdir().unwrap();
    let file = elsewhere.path().join("games.pgn");
    assert_eq!(library.rescue_games(&file).unwrap(), 20);
    let pgn = fs::read_to_string(&file).unwrap();
    assert_eq!(PgnGames::new(pgn.as_bytes()).count(), 20);

    destroy(&library);
    let nothing = elsewhere.path().join("nothing.pgn");
    assert!(library.rescue_games(&nothing).is_err());
    assert_eq!(files_in(elsewhere.path()), ["games.pgn"]);

    library.prepare_empty(NOW).unwrap();
    drop(library);
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.games().unwrap(), 0);
}

#[test]
fn only_a_few_replaced_libraries_are_kept() {
    let (folder, mut library) = library(1);
    for round in 0..5 {
        let time = NOW + round * HOUR;
        library.back_up_daily(NOW).unwrap();
        let daily = library.backups();
        let daily = daily.iter().find(|b| b.kind == Kind::Daily).unwrap();
        let backup = library.backup(&daily.name).unwrap();
        library.prepare_restore(&backup, time).unwrap();
        drop(library);
        library = restarted(&folder).0;
    }
    assert_eq!(library.backups().len(), 1 + REPLACED);
}
