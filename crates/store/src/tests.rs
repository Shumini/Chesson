use std::sync::mpsc;

use rusqlite::ffi;

use super::*;
use chesson_core::{PgnGames, position_key, time_spent};

fn parse(pgn: &str) -> ParsedGame {
    let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
    game.parse().unwrap()
}

fn insert(store: &mut Store, pgn: &str) -> Inserted {
    let parsed = parse(pgn);
    let game = NewGame {
        source: "pgn",
        pgn,
        parsed: &parsed,
    };
    store.insert_games(&[game]).unwrap()[0]
}

fn insert_new(store: &mut Store, pgn: &str) -> i64 {
    match insert(store, pgn) {
        Inserted::New(id) => id,
        other => panic!("{other:?}: {pgn}"),
    }
}

#[test]
fn a_full_disk_is_named_and_stores_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    // SQLite reports this limit the way it reports a full disk.
    store.conn.pragma_update(None, "max_page_count", 1).unwrap();
    let pgn = format!("1. e4 {{{}}} *", "x".repeat(100_000));
    let parsed = parse(&pgn);
    let game = NewGame {
        source: "pgn",
        pgn: &pgn,
        parsed: &parsed,
    };
    assert!(matches!(
        store.insert_games(&[game]),
        Err(StoreError::DiskFull)
    ));
    let count: i64 = store
        .conn
        .query_row("SELECT count(*) FROM games", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

/// An empty folder that is removed again at the end of the test.
struct TempDir(PathBuf);

impl TempDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("chesson-store-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PGN: &str = "[White \"Alice\"]\n[Black \"Bob\"]\n[WhiteElo \"1500\"]\n[Date \"2026.12.01\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 Nc6 1-0\n";

// Verifies: FR-DAT-09
#[test]
fn the_size_counts_what_is_not_yet_in_the_file_itself() {
    let folder = TempDir::new("size");
    let path = folder.0.join("library.db");
    assert!(crate::size_on_disk(&path).is_err());
    let mut store = Store::open(&path).unwrap();
    insert_new(&mut store, "1. e4 e5 *");
    let size: u64 = std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|file| file.unwrap())
        .filter(|file| !file.file_name().to_string_lossy().ends_with("-shm"))
        // Not the entry's own metadata: Windows updates that later, while the file is open.
        .map(|file| std::fs::metadata(file.path()).unwrap().len())
        .sum();
    assert_eq!(crate::size_on_disk(&path).unwrap(), size);
}

#[test]
fn games_are_listed_with_their_tags() {
    let mut store = Store::open_in_memory().unwrap();
    let id = insert_new(&mut store, PGN);
    let games = store.games(&all(10)).unwrap().games;
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].id, id);
    assert_eq!(games[0].white_elo, Some(1500));
    assert_eq!(games[0].played_on.as_deref(), Some("2026-12-01"));
}

