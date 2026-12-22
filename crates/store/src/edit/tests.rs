use rusqlite::types::Value;

use crate::{GameQuery, Inserted, NewGame, Store};
use chesson_core::PgnGames;

const PGN: &str = "[White \"Anna\"]\n[Black \"Bob\"]\n\n1. e4 {[%clk 0:03:00]} e5 1-0\n";

fn import(store: &mut Store, pgn: &str) -> Inserted {
    let raw = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
    let game = NewGame {
        source: "pgn",
        pgn,
        parsed: &raw.parse().unwrap(),
    };
    store.insert_games(&[game]).unwrap()[0]
}

fn store_with_game() -> (Store, i64) {
    let mut store = Store::open_in_memory().unwrap();
    let Inserted::New(id) = import(&mut store, PGN) else {
        panic!("the library was empty")
    };
    (store, id)
}

fn listed(store: &Store) -> u32 {
    store.games(&GameQuery::default()).unwrap().total
}

fn counted(store: &Store) -> i64 {
    store
        .conn
        .query_row("SELECT count(*) FROM counted_games", [], |row| row.get(0))
        .unwrap()
}

/// Every value of every row of a table.
fn rows(store: &Store, table: &str) -> Vec<Vec<Value>> {
    let mut select = store
        .conn
        .prepare(&format!("SELECT * FROM {table}"))
        .unwrap();
    let columns = select.column_count();
    select
        .query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Makes it `seconds` ago that every deleted game was deleted.
fn age(store: &Store, seconds: i64) {
    store
        .conn
        .execute("UPDATE games SET deleted_at = deleted_at - ?1", [seconds])
        .unwrap();
}

// Verifies: FR-APP-14
#[test]
fn a_deleted_game_comes_back_whole() {
    let (mut store, id) = store_with_game();
    store.exclude_game(id, true).unwrap();
    let before = (rows(&store, "games"), rows(&store, "game_positions"));
    assert!(store.delete_game(id).unwrap());
    assert_eq!((listed(&store), counted(&store)), (0, 0));
    assert!(!store.delete_game(id).unwrap());

    age(&store, 30);
    store.purge_deleted().unwrap();
    // Deleting another game doesn't end the offer to bring this one back, however long it stays on screen.
    age(&store, 3600);
    let Inserted::New(other) = import(&mut store, "[White \"Carl\"]\n\n1. d4 *\n") else {
        panic!("another game")
    };
    store.delete_game(other).unwrap();
    store
        .conn
        .execute("DELETE FROM games WHERE id = ?1", [other])
        .unwrap();
    assert!(store.restore_game(id).unwrap());
    assert_eq!(
        (rows(&store, "games"), rows(&store, "game_positions")),
        before
    );
    assert_eq!(listed(&store), 1);
}

#[test]
fn a_game_deleted_long_ago_is_gone() {
    let (mut store, id) = store_with_game();
    store.delete_game(id).unwrap();
    age(&store, 61);
    store.purge_deleted().unwrap();
    assert!(!store.restore_game(id).unwrap());
    assert_eq!(rows(&store, "games").len(), 0);
    assert_eq!(rows(&store, "game_positions").len(), 0);
}

#[test]
fn importing_a_deleted_game_again_brings_it_back() {
    let (mut store, id) = store_with_game();
    store.delete_game(id).unwrap();
    assert_eq!(import(&mut store, PGN), Inserted::New(id));
    assert_eq!(listed(&store), 1);
    assert_eq!(import(&mut store, PGN), Inserted::AlreadyPresent(id));
}

#[test]
fn importing_a_game_deleted_long_ago_starts_afresh() {
    let (mut store, id) = store_with_game();
    store.exclude_game(id, true).unwrap();
    store.delete_game(id).unwrap();
    age(&store, 3600);
    assert!(matches!(import(&mut store, PGN), Inserted::New(_)));
    assert_eq!((listed(&store), counted(&store)), (1, 1));
}

/// The same game without anything that tells two copies apart, and with a start time or an id.
fn copy(headers: &str) -> String {
    format!("[White \"Anna\"]\n[Black \"Bob\"]\n[Date \"2026.01.02\"]\n{headers}\n1. e4 e5 1-0\n")
}

#[test]
fn a_deleted_duplicate_stays_deleted_while_the_other_copy_is_kept() {
    let mut store = Store::open_in_memory().unwrap();
    let at = |time: &str| copy(&format!("[UTCDate \"2026.01.02\"]\n[UTCTime \"{time}\"]\n"));
    let Inserted::New(first) = import(&mut store, &at("10:00:00")) else {
        panic!("the library was empty")
    };
    let Inserted::New(second) = import(&mut store, &at("11:00:00")) else {
        panic!("another start time is another game")
    };
    store.delete_game(first).unwrap();
    assert_eq!(
        import(&mut store, &copy("")),
        Inserted::AlreadyPresent(second)
    );
    assert_eq!(listed(&store), 1);
}

#[test]
fn a_kept_copy_takes_over_the_id_of_a_deleted_one() {
    let mut store = Store::open_in_memory().unwrap();
    let linked = |id: &str, time: &str| {
        copy(&format!(
            "[Site \"https://lichess.org/{id}\"]\n[UTCDate \"2026.01.02\"]\n[UTCTime \"{time}\"]\n"
        ))
    };
    let first = linked("abcdefgh", "10:00:00");
    let Inserted::New(deleted) = import(&mut store, &first) else {
        panic!("the library was empty")
    };
    let other_time = copy("[UTCDate \"2026.01.02\"]\n[UTCTime \"11:00:00\"]\n");
    let Inserted::New(kept) = import(&mut store, &other_time) else {
        panic!("another start time is another game")
    };
    store
        .conn
        .execute("UPDATE games SET started_at = NULL WHERE id = ?1", [kept])
        .unwrap();
    store.delete_game(deleted).unwrap();
    assert_eq!(import(&mut store, &first), Inserted::AlreadyPresent(kept));
    assert_eq!(import(&mut store, &first), Inserted::AlreadyPresent(kept));
    assert_eq!(listed(&store), 1);
}

// Verifies: FR-DB-06
#[test]
fn a_game_stays_excluded_when_its_finished_copy_replaces_it() {
    let mut store = Store::open_in_memory().unwrap();
    let site = "[Site \"https://lichess.org/abcdefgh\"]\n";
    let unfinished = copy(site).replace("1-0", "*").replace(" e5", "");
    let Inserted::New(id) = import(&mut store, &unfinished) else {
        panic!("the library was empty")
    };
    store.exclude_game(id, true).unwrap();
    assert!(matches!(import(&mut store, &copy("")), Inserted::New(_)));
    assert!(matches!(
        import(&mut store, &copy(site)),
        Inserted::AlreadyPresent(_)
    ));
    assert_eq!((listed(&store), counted(&store)), (1, 0));
}

// Verifies: FR-DB-06
#[test]
fn an_excluded_game_stays_in_the_library_but_not_in_statistics() {
    let (mut store, id) = store_with_game();
    assert_eq!(counted(&store), 1);
    assert!(store.exclude_game(id, true).unwrap());
    assert_eq!((listed(&store), counted(&store)), (1, 0));
    let page = |store: &Store| {
        let query = GameQuery {
            limit: 1,
            ..GameQuery::default()
        };
        store.games(&query).unwrap().games.remove(0)
    };
    assert!(page(&store).excluded);
    assert_eq!(store.clocks(id).unwrap()[0], Some(180_000));

    assert!(store.exclude_game(id, false).unwrap());
    assert_eq!(counted(&store), 1);
    assert!(!page(&store).excluded);
    assert!(!store.exclude_game(id + 1, true).unwrap());
}
