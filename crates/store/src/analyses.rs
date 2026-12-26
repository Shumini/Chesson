//! Analyses that the player keeps as games (FR-ANA-08).

use chesson_core::GameTree;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::{Inserted, NewGame, Store, StoreError, edit, export, identity::Identity};

/// The [`source`](crate::GameSummary::source) of a saved analysis.
pub const ANALYSIS: &str = "analysis";

/// Names a saved analysis, so that saving it again replaces it. Row ids don't, because a deleted game's id can be given
/// to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisKey([u8; 16]);

/// A game as it was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGame {
    /// The PGN text.
    pub pgn: String,
    /// Set if it is a saved analysis.
    pub analysis: Option<AnalysisKey>,
}

impl Store {
    /// Keeps an analysis as a game. With the key of one that was saved before it takes that one's place, unless that is
    /// gone. A new one is left out of statistics, because nobody played it. It is never taken for a copy of a real game,
    /// nor the other way round. One that has no date gets today's, which is where the list of games shows it.
    ///
    /// # Errors
    /// Fails on database errors, and if the analysis is longer than a game can be. Then nothing has changed.
    pub fn save_analysis(
        &mut self,
        key: Option<AnalysisKey>,
        tree: &GameTree,
    ) -> Result<(i64, AnalysisKey), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut tree = tree.clone();
        if !tree.has_date() {
            // Of all that is at hand, only SQLite knows the player's time zone on every system.
            let sql = "SELECT strftime('%Y.%m.%d', 'now', 'localtime')";
            tree.set_date(tx.query_row(sql, [], |row| row.get(0))?);
        }
        let (pgn, parsed) = tree.to_game()?;
        let before: Option<(i64, bool)> = match key {
            Some(AnalysisKey(key)) => tx
                .query_row(
                    "DELETE FROM games WHERE source = ?1 AND content_key = ?2 AND deleted_at IS NULL
                     RETURNING id, excluded",
                    (ANALYSIS, key),
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?,
            None => None,
        };
        let key = match (key, before) {
            (Some(key), Some(_)) => key,
            _ => AnalysisKey(tx.query_row("SELECT randomblob(16)", [], |row| row.get(0))?),
        };
        let (id, excluded) = before.map_or((None, true), |(id, excluded)| (Some(id), excluded));
        let identity = Identity {
            site_id: None,
            content_key: key.0,
            ..Identity::of(&parsed)
        };
        let game = NewGame {
            source: ANALYSIS,
            pgn: &pgn,
            parsed: &parsed,
        };
        let id = Self::write_game(&tx, id, &game, &identity)?;
        tx.execute(
            "UPDATE games SET excluded = ?2 WHERE id = ?1",
            (id, excluded),
        )?;
        tx.commit()?;
        Ok((id, key))
    }

    /// Stores an analysis from an exported file, unless it is there already.
    pub(crate) fn insert_analysis(
        tx: &Transaction<'_>,
        game: &NewGame<'_>,
        key: [u8; 16],
    ) -> Result<Inserted, StoreError> {
        let identity = Identity {
            site_id: None,
            content_key: key,
            ..Identity::of(game.parsed)
        };
        edit::forget_same(tx, &identity)?;
        edit::want_again(tx, &identity)?;
        let there: Option<i64> = tx
            .prepare_cached("SELECT id FROM games WHERE source = ?1 AND content_key = ?2")?
            .query_row((ANALYSIS, key), |row| row.get(0))
            .optional()?;
        if let Some(id) = there {
            return Ok(if edit::restore(tx, id)? {
                Inserted::New(id)
            } else {
                Inserted::AlreadyPresent(id)
            });
        }
        let game = NewGame {
            source: ANALYSIS,
            pgn: export::without_mark(game.pgn),
            parsed: game.parsed,
        };
        let id = Self::write_game(tx, None, &game, &identity)?;
        tx.prepare_cached("UPDATE games SET excluded = 1 WHERE id = ?1")?
            .execute([id])?;
        Ok(Inserted::New(id))
    }

