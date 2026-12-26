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

// Verifies: FR-DAT-05
#[test]
fn each_export_is_a_file_of_its_own() {
    let (folder, library) = library(3);
    let elsewhere = tempdir().unwrap();
    for (what, count, begins) in [
        (Export::Games, 3, "[White \"Player 1\"]"),
        (Export::GameStatistics, 3, "\u{feff}played_on,"),
        (Export::Everything, 1, "{\"$schema\":"),
    ] {
        let name = what.suggested_name(NOW).unwrap();
        let file = elsewhere.path().join(&name);
        assert_eq!(library.export(what, &file, NOW).unwrap(), count);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with(begins), "{name}: {text}");
        let inside = library.export(what, &folder.path().join(name), NOW);
        assert!(matches!(inside, Err(BackupError::OwnFolder)));
    }
    // No attempt, no file.
    let nothing = elsewhere.path().join("nothing.csv");
    let exported = library.export(Export::PuzzleStatistics, &nothing, NOW);
    assert_eq!(exported.unwrap(), 0);
    assert_eq!(files_in(elsewhere.path()).len(), 3);
}

/// What an app leaves in its folders, besides the library.
fn fill(folder: &Path) {
    for file in [
        "packs/starter.sqlite",
        "logs/chesson.log",
        "WebKitCache/a/b",
    ] {
        let file = folder.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "data").unwrap();
    }
}

fn erased_at_start(folder: &TempDir, others: &[PathBuf]) -> Option<Result<Erased, BackupError>> {
    LibraryFile::new(folder.path(), "1.2.3").erase_with(others, NOW, Duration::from_millis(100))
}

// Verifies: FR-DAT-06, NFR-PRIV-02
#[test]
fn nothing_of_the_player_is_left_after_deleting_everything() {
    let (folder, library) = library(2);
    let config = tempdir().unwrap();
    fill(folder.path());
    fill(config.path());
    library.back_up_daily(NOW).unwrap();
    // A folder of the player that only a link leads to is not the app's.
    let elsewhere = tempdir().unwrap();
    fs::write(elsewhere.path().join("mine.pgn"), "").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(elsewhere.path(), folder.path().join("link")).unwrap();

    assert!(erased_at_start(&folder, &[]).is_none(), "nobody asked");
    library.prepare_erase(false).unwrap().confirm().unwrap();
    assert_eq!(library.games().unwrap(), 2, "the app still runs");
    drop(library);
    let others = [config.path().to_owned(), config.path().join("missing")];
    let erased = erased_at_start(&folder, &others).unwrap().unwrap();
    assert_eq!(erased.left, [] as [PathBuf; 0]);
    assert_eq!(files_in(folder.path()), ["library.lock"]);
    assert_eq!(files_in(config.path()), [] as [String; 0]);
    assert_eq!(files_in(elsewhere.path()), ["mine.pgn"]);
    // It is done, and the app starts as if it was new.
    assert!(erased_at_start(&folder, &others).is_none());
    let (library, started) = restarted(&folder);
    assert_eq!(started.unwrap(), Start::Same);
    assert_eq!(library.games().unwrap(), 0);
}

// Verifies: FR-DAT-06
#[test]
fn the_backups_stay_if_the_player_wants_that() {
    let (folder, library) = library(2);
    fill(folder.path());
    library.back_up_daily(NOW).unwrap();
    library.prepare_erase(true).unwrap().confirm().unwrap();
    drop(library);
    // The folder with the logs can be in the one of the library.
    erased_at_start(&folder, &[folder.path().join("logs")])
        .unwrap()
        .unwrap();
    assert!(!folder.path().join("packs").exists());
    assert!(!folder.path().join("logs/chesson.log").exists());
    let (library, _) = restarted(&folder);
    assert_eq!(library.games().unwrap(), 0);
    assert_eq!(library.backups()[0].contents.games, 2);
    // The daily backups of the new library don't push it out.
    add_games(&library, 1..=5);
    for day in 1..=10 {
        library.back_up_daily(NOW + day * DAY).unwrap();
    }
    let kept: Vec<_> = library
        .backups()
        .iter()
        .map(|b| (b.kind, b.contents.games))
        .collect();
    assert_eq!(kept.len(), 8);
    assert_eq!(kept[7], (Kind::BeforeErase, 2));
}

