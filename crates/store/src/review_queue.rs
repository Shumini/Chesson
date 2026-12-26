//! The games that are to be reviewed: those that the player asked for (FR-REV-10, FR-REV-11), and the newest ones, which
//! are reviewed by themselves (FR-REV-01).

use chesson_analysis::{Line, SCORING_VERSION};
use rusqlite::{Transaction, named_params, params};

use crate::{
    ANALYSIS, Effort, Search, Store, StoreError,
    reviews::{read, unreadable, written},
};

/// A game that is to be reviewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenReview {
    /// The game.
    pub game: i64,
    /// How many half-moves it has.
    pub plies: u32,
    /// Whether it has no quick review by the present rules.
    pub needs_quick: bool,
    /// The deep review that it gets as well, if the player asked for one.
    pub deep: Option<Effort>,
    /// Whether the player waits for it.
    pub is_first: bool,
}

/// Which look at a position it was (`docs/spec/scoring.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    /// The one that every position gets, for its best line.
    First,
    /// A closer one, because there seems to be a single good move.
    OnlyMove,
    /// A closer one, because the move that was played is wrong.
    Lapse,
}

impl Look {
    const ALL: [Self; 3] = [Self::First, Self::OnlyMove, Self::Lapse];

    fn as_str(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::OnlyMove => "only_move",
            Self::Lapse => "lapse",
        }
    }
}

/// What an unfinished deep review found in one position.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// By which look.
    pub look: Look,
    /// After how many half-moves.
    pub ply: usize,
    /// The engine's name and version.
    pub engine: String,
    /// The best lines, best first, scored for White.
    pub lines: Vec<Line>,
}

/// A row of `games` that can be reviewed. A game without moves and an analysis of the player have nothing to judge.
const HAS_MOVES: &str = "deleted_at IS NULL AND source <> :analysis AND ply_count > 0";
/// Newest first, as in the games list.
const NEWEST_FIRST: &str = "played_on DESC NULLS LAST, started_at DESC NULLS LAST, games.id DESC";

/// The ids of the games without a review among the newest `:newest`.
fn unreviewed() -> String {
    format!(
        "SELECT id FROM (SELECT id FROM games WHERE {HAS_MOVES} ORDER BY {NEWEST_FIRST} LIMIT :newest) AS newest
         WHERE NOT EXISTS (SELECT 1 FROM reviews WHERE game_id = newest.id)"
    )
}

