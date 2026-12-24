//! Games from the Lichess database come out of the library as they went in.
//!
//! `.github/workflows/lichess-soak.yml` runs this on 1,000,000 games. To run it by hand, unpack a file from
//! <https://database.lichess.org> and name it in `CHESSON_LICHESS_PGN`, with the
//! number of games to read in `CHESSON_LICHESS_GAMES`. Without them, the test does nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    env,
    fs::File,
    io::{BufRead, BufReader},
};

use chesson_import::{Cancel, End, Report, Source, Totals, import};
use chesson_store::Store;
use rusqlite::Connection;

/// Games per import. Each goes into a new library, so that the test needs little disk space.
const BATCH: u64 = 50_000;

// Verifies: NFR-FUNC-03
#[test]
fn games_of_the_lichess_database_round_trip() {
    let Some(path) = env::var_os("CHESSON_LICHESS_PGN") else {
        return;
    };
    let wanted: u64 = env::var("CHESSON_LICHESS_GAMES")
        .expect("how many games to read")
        .parse()
        .unwrap();
    let mut file = BufReader::new(File::open(path).unwrap());
    let mut done = 0;
    while done < wanted {
        let games: Vec<String> = (0..BATCH.min(wanted - done))
            .map(|_| next_game(&mut file).expect("the file has too few games"))
            .collect();
        round_trip(&games);
        done += games.len() as u64;
    }
    println!("{done} games round-tripped");
}

/// The next game of a Lichess file: tags, a blank line, moves, a blank line. Cut without the code under test.
fn next_game(file: &mut impl BufRead) -> Option<String> {
    let mut game = String::new();
    let mut parts = 0;
    while parts < 2 {
        let start = game.len();
        if file.read_line(&mut game).unwrap() == 0 {
            break;
        }
        if game[start..].trim().is_empty() {
            parts += u32::from(!game.trim().is_empty());
        }
    }
    let game = game.trim();
    (!game.is_empty()).then(|| game.to_owned())
}

fn round_trip(games: &[String]) {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("profile.sqlite");
    let mut store = Store::open(&library).unwrap();
    let source = Source::Text(games.join("\n\n"));
    let mut report = Report::default();
    let end = import(
        &mut store,
        &[source],
        &mut report,
        &Cancel::default(),
        |_| {},
    );
    assert!(matches!(end, End::Finished));
    assert_eq!(report.broken, []);
    let all_stored = Totals {
        read: games.len() as u64,
        stored: games.len() as u64,
        ..Totals::default()
    };
    assert_eq!(report.totals, all_stored);

    let conn = Connection::open(&library).unwrap();
    let mut stored = conn.prepare("SELECT pgn FROM games ORDER BY id").unwrap();
    let mut stored = stored.query_map([], |row| row.get::<_, String>(0)).unwrap();
    for game in games {
        assert_eq!(&stored.next().unwrap().unwrap(), game);
    }
    assert!(stored.next().is_none());
}