// Verifies: UF-15
#[test]
fn an_update_keeps_the_library_as_the_version_before_left_it() {
    let (folder, library) = library(2);
    // Whoever opens it waits for that.
    let held = library.hold_back();
    library.back_up_before_update(NOW).unwrap();
    drop(held);
    add_games(&library, 3..=3);
    let kept = library.backups();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].kind, kept[0].contents.games),
        (Kind::BeforeUpdate, 2)
    );
    assert!(library.backup(&kept[0].name).is_ok());
    library.back_up_before_update(NOW + DAY).unwrap();
    let kept = library.backups();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].contents.games, 3);

    // A new player has nothing to keep.
    let empty = tempfile::tempdir().unwrap();
    let library = LibraryFile::new(empty.path(), "1.2.3");
    library.back_up_before_update(NOW).unwrap();
    assert!(!library.path().exists());
    library.open().unwrap();
    library.back_up_before_update(NOW).unwrap();
    assert_eq!(library.backups(), []);
    drop(folder);
}

// Verifies: FR-DAT-06
#[test]
fn only_what_the_player_confirmed_is_deleted() {
    let (folder, library) = library(2);
    library.back_up_daily(NOW).unwrap();
    let _ = library.prepare_erase(false).unwrap();
    assert!(erased_at_start(&folder, &[]).is_none());
    // Whatever the note says, the backups go only if it says so.
    fs::write(folder.path().join("erase"), "").unwrap();
    drop(library);
    erased_at_start(&folder, &[]).unwrap().unwrap();
    let (library, _) = restarted(&folder);
    assert_eq!(library.games().unwrap(), 0);
    assert_eq!(library.backups()[0].contents.games, 2);
}

// Verifies: FR-DAT-06
#[test]
fn a_library_that_cannot_be_deleted_stays_whole() {
    let (folder, library) = library(2);
    library.back_up_daily(NOW).unwrap();
    // The changes that SQLite keeps beside the library can't get another name, because a folder has it.
    fs::write(folder.path().join("library.sqlite-wal"), "changes").unwrap();
    let in_the_way = folder.path().join("erased.sqlite-wal");
    fs::create_dir(&in_the_way).unwrap();
    library.prepare_erase(true).unwrap().confirm().unwrap();
    let before = fs::read(library.path()).unwrap();
    drop(library);
    assert!(erased_at_start(&folder, &[]).unwrap().is_err());
    assert_eq!(fs::read(folder.path().join(FILE_NAME)).unwrap(), before);
    assert_eq!(
        fs::read(folder.path().join("library.sqlite-wal")).unwrap(),
        b"changes"
    );
    assert!(erased_at_start(&folder, &[]).is_none());
}

#[test]
fn nothing_is_deleted_while_another_chesson_is_open() {
    let (folder, library) = library(2);
    assert_eq!(library.start(NOW).unwrap(), Start::Same);
    library.prepare_erase(false).unwrap().confirm().unwrap();
    let erased = erased_at_start(&folder, &[]).unwrap();
    assert!(matches!(erased, Err(BackupError::OpenTwice)));
    drop(library);
    // Not later either, when the player has gone on with the library.
    assert!(erased_at_start(&folder, &[]).is_none());
    let (library, _) = restarted(&folder);
    assert_eq!(library.games().unwrap(), 2);
}

// Verifies: FR-DAT-06
#[test]
fn an_interrupted_deletion_goes_on() {
    let (folder, library) = library(2);
    fill(folder.path());
    library.prepare_erase(false).unwrap().confirm().unwrap();
    // It got as far as this.
    fs::remove_file(library.path()).unwrap();
    drop(library);
    let erased = erased_at_start(&folder, &[]).unwrap().unwrap();
    assert_eq!(erased.left, [] as [PathBuf; 0]);
    assert_eq!(files_in(folder.path()), ["library.lock"]);
}

/// The next start of the app after the player asked for a move.
fn moved_at_start(folder: &TempDir) -> (LibraryFile, Option<Result<Moved, BackupError>>) {
    let library = LibraryFile::new(folder.path(), "1.2.3");
    let moved = library.move_with(Duration::from_millis(100));
    library
        .start_with(NOW + DAY, Duration::from_millis(100))
        .unwrap();
    (library, moved)
}

/// A library with two games that is in the second folder.
fn moved_library() -> (TempDir, TempDir, LibraryFile) {
    let (home, library) = library(2);
    let other = tempdir().unwrap();
    library.prepare_move(other.path()).unwrap();
    drop(library);
    let (library, moved) = moved_at_start(&home);
    assert_eq!(moved.unwrap().unwrap(), Moved { left: None });
    (home, other, library)
}

