//! The library survives when the app is killed in the middle of an import.

#![allow(clippy::unwrap_used)]

use std::{
    env,
    fmt::Write as _,
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use chesson_import::{Cancel, End, Report, Source, import};
use chesson_store::Store;
use rusqlite::Connection;

const DIR: &str = "CHESSON_TEST_KILLED_IMPORT";
/// What the child prints each time it has stored new games.
const STORING: &str = "new games stored";
const GAMES: i64 = 20_000;

/// Not a test of its own: `an_import_survives_being_killed` runs it in another process.
#[test]
fn child() {
    let Some(dir) = env::var_os(DIR) else { return };
    let dir = Path::new(&dir);
    let mut store = Store::open(dir.join("profile.sqlite")).unwrap();
    let source = Source::File(dir.join("games.pgn"));
    let mut report = Report::default();
    let end = import(
        &mut store,
        &[source],
        &mut report,
        &Cancel::default(),
        |report| {
            let totals = report.totals;
            if totals.stored > 0 {
                println!("{STORING}");
            }
        },
    );
    assert!(matches!(end, End::Finished));
}

// Verifies: NFR-REL-03
#[test]
fn an_import_survives_being_killed() {
    // The scheduled run kills it 1,000 times.
    let kills: u32 = env::var("CHESSON_KILLS").map_or(10, |n| n.parse().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut pgn = String::new();
    for i in 0..GAMES {
        write!(
            pgn,
            "[White \"{i}\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 *\n\n"
        )
        .unwrap();
    }
    fs::write(dir.path().join("games.pgn"), pgn).unwrap();
    let start = || {
        Command::new(env::current_exe().unwrap())
            .args(["--exact", "child", "--nocapture"])
            .env(DIR, dir.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let library = dir.path().join("profile.sqlite");
    let mut before = 0;
    let mut interrupted = 0;
    for round in 0..kills {
        let mut child = start();
        // Killed at a different moment each time, while it goes on storing.
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(lines.any(|line| line.unwrap().contains(STORING)));
        thread::sleep(Duration::from_millis(u64::from(round * 37 % 200)));
        child.kill().unwrap();
        child.wait().unwrap();

        drop(Store::open(&library).unwrap());
        let games = check(&library);
        assert!(games > before, "games were lost");
        before = games;
        if games < GAMES {
            interrupted += 1;
        } else {
            // Start again, so that the next kills have something to interrupt.
            fs::remove_file(&library).unwrap();
            before = 0;
        }
    }
    assert!(
        interrupted * 2 > kills,
        "only {interrupted} imports were interrupted"
    );
    assert!(start().wait_with_output().unwrap().status.success());
    assert_eq!(check(&library), GAMES);
}

/// Checks that the file is sound and every game complete. Returns the number of games.
fn check(library: &Path) -> i64 {
    let conn = Connection::open(library).unwrap();
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    let state: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(state, "ok");
    let incomplete = count(
        "SELECT count(*) FROM games WHERE ply_count + 1 <>
         (SELECT count(*) FROM game_positions WHERE game_id = games.id)",
    );
    assert_eq!(incomplete, 0);
    count("SELECT count(*) FROM games")
}
