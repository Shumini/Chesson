use crate::{GameQuery, NewGame, Side, Store};
use chesson_core::PgnGames;

// Verifies: FR-IMP-10
#[test]
fn games_under_every_name_of_the_player_show_their_side() {
    let mut store = Store::open_in_memory().unwrap();
    for (white, black) in [
        ("chess_fan_77", "Bob"),
        ("Carl", "Lindqvist, Anna"),
        ("Carl", "Bob"),
    ] {
        let pgn = format!("[White \"{white}\"]\n[Black \"{black}\"]\n\n1. e4 *\n");
        let raw = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &raw.parse().unwrap(),
        };
        store.insert_games(&[game]).unwrap();
    }
    let sides = |store: &Store| -> Vec<Option<Side>> {
        let query = GameQuery {
            limit: 10,
            ..GameQuery::default()
        };
        // The game stored last comes first.
        let games = store.games(&query).unwrap().games;
        games.iter().rev().map(|game| game.my_side).collect()
    };
    assert_eq!(sides(&store), [None, None, None]);

    // An account, and a name over the board.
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

#[test]
fn the_unknown_player_is_nobody() {
    let mut store = Store::open_in_memory().unwrap();
    for name in ["", "  ", "?", " ? "] {
        store.mark_my_name(name, true).unwrap();
    }
    assert_eq!(store.my_names().unwrap(), [""; 0]);
    assert!(!store.my_names_set().unwrap().contains("?"));
}