impl Store {
    /// The games without a review among the newest `newest` in the library.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn unreviewed(&self, newest: u32) -> Result<Vec<i64>, StoreError> {
        let mut rows = self.conn.prepare_cached(&unreviewed())?;
        let ids = rows.query_map(
            named_params! { ":analysis": ANALYSIS, ":newest": newest },
            |row| row.get(0),
        )?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    /// All that is to be reviewed, in this order: what the player waits for, then the newest games first. That is what
    /// the player asked for, and what is [unreviewed](Self::unreviewed).
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn open_reviews(&self, newest: u32) -> Result<Vec<OpenReview>, StoreError> {
        let mut rows = self.conn.prepare_cached(&format!(
            "SELECT games.id, ply_count, depth, seconds, NOT EXISTS (
                 SELECT 1 FROM reviews WHERE game_id = games.id AND pass = 'quick' AND scoring_version = :rules
             ), is_first
             FROM games LEFT JOIN review_queue ON game_id = games.id AND NOT is_left
             WHERE {HAS_MOVES}
                 AND games.id IN (SELECT game_id FROM review_queue WHERE NOT is_left UNION {})
             ORDER BY is_first DESC NULLS LAST, {NEWEST_FIRST}",
            unreviewed()
        ))?;
        let open = rows.query_map(
            named_params! { ":analysis": ANALYSIS, ":newest": newest, ":rules": SCORING_VERSION },
            |row| {
                Ok(OpenReview {
                    game: row.get(0)?,
                    plies: row.get(1)?,
                    needs_quick: row.get(4)?,
                    deep: Effort::of(row.get(2)?, row.get(3)?),
                    is_first: row.get::<_, Option<bool>>(5)?.unwrap_or(false),
                })
            },
        )?;
        Ok(open.collect::<Result<_, _>>()?)
    }

    /// Puts a deep review of this game before all others. Returns whether there is something to do: not if the game can't
    /// be reviewed.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn queue_deep_review(&mut self, game: i64, effort: Effort) -> Result<bool, StoreError> {
        let (depth, seconds) = effort.columns();
        let tx = self.conn.transaction()?;
        // What was found with less effort is of no use.
        tx.execute(
            "DELETE FROM review_queue WHERE game_id = ?1 AND (depth IS NOT ?2 OR seconds IS NOT ?3)",
            params![game, depth, seconds],
        )?;
        let queued = tx
            .prepare_cached(&format!(
                "INSERT INTO review_queue (game_id, depth, seconds, is_first)
                 SELECT id, :depth, :seconds, 1 FROM games WHERE id = :game AND {HAS_MOVES}
                 ON CONFLICT (game_id) DO UPDATE SET is_first = 1, is_left = 0"
            ))?
            .execute(named_params! {
                ":game": game, ":depth": depth, ":seconds": seconds, ":analysis": ANALYSIS,
            })?;
        tx.commit()?;
        Ok(queued > 0)
    }

    /// The deep review of this game that is still to be made.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn queued_deep_review(&self, game: i64) -> Result<Option<Effort>, StoreError> {
        let mut rows = self.conn.prepare_cached(
            "SELECT depth, seconds FROM review_queue WHERE game_id = ?1 AND NOT is_left",
        )?;
        let mut efforts = rows.query_map([game], |row| Ok(Effort::of(row.get(0)?, row.get(1)?)))?;
        Ok(efforts.next().transpose()?.flatten())
    }

    /// Whether the player asked for a review that is still to be made.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn has_queued_reviews(&self) -> Result<bool, StoreError> {
        let mut rows = self
            .conn
            .prepare_cached("SELECT 1 FROM review_queue WHERE NOT is_left LIMIT 1")?;
        Ok(rows.exists([])?)
    }

    /// Takes a game out of the queue, with what was found so far.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn unqueue_review(&mut self, game: i64) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM review_queue WHERE game_id = ?1", [game])?;
        Ok(())
    }

    /// Lets the whole queue be, until [`Self::take_up_reviews`] or [`Self::forget_left_reviews`].
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn leave_reviews(&mut self) -> Result<(), StoreError> {
        self.conn
            .execute("UPDATE review_queue SET is_left = 1", [])?;
        Ok(())
    }

    /// Goes back on [`Self::leave_reviews`].
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn take_up_reviews(&mut self) -> Result<(), StoreError> {
        self.conn
            .execute("UPDATE review_queue SET is_left = 0", [])?;
        Ok(())
    }

    /// Forgets what the player no longer wants.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn forget_left_reviews(&mut self) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM review_queue WHERE is_left", [])?;
        Ok(())
    }

    /// Keeps what an unfinished deep review found, if the game is still in the queue. What another engine found before
    /// doesn't go together with it, and is thrown away.
    ///
    /// # Errors
    /// Fails on database errors. Then nothing is kept.
    pub fn keep_drafts(&mut self, game: i64, drafts: &[Draft]) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let mut clean =
            tx.prepare_cached("DELETE FROM review_drafts WHERE game_id = ?1 AND engine <> ?2")?;
        let mut insert = tx.prepare_cached(
            "INSERT OR REPLACE INTO review_drafts (game_id, look, ply, engine, lines)
             SELECT game_id, ?2, ?3, ?4, ?5 FROM review_queue WHERE game_id = ?1",
        )?;
        for draft in drafts {
            let (look, ply) = (
                draft.look.as_str(),
                i64::try_from(draft.ply).unwrap_or(i64::MAX),
            );
            clean.execute(params![game, draft.engine])?;
            let lines = written(&draft.lines);
            insert.execute(params![game, look, ply, draft.engine, lines])?;
        }
        drop((clean, insert));
        Ok(tx.commit()?)
    }

    /// What was found so far for the deep review of this game.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn drafts(&self, game: i64) -> Result<Vec<Draft>, StoreError> {
        let mut rows = self.conn.prepare_cached(
            "SELECT look, ply, engine, lines FROM review_drafts WHERE game_id = ?1 ORDER BY look, ply",
        )?;
        let drafts = rows.query_map([game], |row| {
            let look = row.get_ref(0)?.as_str()?;
            let look = Look::ALL.into_iter().find(|known| known.as_str() == look);
            Ok(Draft {
                look: look.ok_or_else(|| unreadable(0))?,
                ply: usize::try_from(row.get::<_, i64>(1)?).unwrap_or(usize::MAX),
                engine: row.get(2)?,
                lines: read(row.get_ref(3)?.as_str()?).ok_or_else(|| unreadable(3))?,
            })
        })?;
        Ok(drafts.collect::<Result<_, _>>()?)
    }
}