#[test]
fn every_position_is_stored_from_the_start_position_on() {
    let mut store = Store::open_in_memory().unwrap();
    for pgn in [
        PGN,
        "[FEN \"4k3/8/8/8/8/8/8/4K2R w K - 0 1\"]\n[SetUp \"1\"]\n\n1. O-O *\n",
        "[Event \"No moves\"]\n\n*\n",
    ] {
        let id = insert_new(&mut store, pgn);
        let mut stmt = store
            .conn
            .prepare("SELECT key FROM game_positions WHERE game_id = ?1 ORDER BY ply")
            .unwrap();
        let stored: Vec<i64> = stmt
            .query_map([id], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let game = parse(pgn);
        let expected: Vec<_> = (0..=game.moves.len())
            .map(|ply| {
                position_key(&game.fen_at(ply).unwrap())
                    .unwrap()
                    .cast_signed()
            })
            .collect();
        assert_eq!(stored, expected);
    }
}

// Verifies: FR-IMP-08
#[test]
fn the_same_500_games_from_a_site_and_from_a_file_are_stored_once() {
    let mut store = Store::open_in_memory().unwrap();
    let knight_moves = ["Nf3 Nf6", "Nc3 Nc6", "Nh3 Nh6", "Na3 Na6"];
    let game = |i: usize, tags: &str| {
        format!(
            "{tags}[UTCDate \"2026.12.01\"]\n\n1. {} 2. e4 e5 1-0\n",
            knight_moves[i % 4]
        )
    };
    let from_site = |i| {
        let time = format!("{:02}:{:02}:00", i / 60, i % 60);
        game(
            i,
            &format!(
                "[Site \"https://lichess.org/{i:08}\"]\n[White \"Al Ice{}\"]\n[Black \"Bob\"]\n[UTCTime \"{time}\"]\n",
                i / 4
            ),
        )
    };
    let from_file = |i| {
        game(
            i,
            &format!(
                "[Event \"Saved\"]\n[White \"Ice{},  AL\"]\n[Black \"bob\"]\n",
                i / 4
            ),
        )
    };
    for i in 0..500 {
        insert_new(&mut store, &from_site(i));
    }
    for i in 0..500 {
        assert!(matches!(
            insert(&mut store, &from_site(i)),
            Inserted::AlreadyPresent(_)
        ));
        assert!(matches!(
            insert(&mut store, &from_file(i)),
            Inserted::AlreadyPresent(_)
        ));
    }
    assert_eq!(store.games(&all(1000)).unwrap().games.len(), 500);
}

// Verifies: FR-IMP-08
#[test]
fn games_are_the_same_only_when_nothing_tells_them_apart() {
    const SITE_1: &str = "[Site \"https://lichess.org/AAAAAAA1\"]\n";
    const SITE_2: &str = "[Site \"https://lichess.org/AAAAAAA2\"]\n";
    const NOON: &str = "[UTCTime \"12:00:00\"]\n";
    const ONE: &str = "[UTCTime \"13:00:00\"]\n";
    let game = |tags: &str, moves: &str| {
        format!("{tags}[White \"A\"]\n[Black \"B\"]\n[UTCDate \"2026.12.01\"]\n\n{moves} 1/2-1/2\n")
    };
    let draw = "1. e4 e5";
    for (first, second, same) in [
        ((SITE_1, draw), (SITE_1, "1. e4 e5 2. Nf3"), true),
        ((SITE_1, draw), (SITE_2, draw), false),
        ((NOON, draw), (ONE, draw), false),
        ((NOON, draw), (NOON, draw), true),
        ((NOON, draw), ("", draw), true),
        ((SITE_1, draw), ("", draw), true),
        (("", draw), ("", "1. e4 c5"), false),
        (
            ("", draw),
            ("[FEN \"4k3/4p3/8/8/8/8/4P3/4K3 w - - 0 1\"]\n", draw),
            false,
        ),
    ] {
        for (a, b) in [(first, second), (second, first)] {
            let mut store = Store::open_in_memory().unwrap();
            insert_new(&mut store, &game(a.0, a.1));
            let again = insert(&mut store, &game(b.0, b.1));
            assert_eq!(
                matches!(again, Inserted::AlreadyPresent(_)),
                same,
                "{a:?} and {b:?}"
            );
        }
    }
    // Games without any tags are the same when the moves are.
    let mut store = Store::open_in_memory().unwrap();
    insert_new(&mut store, "1. e4 e5 *");
    assert!(matches!(
        insert(&mut store, "1. e4 e5 *"),
        Inserted::AlreadyPresent(_)
    ));
    insert_new(&mut store, "1. d4 *");
}

// Verifies: FR-IMP-08
#[test]
fn a_stored_game_takes_over_the_id_of_its_copy() {
    let mut store = Store::open_in_memory().unwrap();
    let with_id = |id: &str| format!("[Site \"https://lichess.org/{id}\"]\n\n1. e4 e5 *");
    let id = insert_new(&mut store, "1. e4 e5 *");
    assert_eq!(
        insert(&mut store, &with_id("AAAAAAA1")),
        Inserted::AlreadyPresent(id)
    );
    // Now the stored game is known to be the first one, so this is another.
    insert_new(&mut store, &with_id("AAAAAAA2"));
}

// Verifies: FR-IMP-08
#[test]
fn a_copy_matches_the_game_with_its_start_time_first() {
    let game = |tags: &str| format!("{tags}[UTCDate \"2026.12.01\"]\n\n1. e4 e5 *");
    let mut store = Store::open_in_memory().unwrap();
    insert_new(
        &mut store,
        &game("[Site \"https://lichess.org/AAAAAAA1\"]\n"),
    );
    let second = insert_new(
        &mut store,
        &game("[Site \"https://lichess.org/AAAAAAA2\"]\n[UTCTime \"13:00:00\"]\n"),
    );
    let copy = game("[UTCTime \"13:00:00\"]\n");
    assert_eq!(insert(&mut store, &copy), Inserted::AlreadyPresent(second));
}

// Verifies: FR-IMP-08
#[test]
fn what_little_is_known_of_the_date_tells_games_apart() {
    let mut store = Store::open_in_memory().unwrap();
    let game = |date: &str| format!("[Date \"{date}\"]\n\n1. e4 e5 1/2-1/2");
    insert_new(&mut store, &game("1987.??.??"));
    insert_new(&mut store, &game("1991.??.??"));
    let id = insert_new(&mut store, &game("????.??.??"));
    assert_eq!(
        insert(&mut store, "1. e4 e5 1/2-1/2"),
        Inserted::AlreadyPresent(id)
    );
}

// Verifies: FR-IMP-08
#[test]
fn an_unfinished_game_is_continued() {
    let mut store = Store::open_in_memory().unwrap();
    let game = |moves: &str| format!("[Site \"https://lichess.org/AAAAAAA1\"]\n\n{moves}");
    let id = insert_new(&mut store, &game("1. e4 e5 *"));
    let other_moves = insert(&mut store, &game("1. d4 d5 2. c4 1-0"));
    assert_eq!(other_moves, Inserted::AlreadyPresent(id));
    let finished = game("1. e4 e5 2. Nf3 {[%clk 0:01:00]} 1-0");
    assert_eq!(insert(&mut store, &finished), Inserted::Continued(id));
    assert_eq!(insert(&mut store, &finished), Inserted::AlreadyPresent(id));
    assert_eq!(
        insert(&mut store, &game("1. e4 e5 *")),
        Inserted::AlreadyPresent(id)
    );
    let games = store.games(&all(10)).unwrap().games;
    assert_eq!(games.len(), 1);
    assert_eq!((games[0].ply_count, games[0].result.as_str()), (3, "1-0"));
    assert_eq!(store.clocks(id).unwrap(), [None, None, Some(60_000)]);
}

// Verifies: FR-IMP-08
#[test]
fn a_continued_game_and_its_finished_copy_become_one() {
    let mut store = Store::open_in_memory().unwrap();
    let site = "[Site \"https://lichess.org/AAAAAAA1\"]\n";
    insert_new(&mut store, &format!("{site}\n1. e4 e5 *"));
    let finished = "1. e4 e5 2. Nf3 1-0";
    let from_file = insert_new(&mut store, finished);
    let again = insert(&mut store, &format!("{site}\n{finished}"));
    assert_eq!(again, Inserted::AlreadyPresent(from_file));
    assert_eq!(store.games(&all(10)).unwrap().games.len(), 1);
    // It took over the id.
    let again = insert(&mut store, &format!("{site}\n1. e4 e5 *"));
    assert_eq!(again, Inserted::AlreadyPresent(from_file));
}

// Verifies: FR-IMP-12
#[test]
fn a_barer_copy_that_ends_a_game_erases_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    let id = insert_new(
        &mut store,
        "[White \"A\"]\n[WhiteElo \"1500\"]\n[TimeControl \"60\"]\n\n1. e4 {[%clk 0:00:59]} e5 *",
    );
    let ended = insert(&mut store, "[White \"A\"]\n\n1. e4 e5 1-0");
    assert_eq!(ended, Inserted::Continued(id));
    let game = store.games(&all(1)).unwrap().games.remove(0);
    assert_eq!((game.result.as_str(), game.white_elo), ("1-0", Some(1500)));
    assert_eq!(store.clocks(id).unwrap(), [Some(59_000), None]);
    let (pgn, time_control): (String, String) = store
        .conn
        .query_row("SELECT pgn, time_control FROM games", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert!(pgn.contains("%clk"));
    assert_eq!(time_control, "60");
}

// Verifies: FR-IMP-08
#[test]
fn dates_and_names_are_the_same_however_programs_write_them() {
    let mut store = Store::open_in_memory().unwrap();
    let id = insert_new(&mut store, "[White \"\"]\n[Date \"2026.1.5\"]\n\n1. e4 *");
    let same = insert(
        &mut store,
        "[White \"?\"]\n[Date \"2026.01.05\"]\n\n1. e4 *",
    );
    assert_eq!(same, Inserted::AlreadyPresent(id));
    let game = store.games(&all(1)).unwrap().games.remove(0);
    assert_eq!(
        (game.white.as_str(), game.played_on.as_deref()),
        ("?", Some("2026-01-05"))
    );
}

// Verifies: FR-IMP-12
#[test]
fn clocks_are_added_from_a_later_copy() {
    let mut store = Store::open_in_memory().unwrap();
    let id = insert_new(&mut store, "1. e4 e5 1-0");
    let with_clocks = "[TimeControl \"60\"]\n\n1. e4 {[%clk 0:00:59]} e5 1-0";
    assert_eq!(
        insert(&mut store, with_clocks),
        Inserted::AlreadyPresent(id)
    );
    assert_eq!(store.clocks(id).unwrap(), [Some(59_000), None]);
}

#[test]
fn a_failed_batch_stores_nothing() {
    let mut store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute_batch(
            "CREATE TRIGGER full BEFORE INSERT ON games WHEN new.white = 'C'
             BEGIN SELECT raise(ABORT, 'disk full'); END;",
        )
        .unwrap();
    let pgns = ["[White \"A\"]\n\n1. e4 *", "[White \"C\"]\n\n1. e4 *"];
    let parsed = pgns.map(parse);
    let games: Vec<_> = pgns
        .iter()
        .zip(&parsed)
        .map(|(pgn, parsed)| NewGame {
            source: "pgn",
            pgn,
            parsed,
        })
        .collect();
    assert!(store.insert_games(&games).is_err());
    assert_eq!(store.games(&all(10)).unwrap().games, []);
}

// Verifies: FR-IMP-12
#[test]
fn clocks_are_stored_per_move() {
    let pgn = "[TimeControl \"60+1\"]\n\n1. e4 {[%clk 0:00:59]} e5 {[%clk 0:00:58.5]} 2. d4 {[%clk 0:00:50]} d5 *";
    let mut store = Store::open_in_memory().unwrap();
    let id = insert_new(&mut store, pgn);
    let clocks = store.clocks(id).unwrap();
    assert_eq!(clocks, [Some(59_000), Some(58_500), Some(50_000), None]);
    assert_eq!(
        time_spent(Some("60+1"), chesson_core::STARTING_FEN, &clocks),
        parse(pgn).time_spent()
    );
}

#[test]
fn a_write_and_a_read_at_the_same_time_both_succeed() {
    let dir = TempDir::new("read-write");
    let path = dir.0.join("profile.sqlite");
    let mut writer = Store::open(&path).unwrap();
    let mut reader = Store::open(&path).unwrap();
    insert_new(&mut writer, "1. e4 *");
    let read = reader.conn.transaction().unwrap();
    let count = |conn: &Connection| -> i64 {
        conn.query_row("SELECT count(*) FROM games", [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(count(&read), 1);
    insert_new(&mut writer, "1. d4 *");
    assert_eq!(count(&read), 1);
    drop(read);
    assert_eq!(count(&reader.conn), 2);
}

#[test]
fn a_new_library_can_be_opened_by_many_at_once() {
    let dir = TempDir::new("open-together");
    for round in 0..20 {
        let path = dir.0.join(format!("{round}.sqlite"));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| Store::open(&path).unwrap());
            }
        });
    }
}