    /// Whether this analysis is still in the library.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn has_analysis(&self, key: AnalysisKey) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .prepare_cached(
                "SELECT 1 FROM games WHERE source = ?1 AND content_key = ?2 AND deleted_at IS NULL",
            )?
            .exists((ANALYSIS, key.0))?)
    }

    /// The text of a game, or `None` if it isn't in the library.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn game(&self, id: i64) -> Result<Option<StoredGame>, StoreError> {
        Ok(self
            .conn
            .prepare_cached(
                "SELECT pgn, source, content_key FROM games WHERE id = ?1 AND deleted_at IS NULL",
            )?
            .query_row([id], |row| {
                let source: String = row.get(1)?;
                Ok(StoredGame {
                    pgn: row.get(0)?,
                    analysis: if source == ANALYSIS {
                        Some(AnalysisKey(row.get(2)?))
                    } else {
                        None
                    },
                })
            })
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use chesson_core::GameTree;

    use super::*;
    use crate::{GameQuery, GameSummary, Inserted};

    const GAME: &str = r#"[Event "?"]
[Site "https://lichess.org/abcdefgh"]
[Date "2026.12.01"]
[Round "?"]
[White "Ann"]
[Black "Ben"]
[Result "1-0"]

1. e4 { Good } 1... e5 (1... c5 2. Nf3) 2. Nf3 1-0
"#;

    fn games(store: &Store) -> Vec<GameSummary> {
        let query = GameQuery {
            limit: 10,
            ..GameQuery::default()
        };
        store.games(&query).unwrap().games
    }

    // Verifies: FR-ANA-08
    #[test]
    fn a_saved_analysis_is_in_the_list_with_its_tree() {
        let mut store = Store::open_in_memory().unwrap();
        let played = NewGame {
            source: "lichess",
            pgn: GAME,
            parsed: &GameTree::from_pgn(GAME).unwrap().tree.to_game().unwrap().1,
        };
        store.insert_games(std::slice::from_ref(&played)).unwrap();

        let mut tree = GameTree::from_pgn(GAME).unwrap().tree;
        let (id, key) = store.save_analysis(None, &tree).unwrap();
        let list = games(&store);
        assert_eq!(list.len(), 2, "the game it is about stays as it was");
        let saved = list.iter().find(|game| game.id == id).unwrap();
        assert_eq!((saved.source.as_str(), saved.excluded), (ANALYSIS, true));
        assert_eq!(saved.white, "Ann");

        // Saved again, it takes its own place and keeps what the player set.
        store.exclude_game(id, false).unwrap();
        let first = tree.moves().nth(1).unwrap().0;
        tree.comment(first, "Better").unwrap();
        assert_eq!(store.save_analysis(Some(key), &tree).unwrap(), (id, key));
        let list = games(&store);
        assert_eq!(list.len(), 2);
        assert!(!list.iter().any(|game| game.excluded));
        let stored = store.game(id).unwrap().unwrap();
        assert_eq!(stored.analysis, Some(key));
        assert_eq!(GameTree::from_pgn(&stored.pgn).unwrap().tree, tree);

        // Importing the real game again finds the real one.
        assert!(matches!(
            store.insert_games(&[played]).unwrap()[..],
            [Inserted::AlreadyPresent(other)] if other != id
        ));
    }

    #[test]
    fn an_analysis_that_was_deleted_meanwhile_is_saved_as_a_new_one() {
        let mut store = Store::open_in_memory().unwrap();
        let tree = GameTree::from_text("1. d4").unwrap().tree;
        let (id, key) = store.save_analysis(None, &tree).unwrap();
        let today = games(&store)[0].played_on.clone();
        assert!(today.is_some_and(|date| date.as_str() > "2026-12-01"));
        assert!(store.has_analysis(key).unwrap());
        store.delete_game(id).unwrap();
        assert_eq!(store.game(id).unwrap(), None);
        assert!(!store.has_analysis(key).unwrap());
        let (other, new_key) = store.save_analysis(Some(key), &tree).unwrap();
        assert_ne!(new_key, key);
        // Undoing the deletion then brings the old one back beside it.
        assert!(store.restore_game(id).unwrap());
        assert_ne!(other, id);
        assert_eq!(games(&store).len(), 2);
    }
}
