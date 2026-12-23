use crate::{GameQuery, NewGame, Side, Store};
use chesson_core::PgnGames;

/// The side of the player in each game, from the first one stored to the last.
fn sides(store: &Store) -> Vec<Option<Side>> {
    let query = GameQuery {
        limit: 10,
        ..GameQuery::default()
    };
    // The game stored last comes first.
    let games = store.games(&query).unwrap().games;
    games.iter().rev().map(|game| game.my_side).collect()
}

fn insert(store: &mut Store, white: &str, black: &str) {
    let pgn = format!("[White \"{white}\"]\n[Black \"{black}\"]\n\n1. e4 *\n");
    let raw = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
    let game = NewGame {
        source: "pgn",
        pgn: &pgn,
        parsed: &raw.parse().unwrap(),
    };
    store.insert_games(&[game]).unwrap();
}

// Verifies: FR-IMP-10
#[test]
fn games_under_every_name_of_the_player_show_their_side() {
    let mut store = Store::open_in_memory().unwrap();
    for (white, black) in [
        ("chess_fan_77", "Bob"),
        ("Carl", "Lindqvist, Anna"),
        ("Carl", "Bob"),
    ] {
        insert(&mut store, white, black);
    }
    assert_eq!(sides(&store), [None, None, None]);

    // An online name, and one over the board.
    store.mark_my_name("Chess_Fan_77", true).unwrap();
    store.mark_my_name(" Anna Lindqvist", true).unwrap();
    assert_eq!(sides(&store), [Some(Side::White), Some(Side::Black), None]);
    assert_eq!(
        store.my_names().unwrap(),
        ["Anna Lindqvist", "Chess_Fan_77"]
    );

    store.mark_my_name("lindqvist, anna", false).unwrap();
    assert_eq!(sides(&store), [Some(Side::White), None, None]);
}

// Verifies: FR-APP-18, FR-IMP-10
#[test]
fn every_name_in_the_profile_shows_the_players_side() {
    let mut store = Store::open_in_memory().unwrap();
    insert(&mut store, "Lindqvist, Anna", "Bob");
    insert(&mut store, "Bob", "Anna_L77");
    insert(&mut store, "A. Lindqvist", "Bob");
    assert_eq!(store.profile_name().unwrap(), None);

    store.set_profile_name(" Anna Lindqvist ").unwrap();
    assert_eq!(
        store.profile_name().unwrap().as_deref(),
        Some("Anna Lindqvist")
    );
    assert_eq!(sides(&store), [Some(Side::White), None, None]);
    let account = store.add_account("lichess", "anna_l77", "{}").unwrap();
    store.mark_my_name("A. Lindqvist", true).unwrap();
    let all = [Some(Side::White), Some(Side::Black), Some(Side::White)];
    assert_eq!(sides(&store), all);
    // Only the names that need no account and are not the player's own.
    assert_eq!(store.my_names().unwrap(), ["A. Lindqvist"]);

    // The games of a removed account stay, and so does the player's side.
    store.remove_account(account.unwrap()).unwrap();
    assert_eq!(sides(&store), all);
    assert_eq!(store.my_names().unwrap(), ["A. Lindqvist", "anna_l77"]);

    store.set_profile_name("Anna").unwrap();
    assert_eq!(sides(&store)[0], None);
    store.set_profile_name(" ").unwrap();
    assert_eq!(store.profile_name().unwrap(), None);
}

#[test]
fn a_club_name_outlives_the_same_name_elsewhere_in_the_profile() {
    let mut store = Store::open_in_memory().unwrap();
    store.mark_my_name("Anna Lindqvist", true).unwrap();
    store.set_profile_name("Anna Lindqvist").unwrap();
    store.set_profile_name("Anna").unwrap();
    assert_eq!(store.my_names().unwrap(), ["Anna Lindqvist"]);

    // The other way round, the player's own name stays theirs.
    store.mark_my_name("Anna", false).unwrap();
    assert!(store.my_names_set().unwrap().contains("Anna"));
}

#[test]
fn the_unknown_player_is_nobody() {
    let mut store = Store::open_in_memory().unwrap();
    for name in ["", "  ", "?", " ? "] {
        store.mark_my_name(name, true).unwrap();
        store.set_profile_name(name).unwrap();
        assert!(!store.my_names_set().unwrap().contains(name));
    }
    assert_eq!(store.my_names().unwrap(), [""; 0]);
    assert!(!store.my_names_set().unwrap().contains("?"));
}
