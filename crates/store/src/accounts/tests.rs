use chesson_core::PgnGames;

use super::*;
use crate::{BY_HAND, Inserted, NewGame};

const PGN: &str = "[Site \"https://lichess.org/abcd1234\"]\n\n1. e4 e5 *";

fn insert(store: &mut Store, source: &str) -> Inserted {
    let game = PgnGames::new(PGN.as_bytes()).next().unwrap().unwrap();
    let game = NewGame {
        source,
        pgn: PGN,
        parsed: &game.parse().unwrap(),
    };
    store.insert_games(&[game]).unwrap()[0]
}

// Verifies: FR-IMP-10
#[test]
fn an_account_is_added_once_and_its_name_is_the_players() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_account("lichess", "Ann", "{}").unwrap();
    assert_eq!(store.add_account("lichess", "ann", "{}").unwrap(), id);
    assert_ne!(store.add_account("chesscom", "Ann", "{}").unwrap(), id);
    assert_eq!(store.accounts().unwrap().len(), 2);
    assert!(store.my_names_set().unwrap().contains("ANN"));

    store.remove_account(id).unwrap();
    assert_eq!(store.account(id).unwrap(), None);
    assert!(store.my_names_set().unwrap().contains("Ann"));
}

// Verifies: FR-IMP-05
#[test]
fn new_filters_start_the_account_afresh() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_account("lichess", "Ann", "{}").unwrap();
    store.set_account_progress(id, "{\"a\":1}").unwrap();
    store.set_account_synced(id, 7).unwrap();
    let account = store.account(id).unwrap().unwrap();
    assert_eq!(account.progress, "{\"a\":1}");
    assert_eq!(account.synced_at, Some(7));

    store.set_account_filters(id, "{\"b\":2}").unwrap();
    let account = store.account(id).unwrap().unwrap();
    assert_eq!(account.filters, "{\"b\":2}");
    assert_eq!((&*account.progress, account.synced_at), ("{}", None));
}

// Verifies: FR-APP-14
#[test]
fn a_deleted_game_does_not_come_back_with_the_next_sync() {
    let mut store = Store::open_in_memory().unwrap();
    let Inserted::New(id) = insert(&mut store, "lichess") else {
        panic!("not new")
    };
    store.delete_game(id).unwrap();
    assert_eq!(insert(&mut store, "lichess"), Inserted::LeftOut);
    // Undone: the sync finds it again.
    store.restore_game(id).unwrap();
    assert_eq!(insert(&mut store, "lichess"), Inserted::AlreadyPresent(id));

    // Gone for good, until the player imports it themselves.
    store.delete_game(id).unwrap();
    store
        .conn
        .execute("UPDATE games SET deleted_at = 1", [])
        .unwrap();
    store.purge_deleted().unwrap();
    assert_eq!(insert(&mut store, "lichess"), Inserted::LeftOut);
    let Inserted::New(id) = insert(&mut store, BY_HAND) else {
        panic!("not new")
    };
    assert_eq!(insert(&mut store, "lichess"), Inserted::AlreadyPresent(id));
}