// Verifies: FR-DAT-09
#[test]
fn the_library_moves_to_another_folder_and_back() {
    let (home, other, library) = moved_library();
    assert_eq!(library.path(), other.path().join(FILE_NAME));
    assert!(library.is_moved());
    assert_eq!(library.games().unwrap(), 2);
    // Only the library moves. Its backups and the lock stay.
    assert_eq!(files_in(home.path()), ["library-folder", "library.lock"]);
    assert_eq!(files_in(other.path()), [FILE_NAME]);
    add_games(&library, [3]);
    assert!(library.back_up_daily(NOW).unwrap());
    assert!(home.path().join("backups").exists());

    library.prepare_move(library.first_folder()).unwrap();
    drop(library);
    let (library, moved) = moved_at_start(&home);
    assert_eq!(moved.unwrap().unwrap(), Moved { left: None });
    assert!(!library.is_moved());
    assert_eq!(library.games().unwrap(), 3);
    assert_eq!(files_in(other.path()), [""; 0]);
    assert!(!home.path().join("library-folder").exists());
    assert!(moved_at_start(&home).1.is_none());
}

// Verifies: FR-DAT-09
#[test]
fn folders_where_the_library_cannot_be_are_refused() {
    let (home, library) = library(1);
    let refused = |folder: &Path| library.look_at_folder(folder).unwrap_err();
    assert!(matches!(refused(home.path()), BackupError::SameFolder));
    let inside = home.path().join("backups");
    fs::create_dir(&inside).unwrap();
    assert!(matches!(refused(&inside), BackupError::InsideOwnFolder));
    let other = tempdir().unwrap();
    let gone = other.path().join("gone");
    assert!(matches!(refused(&gone), BackupError::File(_)));
    fs::write(other.path().join(FILE_NAME), "someone's").unwrap();
    assert!(matches!(refused(other.path()), BackupError::HasLibrary));
    assert!(library.prepare_move(other.path()).is_err());
    assert!(!library.is_move_asked());

    let synced = other.path().join("Dropbox");
    fs::create_dir(&synced).unwrap();
    assert!(library.look_at_folder(&synced).unwrap().is_synced);
    // Looking leaves nothing behind.
    assert_eq!(files_in(&synced), [""; 0]);
    let plain = tempdir().unwrap();
    assert!(!library.look_at_folder(plain.path()).unwrap().is_synced);
}

// Verifies: FR-DAT-09
#[test]
fn a_library_that_cannot_be_moved_stays_where_it_is() {
    let (home, library) = library(2);
    let other = tempdir().unwrap();
    library.prepare_move(other.path()).unwrap();
    // Someone else's library came there in the meantime.
    let theirs = other.path().join(FILE_NAME);
    fs::write(&theirs, "someone's").unwrap();
    let (library, moved) = moved_at_start(&home);
    assert!(matches!(moved, Some(Err(BackupError::HasLibrary))));
    assert_eq!(library.games().unwrap(), 2);
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "someone's");
    assert!(moved_at_start(&home).1.is_none());

    // A damaged one isn't copied.
    fs::remove_file(theirs).unwrap();
    library.prepare_move(other.path()).unwrap();
    destroy(&library);
    drop(library);
    let (library, moved) = moved_at_start(&home);
    assert!(matches!(moved, Some(Err(BackupError::Store(_)))));
    assert!(!library.is_moved());
    assert_eq!(files_in(other.path()), [""; 0]);
}

// Verifies: FR-DAT-09
#[test]
fn the_library_is_not_moved_while_another_chesson_is_open() {
    let (home, first) = library(1);
    first.start_with(NOW, Duration::ZERO).unwrap();
    let other = tempdir().unwrap();
    first.prepare_move(other.path()).unwrap();
    let (second, moved) = moved_at_start(&home);
    assert!(matches!(moved, Some(Err(BackupError::OpenTwice))));
    assert_eq!(second.games().unwrap(), 1);
    assert_eq!(files_in(other.path()), [""; 0]);
}

