//! PGN files in the format of each program that players export from are imported without loss.
//!
//! `scid.pgn` was exported by SCID 4.7.4. The others were written by hand in the format of their program.

#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
};

use chesson_import::{Cancel, Report, Source, Totals, import};
use chesson_store::Store;
use rusqlite::Connection;

struct Game {
    pgn: String,
    half_moves: i64,
    clocks: Vec<Option<u64>>,
}

/// Imports the file and reads its games back from the library, in the order of the file.
fn round_trip(name: &str) -> Vec<Game> {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("profile.sqlite");
    let mut store = Store::open(&library).unwrap();
    let sources = [Source::File(path(name))];
    let mut report = Report::default();
    import(
        &mut store,
        &sources,
        &mut report,
        &Cancel::default(),
        |_| {},
    );
    assert_eq!((report.broken, report.unreadable), (vec![], vec![]));
    let all_stored = Totals {
        read: report.totals.read,
        stored: report.totals.read,
        ..Totals::default()
    };
    assert_eq!(report.totals, all_stored);

    let conn = Connection::open(&library).unwrap();
    let mut games = conn
        .prepare("SELECT id, pgn, ply_count FROM games ORDER BY id")
        .unwrap();
    games
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| {
            let (id, pgn, half_moves) = row.unwrap();
            Game {
                pgn,
                half_moves,
                clocks: store.clocks(id).unwrap(),
            }
        })
        .collect()
}

fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/programs")
        .join(name)
}

fn read(name: &str) -> Vec<u8> {
    fs::read(path(name)).unwrap()
}

/// Checks that the stored games are the whole file: tags, moves, comments, variations and signs.
fn assert_nothing_lost(text: &str, games: &[Game], half_moves: &[i64]) {
    let mut rest = text;
    for game in games {
        rest = rest.trim_start().strip_prefix(&game.pgn).unwrap();
    }
    assert_eq!(rest.trim(), "");
    let stored: Vec<_> = games.iter().map(|game| game.half_moves).collect();
    assert_eq!(stored, half_moves);
}

// Verifies: NFR-COMP-02, NFR-FUNC-03, FR-IMP-12
#[test]
fn lichess() {
    let games = round_trip("lichess.pgn");
    let text = String::from_utf8(read("lichess.pgn")).unwrap();
    assert_nothing_lost(&text, &games, &[7, 3, 0]);
    let seconds = [180, 180, 181, 178, 182, 175, 183].map(|s| Some(s * 1000));
    assert_eq!(games[0].clocks, seconds);
}

// Verifies: NFR-COMP-02, NFR-FUNC-03, FR-IMP-12
#[test]
fn chess_com() {
    let games = round_trip("chesscom.pgn");
    let text = String::from_utf8(read("chesscom.pgn")).unwrap();
    assert_nothing_lost(&text, &games, &[4, 3]);
    assert_eq!(games[0].clocks, [59_900, 59_300, 58_100, 57_000].map(Some));
    let daily = [(71, 58, 20), (70, 12, 3), (60, 0, 0)];
    assert_eq!(
        games[1].clocks,
        daily.map(|(h, m, s)| Some((h * 3600 + m * 60 + s) * 1000))
    );
}

// Verifies: NFR-COMP-02, NFR-FUNC-03
#[test]
fn chessbase() {
    let games = round_trip("chessbase.pgn");
    // Older versions write Windows-1252, where these letters have the same numbers as in Unicode.
    let text: String = read("chessbase.pgn").into_iter().map(char::from).collect();
    assert_nothing_lost(&text, &games, &[14, 1]);
    assert!(games[0].pgn.contains("Müller, Jörg"));
}

// Verifies: NFR-COMP-02, NFR-FUNC-03, FR-IMP-12
#[test]
fn scid() {
    let games = round_trip("scid.pgn");
    let text = String::from_utf8(read("scid.pgn")).unwrap();
    assert_nothing_lost(&text, &games, &[33, 8, 4]);
    // SCID breaks lines inside comments, also between `%clk` and the time.
    let seconds = [181, 180, 179, 178, 175, 177, 170, 171].map(|s| Some(s * 1000));
    assert_eq!(games[1].clocks, seconds);
}
