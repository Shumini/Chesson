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
fn only(filter: GameFilter) -> GameQuery {
    GameQuery {
        filter,
        ..GameQuery::default()
    }
}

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
    let by_player = |player: &str| {
        only(GameFilter {
            player: player.to_owned(),
            ..GameFilter::default()
        })
    };
    assert_eq!(ids(&store, GameQuery::default()), [2, 1, 4, 3]);
    assert_eq!(ids(&store, by_player(" anna ")), [2, 1]);
    assert_eq!(ids(&store, by_player("bob")), [1, 3]);
    // Not wildcards.
    assert_eq!(ids(&store, by_player("%")), [4]);
    assert_eq!(ids(&store, by_player("a_1")), [3]);
    let blitz = only(GameFilter {
        speed: Some(Speed::Blitz),
        ..GameFilter::default()
    });
    assert_eq!(ids(&store, blitz), [2]);
}

/// Anna's games with both colours and every result, and games of other people. She is known by her own name, by an
/// account and by a club name.
fn games_of_anna() -> Store {
    let mut store = store(&[
        ("Anna", "Bob", "2026.01.01", "60", "1-0"),
        ("Bob", "Anna", "2026.01.02", "60", "1-0"),
        ("Bob", "Lindqvist, A.", "2026.01.03", "180+2", "0-1"),
        ("anna_77", "Carl", "2026.01.04", "180+2", "0-1"),
        ("Carl", "ANNA", "2026.01.05", "180+2", "1/2-1/2"),
        ("Anna", "Carl", "2026.01.06", "?", "*"),
        ("Bob", "Carl", "2026.01.07", "180+2", "1-0"),
        ("Bob", "Carl", "2026.01.08", "60", "1/2-1/2"),
    ]);
    store.set_profile_name("Anna").unwrap();
    store.add_account("lichess", "Anna_77", "{}").unwrap();
    store.mark_my_name("A. Lindqvist", true).unwrap();
    store
}

fn with_outcome(outcome: Outcome) -> GameFilter {
    GameFilter {
        outcome: Some(outcome),
        ..GameFilter::default()
    }
}

// Verifies: FR-DB-01, FR-IMP-10
#[test]
fn games_are_filtered_by_how_they_ended_for_the_player() {
    let store = games_of_anna();
    // With either colour, and none of other people.
    assert_eq!(ids(&store, only(with_outcome(Outcome::Won))), [3, 1]);
    assert_eq!(ids(&store, only(with_outcome(Outcome::Lost))), [4, 2]);
    assert_eq!(ids(&store, only(with_outcome(Outcome::Drawn))), [5]);
    let won_against_bob_in_blitz = GameFilter {
        player: "bob".to_owned(),
        speed: Some(Speed::Blitz),
        ..with_outcome(Outcome::Won)
    };
    assert_eq!(ids(&store, only(won_against_bob_in_blitz)), [3]);

    // Every game says the same as the filter that finds it.
    let all = GameQuery {
        limit: 100,
        ..GameQuery::default()
    };
    for game in store.games(&all).unwrap().games {
        for outcome in [Outcome::Won, Outcome::Drawn, Outcome::Lost] {
            let found = ids(&store, only(with_outcome(outcome))).contains(&game.id);
            assert_eq!(found, game.outcome == Some(outcome), "{game:?}");
        }
    }
}

// Verifies: FR-DB-01
#[test]
fn every_choice_of_a_filter_has_its_number_of_games() {
    let mut store = games_of_anna();
    let counts = |store: &Store, query: &GameQuery| store.games(query).unwrap().counts;
    let everything = counts(&store, &GameQuery::default());
    assert_eq!((everything.library, everything.any_mine), (8, true));
    let (outcomes, times) = (everything.outcomes, everything.times);
    assert_eq!(
        (outcomes.all, outcomes.won, outcomes.drawn, outcomes.lost),
        (8, 2, 1, 2)
    );
    // Only the kinds that she has games of.
    let clock = |seconds, increment| Pace::Clock { seconds, increment };
    let of = |speed, games, pace| SpeedCount {
        speed,
        games,
        paces: vec![(pace, games)],
    };
    assert_eq!(times.all, 8);
    assert_eq!(
        times.speeds,
        [
            of(Speed::Bullet, 3, clock(60, 0)),
            of(Speed::Blitz, 4, clock(180, 2))
        ]
    );

    // A number is what the list holds after choosing it, with the other filters as they are.
    let lost_in_bullet = GameFilter {
        player: "Bob".to_owned(),
        speed: Some(Speed::Bullet),
        ..with_outcome(Outcome::Lost)
    };
    let filtered = counts(&store, &only(lost_in_bullet.clone()));
    assert_eq!(filtered.library, 8);
    let outcomes = &filtered.outcomes;
    let found = |outcome, speed| {
        let query = only(GameFilter {
            speed,
            outcome,
            ..lost_in_bullet.clone()
        });
        u32::try_from(ids(&store, query).len()).unwrap()
    };
    let (lost, bullet) = (lost_in_bullet.outcome, lost_in_bullet.speed);
    assert_eq!(outcomes.all, found(None, bullet));
    for (outcome, count) in [
        (Outcome::Won, outcomes.won),
        (Outcome::Drawn, outcomes.drawn),
        (Outcome::Lost, outcomes.lost),
    ] {
        assert_eq!(count, found(Some(outcome), bullet), "{outcome:?}");
    }
    let times = &filtered.times;
    assert_eq!(times.all, found(lost, None));
    assert_eq!(times.speeds.len(), 2);
    for of in &times.speeds {
        assert_eq!(of.games, found(lost, Some(of.speed)), "{of:?}");
    }

    // A deleted game counts nowhere, and without a name no game is the player's.
    store.delete_game(1).unwrap();
    assert_eq!(counts(&store, &GameQuery::default()).outcomes.won, 1);
    let nobody = counts(&sample(), &GameQuery::default());
    assert!(!nobody.any_mine);
    assert_eq!((nobody.outcomes.all, nobody.outcomes.won), (4, 0));
}

