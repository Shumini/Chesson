//! The game that the player reviewed last, so that the way back to it is there after a restart (FR-REV-25).

use rusqlite::Connection;

use crate::{GameSummary, Store, StoreError};

const SETTING: &str = "last_review";

impl Store {
    /// Notes that this game is the one that is reviewed now.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn keep_last_review(&mut self, game: i64) -> Result<(), StoreError> {
        self.set_setting(SETTING, &game.to_string())
    }

    /// The game that was reviewed last. `None` if there was none, or it isn't in the library any more. A deleted game
    /// that comes back is it again.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn last_review(&self) -> Result<Option<GameSummary>, StoreError> {
        match self.setting(SETTING)?.and_then(|id| id.parse().ok()) {
            Some(id) => self.summary(id),
            None => Ok(None),
        }
    }
}

/// Forgets the last review if its game was removed for good, because a new game can get the same id.
pub(crate) fn forget_removed(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM kv WHERE key = ?1
         AND NOT EXISTS (SELECT 1 FROM games WHERE id = CAST(kv.value AS INTEGER))",
        [SETTING],
    )?;
    Ok(())
}

/// A copy of the same game takes the place of this one.
pub(crate) fn replace(conn: &Connection, game: i64, copy: i64) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE kv SET value = ?3 WHERE key = ?1 AND value = ?2",
        (SETTING, game.to_string(), copy.to_string()),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chesson_core::GameTree;

    use super::*;
    use crate::{Inserted, NewGame};

    fn import(store: &mut Store, pgn: &str) -> Inserted {
        let (_, parsed) = GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn,
            parsed: &parsed,
        };
        store.insert_games(&[game]).unwrap().remove(0)
    }

    fn insert_pgn(store: &mut Store, pgn: &str) -> i64 {
        let Inserted::New(id) = import(store, pgn) else {
            panic!("the game is new");
        };
        id
    }

    fn insert(store: &mut Store, white: &str) -> i64 {
        insert_pgn(store, &format!("[White \"{white}\"]\n\n1. e4 e5 *"))
    }

    fn last(store: &Store) -> Option<i64> {
        store.last_review().unwrap().map(|game| game.id)
    }

    /// Lets a minute pass, after which a deleted game is not kept any longer.
    fn wait(store: &Store) {
        let sql = "UPDATE games SET deleted_at = deleted_at - 61";
        store.conn.execute(sql, []).unwrap();
    }

    // Verifies: FR-REV-25
    #[test]
    fn the_last_review_is_there_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        assert_eq!(last(&store), None);
        let [first, second] = ["Ann", "Ben"].map(|white| insert(&mut store, white));
        store.keep_last_review(first).unwrap();
        store.keep_last_review(second).unwrap();
        drop(store);
        assert_eq!(last(&Store::open(&path).unwrap()), Some(second));
    }

    // Verifies: FR-REV-25
    #[test]
    fn a_deleted_game_is_the_last_review_only_once_it_is_back() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, "Ann");
        store.keep_last_review(game).unwrap();
        store.delete_game(game).unwrap();
        assert_eq!(last(&store), None);
        store.purge_deleted().unwrap();
        store.restore_game(game).unwrap();
        assert_eq!(last(&store), Some(game));
    }

    // Verifies: FR-REV-25
    #[test]
    fn a_new_game_with_the_id_of_a_removed_one_is_not_the_last_review() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, "Ann");
        store.keep_last_review(game).unwrap();
        store.delete_game(game).unwrap();
        wait(&store);
        store.purge_deleted().unwrap();
        assert_eq!(insert(&mut store, "Ben"), game);
        assert_eq!(last(&store), None);

        // Importing the same game again removes the deleted one as well.
        store.keep_last_review(game).unwrap();
        store.delete_game(game).unwrap();
        wait(&store);
        assert_eq!(insert(&mut store, "Ben"), game);
        assert_eq!(last(&store), None);
    }
    // Verifies: FR-REV-25
    #[test]
    fn the_copy_that_is_kept_becomes_the_last_review() {
        let mut store = Store::open_in_memory().unwrap();
        let site = "[White \"Ann\"]\n[Site \"https://lichess.org/abcdefgh\"]\n\n";
        let whole = insert_pgn(&mut store, "[White \"Ann\"]\n\n1. e4 e5 2. Nf3 *");
        let begun = insert_pgn(&mut store, &format!("{site}1. e4 e5 *"));
        store.keep_last_review(begun).unwrap();
        // It turns out to be the same game.
        let same = import(&mut store, &format!("{site}1. e4 e5 2. Nf3 *"));
        assert_eq!(same, Inserted::AlreadyPresent(whole));
        assert_eq!(last(&store), Some(whole));
    }
}
