use chesson_core::PgnGames;

use super::*;
use crate::{BY_HAND, Inserted, NewGame};

const PGN: &str = "[Site \"https://lichess.org/abcd1234\"]\n\n1. e4 e5 *";

fn insert(store: &mut Store, source: &str) -> Inserted {
    insert_pgn(store, source, PGN)
}

fn insert_pgn(store: &mut Store, source: &str, pgn: &str) -> Inserted {
    let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
    let game = NewGame {
        source,
        pgn,
        parsed: &game.parse().unwrap(),
    };
    store.insert_games(&[game]).unwrap()[0]
}

// Verifies: FR-IMP-10
#[test]
fn an_account_is_added_once_and_its_name_is_the_players() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_account("lichess", "Ann", "{}").unwrap().unwrap();
    assert_eq!(store.add_account("lichess", "ann", "{}").unwrap(), None);
    assert!(
        store
            .add_account("chesscom", "Ann", "{}")
            .unwrap()
            .is_some()
    );
    assert_eq!(store.accounts().unwrap().len(), 2);
    assert!(store.my_names_set().unwrap().contains("ANN"));

    store.remove_account(id).unwrap();
    assert_eq!(store.account(id).unwrap(), None);
    assert!(store.my_names_set().unwrap().contains("Ann"));
}

// Verifies: FR-IMP-05
#[test]
fn a_new_name_or_new_filters_start_the_account_afresh() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_account("lichess", "Ann", "{}").unwrap().unwrap();
    let old = store.account(id).unwrap().unwrap();
    assert!(store.set_account_progress(&old, "{\"a\":1}").unwrap());
    assert!(store.set_account_synced(&old, 7).unwrap());
    let account = store.account(id).unwrap().unwrap();
    assert_eq!(account.progress, "{\"a\":1}");
    assert_eq!(account.synced_at, Some(7));

    assert!(store.change_account(id, "Ann", "{}").unwrap());
    assert_eq!(store.account(id).unwrap().unwrap(), account, "as it was");
    assert!(store.change_account(id, "Ann", "{\"b\":2}").unwrap());
    let account = store.account(id).unwrap().unwrap();
    assert_eq!(account.filters, "{\"b\":2}");
    assert_eq!((&*account.progress, account.synced_at), ("{}", None));

    // A sync that began with the old filters.
    assert!(!store.set_account_progress(&old, "{\"a\":1}").unwrap());
    assert!(!store.set_account_synced(&old, 7).unwrap());
    assert_eq!(store.account(id).unwrap().unwrap(), account);

    assert!(store.set_account_progress(&account, "{\"a\":1}").unwrap());
    assert!(store.change_account(id, "Anna", "{\"b\":2}").unwrap());
    let renamed = store.account(id).unwrap().unwrap();
    assert_eq!((&*renamed.name, &*renamed.progress), ("Anna", "{}"));
    let mine = store.my_names_set().unwrap();
    assert!(mine.contains("Anna") && mine.contains("Ann"));
    assert_eq!(store.my_names().unwrap(), ["Ann"], "games under it stay");
    assert!(!store.set_account_progress(&account, "{\"a\":1}").unwrap());

    // The name of another account is taken.
    let bob = store.add_account("lichess", "Bob", "{}").unwrap().unwrap();
    assert!(!store.change_account(bob, "ANNA", "{}").unwrap());
    assert!(!store.change_account(99, "Cid", "{}").unwrap());
    assert!(!store.my_names_set().unwrap().contains("Cid"));
}

#[test]
fn a_new_account_never_gets_the_id_of_a_removed_one() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_account("lichess", "Bob", "{}").unwrap().unwrap();
    store.remove_account(id).unwrap();
    assert_ne!(store.add_account("lichess", "Ann", "{}").unwrap(), Some(id));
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

// Verifies: FR-APP-14
#[test]
fn a_deleted_copy_without_a_link_does_not_come_back_from_the_site() {
    let mut store = Store::open_in_memory().unwrap();
    let Inserted::New(id) = insert_pgn(&mut store, BY_HAND, "1. e4 e5 *") else {
        panic!("not new")
    };
    store.delete_game(id).unwrap();
    assert_eq!(insert(&mut store, "lichess"), Inserted::LeftOut);
    store
        .conn
        .execute("UPDATE games SET deleted_at = 1", [])
        .unwrap();
    assert_eq!(insert(&mut store, "lichess"), Inserted::LeftOut);
    // Another game with other moves.
    let other = "[Site \"https://lichess.org/abcd1235\"]\n\n1. e4 c5 *";
    assert!(matches!(
        insert_pgn(&mut store, "lichess", other),
        Inserted::New(_)
    ));
}
