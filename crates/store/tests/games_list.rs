//! Pages of the games list in a library of many games: the right rows in the right order, and read fast enough.
//!
//! `cargo test` uses a small library and checks the rows only. `.github/workflows/import-soak.yml` runs this in release
//! mode with `CHESSON_LIST_GAMES=50000`, the size of test data set TD-1, and also times the pages.

#![allow(clippy::unwrap_used)]

use std::{
    env,
    fmt::Write as _,
    path::Path,
    time::{Duration, Instant},
};

use chesson_core::PgnGames;
use chesson_store::{GameFilter, GameQuery, GameSort, NewGame, Outcome, Store};

const ROWS: u32 = 100;
/// How long one page may take when timed. An alarm for a query that has become much slower, not a target: a page takes
/// 0.1 to 0.2 s on four cores, and CI's computers are slower and busy.
const LIMIT: Duration = Duration::from_millis(1500);

/// The day that comes `day` days after the first of January 1900, in a calendar of 28-day months.
fn date(day: u32) -> String {
    let (year, month) = (1900 + day / 336, day / 28 % 12 + 1);
    format!("{year}-{month:02}-{:02}", day % 28 + 1)
}

/// A library of games of 80 half-moves with a clock and an evaluation each. Every game has its own day, and the
/// days are not in the order of the imports. White is one of 100 players.
fn library(path: &Path, games: u32) -> Store {
    let mut moves = String::new();
    for ply in 0..80 {
        let number = ply / 2 + 1;
        let (dots, san) = match ply % 4 {
            0 => (".", "Nf3"),
            1 => ("...", "Nf6"),
            2 => (".", "Ng1"),
            _ => ("...", "Ng8"),
        };
        write!(
            moves,
            "{number}{dots} {san} {{ [%eval 0.{ply:02}] [%clk 0:{:02}:00] }} ",
            59 - number
        )
        .unwrap();
    }
    let mut store = Store::open(path).unwrap();
    let all: Vec<u32> = (0..games).collect();
    for chunk in all.chunks(1000) {
        let pgns: Vec<String> = chunk
            .iter()
            .map(|i| {
                // 7,919 shares no factor with the number of games, so every day comes once.
                let day = date(i * 7919 % games).replace('-', ".");
                format!(
                    "[White \"player{:02}\"]\n[Black \"rival{i}\"]\n[Date \"{day}\"]\n[WhiteElo \"1500\"]\n\
                     [BlackElo \"1510\"]\n[TimeControl \"600+5\"]\n[Result \"1-0\"]\n\n{moves}1-0",
                    i % 100
                )
            })
            .collect();
        let parsed: Vec<_> = pgns
            .iter()
            .map(|pgn| PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap())
            .map(|game| game.parse().unwrap())
            .collect();
        let new: Vec<_> = pgns
            .iter()
            .zip(&parsed)
            .map(|(pgn, parsed)| NewGame {
                source: "pgn",
                pgn,
                parsed,
            })
            .collect();
        store.insert_games(&new).unwrap();
    }
    store
}

// Verifies: FR-DB-01
#[test]
fn pages_of_a_big_library_are_right_and_fast() {
    let timed = env::var("CHESSON_LIST_GAMES").ok();
    let games: u32 = timed.as_deref().map_or(500, |n| n.parse().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut store = library(&dir.path().join("profile.sqlite"), games);

    // One of the 100 players, who won all of their games with White.
    store.mark_my_name("player07", true).unwrap();

    let newest = GameQuery {
        limit: ROWS,
        ..GameQuery::default()
    };
    let middle = GameQuery {
        offset: games / 2,
        ..newest.clone()
    };
    let by_white = GameQuery {
        sort: GameSort::White,
        ascending: true,
        ..middle.clone()
    };
    let one_player = GameQuery {
        filter: GameFilter {
            player: "PLAYER07".to_owned(),
            ..GameFilter::default()
        },
        ..newest.clone()
    };
    let won = GameQuery {
        filter: GameFilter {
            outcome: Some(Outcome::Won),
            ..GameFilter::default()
        },
        ..newest.clone()
    };
    for (name, query) in [
        ("the newest games", newest),
        ("a page from the middle", middle),
        ("a page from the middle, by White's name", by_white),
        ("one player's games", one_player),
        ("the games that the player won", won),
    ] {
        let page = store.games(&query).unwrap();
        assert_eq!(page.counts.library, games);
        let is_filtered = query.filter != GameFilter::default();
        if is_filtered {
            assert_eq!(page.total, games / 100);
            assert_eq!(page.games.len(), page.total.min(ROWS) as usize);
            assert!(page.games.iter().all(|game| game.white == "player07"));
        } else {
            assert_eq!(page.total, games);
            assert_eq!(page.games.len(), ROWS as usize);
        }
        if query.sort == GameSort::White {
            // 100 players with as many games each, and of each player the newest import first.
            let each = games / 100;
            for (row, game) in (query.offset..).zip(&page.games) {
                assert_eq!(game.white, format!("player{:02}", row / each));
                assert_eq!(
                    game.black,
                    format!("rival{}", (each - 1 - row % each) * 100 + row / each)
                );
            }
        } else if !is_filtered {
            let days: Vec<_> = page
                .games
                .iter()
                .map(|game| game.played_on.clone().unwrap())
                .collect();
            let expected: Vec<_> = (query.offset..query.offset + ROWS)
                .map(|row| date(games - 1 - row))
                .collect();
            assert_eq!(days, expected);
        }

        if timed.is_some() {
            let mut took: Vec<Duration> = (0..5)
                .map(|_| {
                    let started = Instant::now();
                    store.games(&query).unwrap();
                    started.elapsed()
                })
                .collect();
            took.sort();
            println!("{name}: {:.0?}, slowest {:.0?}", took[2], took[4]);
            assert!(took[2] < LIMIT, "{name} took {:.0?}", took[2]);
        }
    }
}