/// A game got this review. If the player asked for that, it is no longer open.
pub(crate) fn close(tx: &Transaction<'_>, game: i64, made: Search) -> Result<(), StoreError> {
    let (depth, seconds) = match made {
        Search::Quick { .. } => (None, None),
        Search::Deep(effort) => effort.columns(),
    };
    tx.prepare_cached(
        "DELETE FROM review_queue WHERE game_id = ?1 AND depth IS ?2 AND seconds IS ?3",
    )?
    .execute(params![game, depth, seconds])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chesson_analysis::Eval;

    use super::*;
    use crate::{
        MadeWith, Pass,
        reviews::testing::{MATE, SCORES, insert, made_with, reviewed},
    };

    const DEEP: Effort = Effort::Depth(22);

    fn made(search: Search) -> MadeWith {
        MadeWith {
            search,
            scoring_version: SCORING_VERSION,
            ..made_with()
        }
    }

    fn on(day: u32) -> String {
        MATE.replace("12.01", &format!("12.{day:02}"))
    }

    fn save(store: &mut Store, game: i64, search: Search) {
        let review = reviewed(MATE, &SCORES);
        assert!(
            store
                .save_review(game, &made(search), &review, &[])
                .unwrap()
        );
    }

    fn games(store: &Store, newest: u32) -> Vec<i64> {
        let open = store.open_reviews(newest).unwrap();
        open.iter().map(|open| open.game).collect()
    }

    // Verifies: FR-REV-01
    #[test]
    fn the_newest_games_without_a_review_are_found() {
        let mut store = Store::open_in_memory().unwrap();
        let games: Vec<i64> = [3, 5, 4, 1].map(|day| insert(&mut store, &on(day))).into();
        // Neither counts as one of the newest.
        insert(&mut store, "[Date \"2026.12.31\"]\n\n*");
        let tree = chesson_core::GameTree::from_text("1. e4").unwrap().tree;
        store.save_analysis(None, &tree).unwrap();

        assert_eq!(store.unreviewed(3).unwrap(), [games[1], games[2], games[0]]);
        assert_eq!(store.unreviewed(0).unwrap(), [0_i64; 0]);
        save(&mut store, games[2], Search::Quick { nodes: 1 });
        assert_eq!(store.unreviewed(3).unwrap(), [games[1], games[0]]);
        assert_eq!(store.unreviewed(9).unwrap(), [games[1], games[0], games[3]]);
    }

    // Verifies: FR-REV-10, FR-REV-11
    #[test]
    fn what_the_player_waits_for_goes_before_the_newest_games() {
        let mut store = Store::open_in_memory().unwrap();
        let [old, new, newer] = [1, 2, 3].map(|day| insert(&mut store, &on(day)));
        save(&mut store, old, Search::Quick { nodes: 1 });
        assert!(!store.has_queued_reviews().unwrap());
        assert!(store.queue_deep_review(old, DEEP).unwrap());
        assert!(store.has_queued_reviews().unwrap());
        assert_eq!(games(&store, 20), [old, newer, new]);
        let first = store.open_reviews(20).unwrap()[0];
        let expected = OpenReview {
            game: old,
            plies: 4,
            needs_quick: false,
            deep: Some(DEEP),
            is_first: true,
        };
        assert_eq!(first, expected);
        let second = store.open_reviews(20).unwrap()[1];
        assert!(second.needs_quick && !second.is_first);
        assert_eq!(games(&store, 0), [old]);

        // A deleted game is not reviewed, unless it comes back.
        store.delete_game(old).unwrap();
        assert_eq!(games(&store, 0), [0_i64; 0]);
        store.restore_game(old).unwrap();
        assert_eq!(games(&store, 0), [old]);

        // Another review of the game doesn't close it, and the one that was asked for does.
        save(&mut store, old, Search::Quick { nodes: 1 });
        save(&mut store, old, Search::Deep(Effort::Seconds(22)));
        assert_eq!(store.queued_deep_review(old).unwrap(), Some(DEEP));
        save(&mut store, old, Search::Deep(DEEP));
        assert_eq!(store.queued_deep_review(old).unwrap(), None);
        assert!(store.review(old, Pass::Quick).unwrap().is_some());

        // The last word counts, and a game without moves has nothing to search.
        assert!(store.queue_deep_review(old, Effort::Depth(24)).unwrap());
        assert!(store.queue_deep_review(old, Effort::Seconds(1)).unwrap());
        assert_eq!(
            store.queued_deep_review(old).unwrap(),
            Some(Effort::Seconds(1))
        );
        let empty = insert(&mut store, "[White \"Ann\"]\n\n*");
        assert!(!store.queue_deep_review(empty, DEEP).unwrap());
        assert!(!store.queue_deep_review(99, DEEP).unwrap());
    }

    // Verifies: FR-APP-07
    #[test]
    fn a_cancelled_queue_can_be_taken_up_again_until_it_is_forgotten() {
        let mut store = Store::open_in_memory().unwrap();
        let [first, second] = [1, 2].map(|day| insert(&mut store, &on(day)));
        for game in [first, second] {
            store.queue_deep_review(game, DEEP).unwrap();
        }
        store.unqueue_review(second).unwrap();
        store.leave_reviews().unwrap();
        assert_eq!(games(&store, 0), [0_i64; 0]);
        assert!(!store.has_queued_reviews().unwrap());
        assert_eq!(store.queued_deep_review(first).unwrap(), None);
        store.take_up_reviews().unwrap();
        assert_eq!(games(&store, 0), [first]);
        store.leave_reviews().unwrap();
        store.forget_left_reviews().unwrap();
        store.take_up_reviews().unwrap();
        assert_eq!(games(&store, 0), [0_i64; 0]);
    }

    // Verifies: NFR-REL-06
    #[test]
    fn what_an_unfinished_review_found_is_kept_as_long_as_it_is_of_use() {
        let mut store = Store::open_in_memory().unwrap();
        let tags = "[Site \"https://lichess.org/abcdefgh\"]\n[Date \"2026.12.01\"]\n\n";
        let game = insert(&mut store, &format!("{tags}1. f3 *"));
        let draft = |look, ply, score| Draft {
            look,
            ply,
            engine: "Stockfish 19".to_owned(),
            lines: vec![Line {
                score,
                moves: vec!["e2e4".to_owned(), "e7e5".to_owned()],
            }],
        };
        let drafts = [
            draft(Look::First, 0, Eval::Cp(-30)),
            draft(Look::First, 1, Eval::Mate(4)),
            draft(Look::Lapse, 0, Eval::Cp(-40)),
        ];
        // Nobody wants them.
        store.keep_drafts(game, &drafts).unwrap();
        assert_eq!(store.drafts(game).unwrap(), []);

        let queue = |store: &mut Store, effort| {
            store.queue_deep_review(game, effort).unwrap();
            store.keep_drafts(game, &drafts).unwrap();
            assert_eq!(store.drafts(game).unwrap(), drafts);
        };
        queue(&mut store, DEEP);
        assert!(store.queue_deep_review(game, DEEP).unwrap());
        assert_eq!(store.drafts(game).unwrap(), drafts);
        assert!(store.queue_deep_review(game, Effort::Seconds(9)).unwrap());
        assert_eq!(store.drafts(game).unwrap(), [], "of another search");

        queue(&mut store, DEEP);
        let newer = Draft {
            engine: "Stockfish 20".to_owned(),
            ..drafts[1].clone()
        };
        store
            .keep_drafts(game, std::slice::from_ref(&newer))
            .unwrap();
        assert_eq!(store.drafts(game).unwrap(), [newer], "of another engine");

        queue(&mut store, DEEP);
        store.unqueue_review(game).unwrap();
        assert_eq!(store.drafts(game).unwrap(), [], "nobody wants them");

        queue(&mut store, DEEP);
        insert(&mut store, &format!("{tags}1. f3 e5 *"));
        assert_eq!(store.drafts(game).unwrap(), [], "the game went on");
        assert_eq!(store.queued_deep_review(game).unwrap(), Some(DEEP));
    }
}