// Verifies: FR-DAT-09
#[test]
fn an_interrupted_move_goes_on() {
    let copy = "library-moving.sqlite";
    // How far it got: what each folder has, and what is noted.
    for (step, is_switched, is_named, is_old_gone) in [
        ("copied", false, false, false),
        ("switched", true, false, false),
        ("named", true, true, false),
        ("removed", true, true, true),
    ] {
        let (home, library) = library(2);
        let other = tempdir().unwrap();
        library.prepare_move(other.path()).unwrap();
        let there = other.path().join(if is_named { FILE_NAME } else { copy });
        if is_switched {
            chesson_store::copy_library(&library.path(), &there).unwrap();
            fs::copy(
                home.path().join("move-to"),
                home.path().join("library-folder"),
            )
            .unwrap();
        } else {
            fs::write(&there, "half of").unwrap();
        }
        fs::write(home.path().join("move-from"), home.path().to_str().unwrap()).unwrap();
        fs::copy(home.path().join("move-to"), home.path().join("move-copy")).unwrap();
        if is_old_gone {
            fs::remove_file(library.path()).unwrap();
        }
        drop(library);

        let (library, moved) = moved_at_start(&home);
        assert_eq!(moved.unwrap().unwrap(), Moved { left: None }, "{step}");
        assert_eq!(library.games().unwrap(), 2, "{step}");
        assert_eq!(files_in(other.path()), [FILE_NAME], "{step}");
        assert_eq!(
            files_in(home.path()),
            ["library-folder", "library.lock"],
            "{step}"
        );
    }
}

// Verifies: FR-DAT-09
#[test]
fn a_move_whose_drive_is_gone_never_loses_the_library() {
    for is_old_gone in [false, true] {
        let (home, library) = library(2);
        let other = tempdir().unwrap();
        let drive = other.path().join("drive");
        fs::create_dir(&drive).unwrap();
        chesson_store::copy_library(&library.path(), &drive.join(FILE_NAME)).unwrap();
        fs::write(home.path().join("library-folder"), drive.to_str().unwrap()).unwrap();
        fs::write(home.path().join("move-from"), home.path().to_str().unwrap()).unwrap();
        if is_old_gone {
            fs::remove_file(home.path().join(FILE_NAME)).unwrap();
        }
        drop(library);
        let away = other.path().join("away");
        fs::rename(&drive, &away).unwrap();

        let (library, moved) = moved_at_start(&home);
        assert!(moved.unwrap().is_err());
        if is_old_gone {
            assert!(matches!(library.open(), Err(StoreError::Missing)));
            drop(library);
            fs::rename(&away, &drive).unwrap();
            let (library, moved) = moved_at_start(&home);
            assert_eq!(moved.unwrap().unwrap(), Moved { left: None });
            assert_eq!(library.games().unwrap(), 2);
        } else {
            assert!(!library.is_moved());
            assert_eq!(library.games().unwrap(), 2);
        }
    }
}

// Verifies: FR-DAT-09
#[test]
fn a_moved_library_that_is_not_there_is_never_taken_for_an_empty_one() {
    let (home, other, library) = moved_library();
    drop(library);
    let away = tempdir().unwrap();
    let file = away.path().join(FILE_NAME);
    fs::rename(other.path().join(FILE_NAME), &file).unwrap();
    let (library, _) = restarted(&home);
    assert!(matches!(library.open(), Err(StoreError::Missing)));
    fs::rename(&file, other.path().join(FILE_NAME)).unwrap();
    // The player tries again.
    assert_eq!(library.games().unwrap(), 2);
    drop(library);

    // Neither is one whose folder can't be told.
    fs::write(home.path().join("library-folder"), "").unwrap();
    let (library, _) = restarted(&home);
    assert!(matches!(library.open(), Err(StoreError::Missing)));
}

// Verifies: FR-DAT-09, FR-DAT-04
#[test]
fn a_backup_takes_the_place_of_a_moved_library() {
    let (home, other, library) = moved_library();
    assert!(library.back_up_daily(NOW).unwrap());
    let backup = library.backup(&library.backups()[0].name).unwrap();
    add_games(&library, [3]);
    library.prepare_restore(&backup, NOW).unwrap();
    drop(library);
    let (library, started) = restarted(&home);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert_eq!(library.path(), other.path().join(FILE_NAME));
    assert_eq!(library.games().unwrap(), 2);
    assert_eq!(files_in(other.path()), [FILE_NAME]);
    // The one that it replaced is with the other backups.
    assert_eq!(library.backups()[0].contents.games, 3);

    // If its drive is not there, the backup is restored to the app's folder.
    let folder = other.path().to_owned();
    drop(library);
    other.close().unwrap();
    let (library, _) = restarted(&home);
    library.prepare_restore(&backup, NOW).unwrap();
    drop(library);
    let (library, started) = restarted(&home);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert!(!library.is_moved());
    assert_eq!(library.games().unwrap(), 2);
    assert!(!folder.exists());
}