// Verifies: FR-DB-01
#[test]
fn games_are_filtered_by_their_exact_time() {
    let games: Vec<_> = ["180", "180+0", "180+2", "300+3", "180+2", "40/7200:3600"]
        .into_iter()
        .zip(["Bob", "Carl", "Dora", "Emil", "Fay", "Gus"])
        .map(|(time, rival)| ("Anna", rival, "2026.01.01", time, "1-0"))
        .collect();
    let store = store(&games);
    let at = |tag| {
        only(GameFilter {
            pace: Some(Pace::of(tag).unwrap()),
            ..GameFilter::default()
        })
    };
    // With and without added time are not the same, but `180` and `180+0` are.
    assert_eq!(ids(&store, at("180")), [2, 1]);
    assert_eq!(ids(&store, at("180+2")), [5, 3]);
    assert_eq!(ids(&store, at("60")), [0_i64; 0]);

    let counts = |query: &GameQuery| store.games(query).unwrap().counts;
    let speeds = counts(&GameQuery::default()).times.speeds;
    let paces = |of: &SpeedCount| -> Vec<_> {
        let paces = of.paces.iter();
        paces
            .map(|(pace, games)| (pace.to_string(), *games))
            .collect()
    };
    let shown = |pace: &str, games| (pace.to_owned(), games);
    assert_eq!(
        paces(&speeds[0]),
        [shown("180", 2), shown("180+2", 2), shown("300+3", 1)]
    );
    // Two stages: it counts for its kind only.
    assert_eq!((speeds[1].speed, speeds[1].games), (Speed::Classical, 1));
    assert_eq!(paces(&speeds[1]), []);
    // The time doesn't filter its own numbers, only those of the results.
    let filtered = counts(&at("180+2"));
    assert_eq!((filtered.outcomes.all, filtered.times.all), (2, 6));
}

#[test]
fn only_the_most_played_times_have_a_filter() {
    let times: Vec<String> = (0..8).map(|increment| format!("180+{increment}")).collect();
    // One game of each, and a second one of all but 180+3 and 180+4.
    let games: Vec<_> = times
        .iter()
        .flat_map(|time| {
            let is_rare = matches!(time.as_str(), "180+3" | "180+4");
            let rivals: &[_] = if is_rare { &["1"] } else { &["1", "2"] };
            rivals.iter().map(move |rival| (time.as_str(), *rival))
        })
        .map(|(time, rival)| (time, rival, "2026.01.01", time, "1-0"))
        .collect();
    let store = store(&games);
    let shown = |pace: Option<Pace>| -> Vec<String> {
        let query = only(GameFilter {
            pace,
            ..GameFilter::default()
        });
        let blitz = store.games(&query).unwrap().counts.times.speeds.remove(0);
        assert_eq!(blitz.speed, Speed::Blitz);
        blitz
            .paces
            .iter()
            .map(|(pace, _)| pace.to_string())
            .collect()
    };
    let most = ["180", "180+1", "180+2", "180+5", "180+6", "180+7"];
    assert_eq!(shown(None), most);
    // The one that is chosen is among them, in the place of the last.
    assert_eq!(
        shown(Pace::of("180+3")),
        ["180", "180+1", "180+2", "180+3", "180+5", "180+6"]
    );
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
    assert_eq!(sorted(GameSort::Speed, true), [1, 2, 4, 3]);
    assert_eq!(sorted(GameSort::Speed, false), [4, 2, 1, 3]);
}

// Verifies: FR-DB-01
#[test]
fn games_are_sorted_by_how_they_ended_for_the_player() {
    let store = games_of_anna();
    let by_result = |ascending| GameQuery {
        sort: GameSort::Result,
        ascending,
        ..GameQuery::default()
    };
    // Wins, draws, losses, and then the games of other people by result, and those without one.
    assert_eq!(ids(&store, by_result(true)), [3, 1, 5, 4, 2, 7, 8, 6]);
    assert_eq!(ids(&store, by_result(false)), [4, 2, 5, 3, 1, 8, 7, 6]);
}

// Verifies: FR-DB-01
#[test]
fn games_of_other_people_are_sorted_by_who_won() {
    let store = store(&[
        ("Anna", "Bob", "2026.01.01", "60", "0-1"),
        ("Anna", "Bob", "2026.01.02", "60", "1/2-1/2"),
        ("Anna", "Bob", "2026.01.03", "60", "1-0"),
        ("Anna", "Bob", "2026.01.04", "60", "*"),
    ]);
    let by_result = |ascending| GameQuery {
        sort: GameSort::Result,
        ascending,
        ..GameQuery::default()
    };
    assert_eq!(ids(&store, by_result(true)), [3, 2, 1, 4]);
    assert_eq!(ids(&store, by_result(false)), [1, 2, 3, 4]);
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
            filter: GameFilter {
                player: player.into(),
                ..GameFilter::default()
            },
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
