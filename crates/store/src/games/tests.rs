use chesson_core::PgnGames;

use super::*;
use crate::NewGame;

/// A store with games of (white, black, date, time control, result).
fn store(games: &[(&str, &str, &str, &str, &str)]) -> Store {
    let mut store = Store::open_in_memory().unwrap();
    for (white, black, date, time_control, result) in games {
        let pgn = format!(
            "[White \"{white}\"]\n[Black \"{black}\"]\n[Date \"{date}\"]\n\
             [TimeControl \"{time_control}\"]\n\n1. e4 {result}"
        );
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &game.parse().unwrap(),
        };
        store.insert_games(&[game]).unwrap();
    }
    store
}

fn sample() -> Store {
    store(&[
        ("Anna", "bob", "2026.01.02", "60", "1-0"),
        ("carl", "Anna", "2026.01.03", "180+2", "0-1"),
        ("Bob", "Dora_1", "????.??.??", "?", "*"),
        ("?", "100%", "2026.01.01", "1/86400", "1/2-1/2"),
    ])
}

/// The ids of the matching games. The games of `sample` are 1 to 4.
fn ids(store: &Store, query: GameQuery) -> Vec<i64> {
    let page = store
        .games(&GameQuery {
            limit: 100,
            ..query
        })
        .unwrap();
    assert_eq!(page.total as usize, page.games.len());
    page.games.iter().map(|game| game.id).collect()
}

// Verifies: FR-DB-01
#[test]
fn games_are_filtered() {
    let store = sample();
    let by_player = |player: &str| GameQuery {
        player: player.to_owned(),
        ..GameQuery::default()
    };
    assert_eq!(ids(&store, GameQuery::default()), [2, 1, 4, 3]);
    assert_eq!(ids(&store, by_player(" anna ")), [2, 1]);
    assert_eq!(ids(&store, by_player("bob")), [1, 3]);
    // Not wildcards.
    assert_eq!(ids(&store, by_player("%")), [4]);
    assert_eq!(ids(&store, by_player("a_1")), [3]);
    let blitz = GameQuery {
        speed: Some(Speed::Blitz),
        ..GameQuery::default()
    };
    assert_eq!(ids(&store, blitz), [2]);
    let anna_won_as_white = GameQuery {
        result: Some("1-0".to_owned()),
        ..by_player("Anna")
    };
    assert_eq!(ids(&store, anna_won_as_white), [1]);
}

// Verifies: FR-DB-01
#[test]
fn games_are_sorted_with_the_unknown_last() {
    let store = sample();
    let sorted = |sort, ascending| {
        let query = GameQuery {
            sort,
            ascending,
            ..GameQuery::default()
        };
        ids(&store, query)
    };
    assert_eq!(sorted(GameSort::Date, true), [4, 1, 2, 3]);
    assert_eq!(sorted(GameSort::White, true), [1, 3, 2, 4]);
    assert_eq!(sorted(GameSort::White, false), [2, 3, 1, 4]);
    assert_eq!(sorted(GameSort::Black, true), [4, 2, 1, 3]);
    assert_eq!(sorted(GameSort::Result, true), [2, 1, 4, 3]);
    assert_eq!(sorted(GameSort::Speed, true), [1, 2, 4, 3]);
    assert_eq!(sorted(GameSort::Speed, false), [4, 2, 1, 3]);
}

#[test]
fn a_window_of_the_list_is_read() {
    let query = GameQuery {
        offset: 1,
        limit: 2,
        ..GameQuery::default()
    };
    let page = sample().games(&query).unwrap();
    assert_eq!(page.total, 4);
    let ids: Vec<_> = page.games.iter().map(|game| game.id).collect();
    assert_eq!(ids, [1, 4]);
    assert_eq!(page.games[0].speed, Some(Speed::Bullet));
    assert_eq!(page.games[0].time_control.as_deref(), Some("60"));
}

#[test]
fn players_are_found_and_sorted_in_any_script_and_case() {
    let mut store = Store::open_in_memory().unwrap();
    let names = ["Åsa Öberg", "иванов", "Иванова", "100%_a", "zoe"];
    for name in names {
        let pgn = format!("[White \"{name}\"]\n\n1. e4 *\n");
        let parsed = PgnGames::new(pgn.as_bytes())
            .next()
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &parsed,
        };
        store.insert_games(&[game]).unwrap();
    }
    let found = |player: &str| -> Vec<String> {
        let query = GameQuery {
            player: player.into(),
            sort: GameSort::White,
            ascending: true,
            limit: 10,
            ..GameQuery::default()
        };
        let games = store.games(&query).unwrap().games;
        games.into_iter().map(|game| game.white).collect()
    };
    assert_eq!(found("åsa ö"), ["Åsa Öberg"]);
    assert_eq!(found("ИВАНОВ"), ["иванов", "Иванова"]);
    assert_eq!(found("%_"), ["100%_a"]);
    assert_eq!(
        found(""),
        ["100%_a", "zoe", "Åsa Öberg", "иванов", "Иванова"]
    );
}