// Verifies: FR-DAT-09, FR-DAT-04, NFR-REL-08
#[test]
fn a_moved_library_that_is_damaged_stays_on_its_drive() {
    let (home, other, library) = moved_library();
    assert!(library.back_up_daily(NOW).unwrap());
    let backup = library.backup(&library.backups()[0].name).unwrap();
    destroy(&library);
    library.prepare_restore(&backup, NOW).unwrap();
    // Nothing is written to a drive that may be failing.
    assert_eq!(files_in(other.path()), [FILE_NAME]);
    drop(library);
    let (library, started) = restarted(&home);
    assert_eq!(started.unwrap(), Start::Replaced);
    assert!(!library.is_moved());
    assert_eq!(library.games().unwrap(), 2);
    assert_eq!(files_in(other.path()), [FILE_NAME]);
}

// Verifies: FR-DAT-09, NFR-PRIV-02
#[test]
fn a_part_of_the_library_on_a_drive_that_was_pulled_out_is_not_forgotten() {
    let copy = "library-moving.sqlite.part";
    for is_erased in [false, true] {
        let (home, library) = library(1);
        let other = tempdir().unwrap();
        let (drive, away) = (other.path().join("drive"), other.path().join("away"));
        fs::create_dir(&away).unwrap();
        fs::write(away.join(copy), "half of").unwrap();
        fs::write(home.path().join("move-copy"), drive.to_str().unwrap()).unwrap();
        if is_erased {
            library.prepare_erase(false).unwrap().confirm().unwrap();
            drop(library);
            let erased = erased_at_start(&home, &[]).unwrap().unwrap();
            assert_eq!(erased.left, [drive.join(copy)]);
            continue;
        }
        drop(library);
        restarted(&home).1.unwrap();
        fs::rename(&away, &drive).unwrap();
        restarted(&home).1.unwrap();
        assert_eq!(files_in(&drive), [""; 0]);
        assert!(!home.path().join("move-copy").exists());
    }
}

// Verifies: FR-DAT-09, FR-DAT-06
#[test]
fn a_moved_library_is_deleted_too() {
    let (home, other, library) = moved_library();
    // Files of the player stay.
    fs::write(other.path().join("notes.txt"), "mine").unwrap();
    library.prepare_erase(false).unwrap().confirm().unwrap();
    drop(library);
    let erased = erased_at_start(&home, &[]).unwrap().unwrap();
    assert_eq!(erased, Erased { left: Vec::new() });
    assert_eq!(files_in(other.path()), ["notes.txt"]);
    assert_eq!(files_in(home.path()), ["library.lock"]);

    // One that isn't there can't be deleted, and the player hears that.
    let (home, _other, library) = moved_library();
    library.prepare_erase(true).unwrap().confirm().unwrap();
    let path = library.path();
    drop(library);
    // Its folder can still be there, as an empty one where the drive is shown.
    fs::remove_file(&path).unwrap();
    let erased = erased_at_start(&home, &[]).unwrap().unwrap();
    assert_eq!(erased.left, [path]);
    let library = LibraryFile::new(home.path(), "1.2.3");
    assert!(!library.is_moved());
    assert_eq!(library.games().unwrap(), 0);
}

#[test]
fn a_file_of_the_player_never_replaces_the_moved_library() {
    let (_home, other, library) = moved_library();
    for name in [FILE_NAME, "library.sqlite-wal"] {
        let file = other.path().join(name);
        if !file.exists() {
            fs::write(&file, "").unwrap();
        }
        let saved = library.back_up_to(&file, NOW);
        assert!(matches!(saved, Err(BackupError::OwnFolder)), "{name}");
    }
    fs::remove_file(other.path().join("library.sqlite-wal")).unwrap();
    // Beside it there is room for others.
    let backup = other.path().join("mine.sqlite");
    library.back_up_to(&backup, NOW).unwrap();
    assert_eq!(library.games().unwrap(), 2);
}

#[test]
fn nobody_opens_the_library_while_it_is_moved() {
    let (_folder, library) = library(1);
    let held = library.hold_back();
    let opened = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            library.open().unwrap();
            opened.store(true, Ordering::Relaxed);
        });
        std::thread::sleep(Duration::from_millis(50));
        assert!(!opened.load(Ordering::Relaxed));
        drop(held);
    });
    assert!(opened.load(Ordering::Relaxed));
}

#[test]
fn a_file_that_is_copied_to_another_drive_is_whole_or_not_there() {
    let folder = tempdir().unwrap();
    let (file, to) = (folder.path().join("a"), folder.path().join("b"));
    fs::write(&file, "games").unwrap();
    files::copy_away(&file, &to).unwrap();
    assert_eq!(files_in(folder.path()), ["b"]);
    assert_eq!(fs::read_to_string(to).unwrap(), "games");
}