#[test]
fn opening_needs_no_wait_while_another_connection_writes() {
    let dir = TempDir::new("open-while-writing");
    let path = dir.0.join("profile.sqlite");
    let mut writer = Store::open(&path).unwrap();
    let held = writer
        .conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let started = Instant::now();
    Store::open(&path).unwrap();
    assert!(started.elapsed() < BUSY_TIMEOUT / 2);
    drop(held);
}

#[test]
fn a_second_writer_waits_for_the_first() {
    let dir = TempDir::new("two-writers");
    let path = dir.0.join("profile.sqlite");
    let mut first = Store::open(&path).unwrap();
    let mut second = Store::open(&path).unwrap();
    let held = first
        .conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let (started, wait) = mpsc::channel();
    let waiting = std::thread::spawn(move || {
        started.send(()).unwrap();
        insert_new(&mut second, "1. e4 *")
    });
    wait.recv().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    held.commit().unwrap();
    waiting.join().unwrap();
}

mod migrations {
    use super::*;
    use crate::migrate::{FIRST_VERSION, STEPS};

    const CURRENT: usize = FIRST_VERSION + STEPS.len() - 1;
    const NEXT: &str = "ALTER TABLE games ADD COLUMN note TEXT;";

    fn open(path: &Path, more: &[&'static str]) -> Result<Store, StoreError> {
        let steps = [STEPS, more].concat();
        let backups = path.with_file_name("backups");
        Store::init(
            Connection::open(path).unwrap(),
            Some((path, &backups)),
            &steps,
        )
    }

    fn library(dir: &TempDir) -> PathBuf {
        let path = dir.0.join("profile.sqlite");
        insert_new(&mut Store::open(&path).unwrap(), PGN);
        path
    }

    #[test]
    fn a_new_library_needs_no_backup() {
        let dir = TempDir::new("new");
        let path = library(&dir);
        let store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), CURRENT);
        assert_eq!(store.games(&all(10)).unwrap().games.len(), 1);
        assert!(!dir.0.join("backups").exists());
    }

    // Verifies: FR-DAT-07
    #[test]
    fn a_backup_is_made_before_a_migration() {
        let dir = TempDir::new("backup");
        let path = library(&dir);
        let before = CURRENT;
        let migrated = open(&path, &[NEXT]).unwrap();
        assert_eq!(migrated.schema_version().unwrap(), before + 1);
        assert_eq!(migrated.games(&all(10)).unwrap().games.len(), 1);

        let backups: Vec<_> = std::fs::read_dir(dir.0.join("backups"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(
            backups,
            [dir.0.join(format!("backups/profile-v{before}.sqlite"))]
        );
        // The backup is a complete library that this version opens.
        let backup = Store::open(&backups[0]).unwrap();
        assert_eq!(backup.schema_version().unwrap(), before);
        assert_eq!(backup.games(&all(10)).unwrap().games.len(), 1);
    }

    // Verifies: FR-DAT-07
    #[test]
    fn connections_that_migrate_together_keep_the_old_backup() {
        let dir = TempDir::new("migrate-together");
        let path = library(&dir);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| open(&path, &[NEXT]).unwrap());
            }
        });
        let version = CURRENT;
        let backup = dir.0.join(format!("backups/profile-v{version}.sqlite"));
        assert_eq!(
            Store::open(backup).unwrap().schema_version().unwrap(),
            version
        );
    }

    // Verifies: FR-DAT-07
    #[test]
    fn a_failed_migration_leaves_the_library_as_it_was() {
        let orphan = "INSERT INTO game_positions (game_id, ply, key) VALUES (99, 0, 0);";
        for (name, failing) in [
            ("sql", "DELETE FROM games; SELECT * FROM missing;"),
            ("orphan", orphan),
        ] {
            let dir = TempDir::new(&format!("failed-{name}"));
            let path = library(&dir);
            // The step before the failing one is undone as well.
            let Err(StoreError::Migration { backup, .. }) = open(&path, &[NEXT, failing]) else {
                panic!("expected a failed migration")
            };
            assert!(backup.unwrap().exists());
            let store = Store::open(&path).unwrap();
            assert_eq!(store.schema_version().unwrap(), CURRENT);
            assert_eq!(store.games(&all(10)).unwrap().games.len(), 1);
            assert!(store.conn.prepare("SELECT note FROM games").is_err());
        }
    }

    // Verifies: FR-DAT-07
    #[test]
    fn without_a_backup_nothing_is_migrated() {
        let dir = TempDir::new("no-backup");
        let path = library(&dir);
        std::fs::write(dir.0.join("backups"), "a file in the way").unwrap();
        assert!(matches!(open(&path, &[NEXT]), Err(StoreError::Backup(_))));
        let version = Store::open(&path).unwrap().schema_version().unwrap();
        assert_eq!(version, CURRENT);
    }

    /// What a test version of the app left, with some tables, a view and an index.
    fn old_library(dir: &TempDir) -> PathBuf {
        let path = dir.0.join("old.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TABLE games (id INTEGER PRIMARY KEY AUTOINCREMENT, pgn TEXT);
                 CREATE TABLE \"odd \"\"name\" (game INTEGER REFERENCES games (id));
                 CREATE INDEX games_players ON games (pgn);
                 CREATE VIEW counted_games AS SELECT * FROM games;
                 INSERT INTO games (pgn) VALUES ('1. e4 *');
                 CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
                 INSERT INTO kv VALUES ('offline', '1'), ('last_review', '1');
                 INSERT INTO \"odd \"\"name\" VALUES (1);
                 PRAGMA application_id = 0x4368736e;
                 PRAGMA user_version = 2;",
            )
            .unwrap();
        path
    }

    // No schema is released before the launch. From then on there is a test for each one:
    // https://github.com/Shumini/Chesson/issues/149
    // Verifies: FR-DAT-07, NFR-REL-04
    #[test]
    fn a_library_of_a_test_version_starts_again_and_is_kept_as_a_backup() {
        let dir = TempDir::new("test-version");
        let path = old_library(&dir);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| Store::open(&path).unwrap());
            }
        });
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), CURRENT);
        assert_eq!(store.games(&all(10)).unwrap().games.len(), 0);
        // The player still wants the app offline. What named a game is gone with the games.
        assert_eq!(store.setting("offline").unwrap().as_deref(), Some("1"));
        assert_eq!(store.setting("last_review").unwrap(), None);
        assert_eq!(insert_new(&mut store, PGN), 1);
        let schema = |conn: &Connection| {
            conn.prepare("SELECT name, sql FROM sqlite_schema ORDER BY name")
                .unwrap()
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap()
                .collect::<Result<Vec<(String, Option<String>)>, _>>()
                .unwrap()
        };
        let new = Store::open_in_memory().unwrap();
        assert_eq!(schema(&store.conn), schema(&new.conn));

        let backup = Connection::open(dir.0.join("backups/old-v2.sqlite")).unwrap();
        let pgn: String = backup
            .query_row("SELECT pgn FROM games", [], |row| row.get(0))
            .unwrap();
        assert_eq!(pgn, "1. e4 *");
    }

    #[test]
    fn libraries_from_a_newer_version_and_other_databases_are_left_alone() {
        let dir = TempDir::new("foreign");
        let path = library(&dir);
        drop(open(&path, &[NEXT]).unwrap());
        assert!(matches!(Store::open(&path), Err(StoreError::TooNew { .. })));

        for version in [0, 1, 7] {
            let other = dir.0.join(format!("other-{version}.sqlite"));
            Connection::open(&other)
                .unwrap()
                .execute_batch(&format!(
                    "CREATE TABLE theirs (x); PRAGMA user_version = {version};"
                ))
                .unwrap();
            let before = std::fs::read(&other).unwrap();
            assert!(matches!(Store::open(&other), Err(StoreError::NotAProfile)));
            assert_eq!(std::fs::read(&other).unwrap(), before);
        }
    }
}

