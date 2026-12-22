//! Analyses that the player keeps as games (FR-ANA-08).

use chesson_core::ParsedGame;
use rusqlite::{OptionalExtension, TransactionBehavior};

use crate::{NewGame, Store, StoreError, identity::Identity};

/// The [`source`](crate::GameSummary::source) of a saved analysis.
pub const ANALYSIS: &str = "analysis";

/// Names a saved analysis, so that saving it again replaces it. Row ids don't, because a deleted game's id can be given
/// to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// nor the other way round.
    ///
    /// # Errors
    /// Fails on database errors. Then nothing has changed.
    pub fn save_analysis(
        &mut self,
        key: Option<AnalysisKey>,
        pgn: &str,
        parsed: &ParsedGame,
    ) -> Result<(i64, AnalysisKey), StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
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
            ..Identity::of(parsed)
        };
        let game = NewGame {
            source: ANALYSIS,
            pgn,
            parsed,
        };
        let id = Self::write_game(&tx, id, &game, &identity)?;
        tx.execute(
            "UPDATE games SET excluded = ?2 WHERE id = ?1",
            (id, excluded),
        )?;
        tx.commit()?;
        Ok((id, key))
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
    use crate::{BY_HAND, GameQuery, GameSummary, Inserted};

    const GAME: &str = r#"[Event "?"]
[Site "https://lichess.org/abcdefgh"]
[Date "2026.12.01"]
[Round "?"]
[White "Ann"]
[Black "Ben"]
[Result "1-0"]

1. e4 { Good } 1... e5 (1... c5 2. Nf3) 2. Nf3 1-0
"#;

    fn parse(pgn: &str) -> ParsedGame {
        let game = chesson_core::PgnGames::new(pgn.as_bytes()).next();
        game.unwrap().unwrap().parse().unwrap()
    }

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
            source: BY_HAND,
            pgn: GAME,
            parsed: &parse(GAME),
        };
        store.insert_games(std::slice::from_ref(&played)).unwrap();

        let mut tree = GameTree::from_pgn(GAME).unwrap();
        let (id, key) = store
            .save_analysis(None, &tree.to_pgn(), &parse(&tree.to_pgn()))
            .unwrap();
        let list = games(&store);
        assert_eq!(list.len(), 2, "the game it is about stays as it was");
        let saved = list.iter().find(|game| game.id == id).unwrap();
        assert_eq!((saved.source.as_str(), saved.excluded), (ANALYSIS, true));
        assert_eq!(saved.white, "Ann");

        // Saved again, it takes its own place and keeps what the player set.
        store.exclude_game(id, false).unwrap();
        let first = tree.moves().nth(1).unwrap().0;
        tree.comment(first, "Better").unwrap();
        let pgn = tree.to_pgn();
        assert_eq!(
            store.save_analysis(Some(key), &pgn, &parse(&pgn)).unwrap(),
            (id, key)
        );
        let list = games(&store);
        assert_eq!(list.len(), 2);
        assert!(!list.iter().any(|game| game.excluded));
        let stored = store.game(id).unwrap().unwrap();
        assert_eq!(stored.analysis, Some(key));
        assert_eq!(GameTree::from_pgn(&stored.pgn).unwrap(), tree);

        // Importing the real game again finds the real one.
        assert!(matches!(
            store.insert_games(&[played]).unwrap()[..],
            [Inserted::AlreadyPresent(other)] if other != id
        ));
    }

    #[test]
    fn an_analysis_that_was_deleted_meanwhile_is_saved_as_a_new_one() {
        let mut store = Store::open_in_memory().unwrap();
        let (id, key) = store.save_analysis(None, GAME, &parse(GAME)).unwrap();
        store.delete_game(id).unwrap();
        assert_eq!(store.game(id).unwrap(), None);
        let (other, new_key) = store.save_analysis(Some(key), GAME, &parse(GAME)).unwrap();
        assert_ne!(new_key, key);
        // Undoing the deletion then brings the old one back beside it.
        assert!(store.restore_game(id).unwrap());
        assert_ne!(other, id);
        assert_eq!(games(&store).len(), 2);
    }
}