// Verifies: NFR-PERF-12
#[test]
fn many_games_with_the_same_content_are_stored_quickly() {
    let mut store = Store::open_in_memory().unwrap();
    let games: Vec<String> = (0..20_000)
        .map(|i| format!("[Site \"https://lichess.org/{i:08}\"]\n\n1. e4 *"))
        .collect();
    let parsed: Vec<_> = games.iter().map(|pgn| parse(pgn)).collect();
    let new: Vec<_> = games
        .iter()
        .zip(&parsed)
        .map(|(pgn, parsed)| NewGame {
            source: "pgn",
            pgn,
            parsed,
        })
        .collect();
    let started = std::time::Instant::now();
    let inserted = store.insert_games(&new).unwrap();
    assert!(inserted.iter().all(|i| matches!(i, Inserted::New(_))));
    // Comparing each game with all others took far longer than this.
    let seconds = started.elapsed().as_secs_f32();
    assert!(seconds < 8.0, "took {seconds} s");
}

// Verifies: NFR-REL-08
#[test]
fn a_drive_that_gives_nothing_back_counts_as_damage() {
    let failed =
        |code| StoreError::from(rusqlite::Error::SqliteFailure(ffi::Error::new(code), None));
    assert!(matches!(
        failed(ffi::SQLITE_IOERR_READ),
        StoreError::Damaged
    ));
    assert!(matches!(
        failed(ffi::SQLITE_IOERR_SHORT_READ),
        StoreError::Damaged
    ));
    assert!(matches!(
        failed(ffi::SQLITE_IOERR_WRITE),
        StoreError::Sql(_)
    ));
}

/// The newest games, up to `limit`.
fn all(limit: u32) -> GameQuery {
    GameQuery {
        limit,
        ..GameQuery::default()
    }
}
