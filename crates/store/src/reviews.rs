//! What an engine made of the games (FR-REV-02, FR-REV-03, ADR 0026).

use chesson_analysis::{
    BothSides, Eval, Found, GameReview, Insight, Label, Line, ReviewedMove, ReviewedPosition,
};
use chesson_core::{Phases, Placed};
use rusqlite::{OptionalExtension, Row, TransactionBehavior, params, types::Type};

use serde::{Deserialize, Serialize};

use crate::{Store, StoreError, mistakes, review_queue};

/// The two reviews that a game can have beside each other (FR-REV-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pass {
    /// The one that every game gets.
    Quick,
    /// The one that the player asks for.
    Deep,
}

impl Pass {
    fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Deep => "deep",
        }
    }
}

/// How far the engine searches each position in a deep review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    /// To this depth, in half-moves.
    Depth(u32),
    /// For so many seconds.
    Seconds(u32),
}

impl Effort {
    /// The columns `depth` and `seconds`.
    pub(crate) fn columns(self) -> (Option<u32>, Option<u32>) {
        match self {
            Self::Depth(depth) => (Some(depth), None),
            Self::Seconds(seconds) => (None, Some(seconds)),
        }
    }

    /// What these columns say. `None` if both are empty.
    pub(crate) fn of(depth: Option<u32>, seconds: Option<u32>) -> Option<Self> {
        depth
            .map(Self::Depth)
            .or_else(|| seconds.map(Self::Seconds))
    }
}

/// How each position was searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// As in every quick review.
    Quick {
        /// How many nodes.
        nodes: u64,
    },
    /// As the player chose it.
    Deep(Effort),
}

impl Search {
    /// Which of the two reviews it makes.
    pub fn pass(self) -> Pass {
        match self {
            Self::Quick { .. } => Pass::Quick,
            Self::Deep(_) => Pass::Deep,
        }
    }
}

/// What a review was made with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeWith {
    /// The version of the scoring model.
    pub scoring_version: u32,
    /// The engine's name and version.
    pub engine: String,
    /// How far it searched each position.
    pub search: Search,
    /// How many lines it looked for.
    pub lines: u32,
    /// The size of its hash table, in MB.
    pub hash_mb: u32,
}

/// A review as it is in the library.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredReview {
    /// What it was made with.
    pub made_with: MadeWith,
    /// The review.
    pub review: GameReview,
}

impl Store {
    /// Keeps the review of a game in the place of the one before of the same pass, with the tactics (FR-REV-21) and the
    /// puzzles in it (FR-TAC-05). A review by other rules goes too, and what the player asked for is no longer open.
    /// Returns whether it was kept: not if the game is gone or got more moves meanwhile.
    ///
    /// # Errors
    /// Fails on database errors. Then nothing has changed.
    pub fn save_review(
        &mut self,
        game: i64,
        made_with: &MadeWith,
        review: &GameReview,
        insights: &[Insight],
    ) -> Result<bool, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let plies: Option<i64> = tx
            .prepare_cached("SELECT ply_count FROM games WHERE id = ?1")?
            .query_row([game], |row| row.get(0))
            .optional()?;
        let positions = i64::try_from(review.positions.len()).unwrap_or(i64::MAX);
        if plies.map(|plies| plies + 1) != Some(positions) {
            return Ok(false);
        }
        let pass = made_with.search.pass();
        tx.prepare_cached(
            "DELETE FROM reviews WHERE game_id = ?1 AND (pass = ?2 OR scoring_version <> ?3)",
        )?
        .execute(params![game, pass.as_str(), made_with.scoring_version])?;
        let (nodes, (depth, seconds)) = match made_with.search {
            Search::Quick { nodes } => (Some(nodes.cast_signed()), (None, None)),
            Search::Deep(effort) => (None, effort.columns()),
        };
        let id: i64 = tx
            .prepare_cached(
                "INSERT INTO reviews (game_id, pass, scoring_version, engine, nodes, depth, seconds, lines, hash_mb,
                    white_accuracy, black_accuracy, white_rating, black_rating, middlegame_ply, endgame_ply)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) RETURNING id",
            )?
            .query_row(
                params![
                    game,
                    pass.as_str(),
                    made_with.scoring_version,
                    made_with.engine,
                    nodes,
                    depth,
                    seconds,
                    made_with.lines,
                    made_with.hash_mb,
                    review.accuracy.white,
                    review.accuracy.black,
                    review.rating.white,
                    review.rating.black,
                    review.phases.middlegame,
                    review.phases.endgame,
                ],
                |row| row.get(0),
            )?;
        let mut insert = tx.prepare_cached(
            "INSERT INTO review_positions (review_id, ply, cp, mate, white_win, lines, label, accuracy, best)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for (ply, position) in (0_u32..).zip(&review.positions) {
            let (cp, mate) = match position.found.score {
                Eval::Cp(cp) => (Some(cp), None),
                Eval::Mate(mate) => (None, Some(mate)),
            };
            let played = position.played.as_ref();
            insert.execute(params![
                id,
                ply,
                cp,
                mate,
                position.white_win,
                written(&position.found.lines),
                played.map(|played| played.label.as_str()),
                played.map(|played| played.accuracy),
                played.map(|played| &played.best),
            ])?;
        }
        drop(insert);
        let mut insert = tx.prepare_cached(
            "INSERT INTO motifs (review_id, ply, side, outcome, motif, piece, square, targets)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (ply, insight) in (0_u32..).zip(insights) {
            // The first half-move is 1.
            let is_white = ply.is_multiple_of(2) != review.is_white_first;
            for record in &insight.motifs {
                let tactic = &record.tactic;
                let targets: Vec<String> = tactic.targets.iter().copied().map(named).collect();
                insert.execute(params![
                    id,
                    ply,
                    if is_white { "white" } else { "black" },
                    record.outcome.as_str(),
                    tactic.motif.as_str(),
                    tactic.by.role.char().to_string(),
                    tactic.by.square.to_string(),
                    targets.join(" "),
                ])?;
            }
        }
        drop(insert);
        mistakes::save(&tx, id, review.is_white_first, insights)?;
        review_queue::close(&tx, game, made_with.search)?;
        tx.commit()?;
        Ok(true)
    }

    /// This review of a game, or `None` if there is none.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn review(&self, game: i64, pass: Pass) -> Result<Option<StoredReview>, StoreError> {
        let mut head = self.conn.prepare_cached(
            "SELECT reviews.id, scoring_version, engine, nodes, lines, hash_mb, white_accuracy, black_accuracy,
                white_rating, black_rating, middlegame_ply, endgame_ply, start_fen LIKE '% w %', depth, seconds
             FROM reviews JOIN games ON games.id = game_id
             WHERE game_id = ?1 AND pass = ?2 AND deleted_at IS NULL",
        )?;
        let found = head
            .query_row(params![game, pass.as_str()], |row| {
                let nodes: Option<i64> = row.get(3)?;
                let effort = Effort::of(row.get(13)?, row.get(14)?);
                let stored = StoredReview {
                    made_with: MadeWith {
                        scoring_version: row.get(1)?,
                        engine: row.get(2)?,
                        search: effort.map_or(
                            Search::Quick {
                                nodes: nodes.unwrap_or_default().cast_unsigned(),
                            },
                            Search::Deep,
                        ),
                        lines: row.get(4)?,
                        hash_mb: row.get(5)?,
                    },
                    review: GameReview {
                        accuracy: BothSides {
                            white: row.get(6)?,
                            black: row.get(7)?,
                        },
                        rating: BothSides {
                            white: row.get(8)?,
                            black: row.get(9)?,
                        },
                        phases: Phases {
                            middlegame: row.get(10)?,
                            endgame: row.get(11)?,
                        },
                        is_white_first: row.get(12)?,
                        positions: Vec::new(),
                    },
                };
                Ok((row.get::<_, i64>(0)?, stored))
            })
            .optional()?;
        let Some((id, mut stored)) = found else {
            return Ok(None);
        };
        stored.review.positions = self
            .conn
            .prepare_cached(
                "SELECT cp, mate, white_win, lines, label, accuracy, best
                 FROM review_positions WHERE review_id = ?1 ORDER BY ply",
            )?
            .query_map([id], position)?
            .collect::<Result<_, _>>()?;
        Ok(Some(stored))
    }

    /// The review that counts, as in the view `shown_reviews`: the deep one if there is one.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn shown_review(&self, game: i64) -> Result<Option<StoredReview>, StoreError> {
        match self.review(game, Pass::Deep)? {
            None => self.review(game, Pass::Quick),
            deep => Ok(deep),
        }
    }
}

/// A piece on its square, as `ke8`.
fn named(piece: Placed) -> String {
    format!("{}{}", piece.role.char(), piece.square)
}

/// One line per row, as `cp 31 e2e4 e7e5` or `mate -2 ...`.
pub(crate) fn written(lines: &[Line]) -> String {
    let rows: Vec<String> = lines
        .iter()
        .map(|line| {
            let (kind, value) = match line.score {
                Eval::Cp(value) => ("cp", value),
                Eval::Mate(value) => ("mate", value),
            };
            format!("{kind} {value} {}", line.moves.join(" "))
        })
        .collect();
    rows.join("\n")
}

pub(crate) fn read(lines: &str) -> Option<Vec<Line>> {
    let line = |row: &str| {
        let mut words = row.split(' ');
        let (kind, value) = (words.next()?, words.next()?.parse().ok()?);
        Some(Line {
            score: match kind {
                "cp" => Eval::Cp(value),
                "mate" => Eval::Mate(value),
                _ => return None,
            },
            moves: words.map(str::to_owned).collect(),
        })
    };
    lines.lines().map(line).collect()
}

/// The error for a text in this column that this version of the app doesn't write.
pub(crate) fn unreadable(column: usize) -> rusqlite::Error {
    let error = "not as this version writes it".into();
    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error)
}

fn position(row: &Row<'_>) -> rusqlite::Result<ReviewedPosition> {
    let score = match row.get(0)? {
        Some(cp) => Eval::Cp(cp),
        None => Eval::Mate(row.get(1)?),
    };
    let lines = read(row.get_ref(3)?.as_str()?).ok_or_else(|| unreadable(3))?;
    let played = match row.get::<_, Option<String>>(4)? {
        None => None,
        Some(label) => Some(ReviewedMove {
            label: Label::from_name(&label).ok_or_else(|| unreadable(4))?,
            accuracy: row.get(5)?,
            best: row.get(6)?,
        }),
    };
    Ok(ReviewedPosition {
        found: Found { score, lines },
        white_win: row.get(2)?,
        played,
    })
}

/// Games with reviews.
#[cfg(test)]
pub(crate) mod testing {
    use chesson_core::{GameStatus, GameTree, ParsedGame};

    use super::*;
    use crate::{Inserted, NewGame};

    fn parsed(pgn: &str) -> ParsedGame {
        GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap().1
    }

    pub(crate) fn insert(store: &mut Store, pgn: &str) -> i64 {
        let parsed = &parsed(pgn);
        let source = "pgn";
        match store
            .insert_games(&[NewGame {
                source,
                pgn,
                parsed,
            }])
            .unwrap()[0]
        {
            Inserted::New(id) | Inserted::Continued(id) => id,
            other => panic!("{other:?}"),
        }
    }

    pub(crate) fn made_with() -> MadeWith {
        MadeWith {
            scoring_version: 3,
            engine: "Stockfish 19".to_owned(),
            search: Search::Quick { nodes: 200_000 },
            lines: 3,
            hash_mb: 16,
        }
    }

    /// A review of the game with these evaluations, each with the move that comes next as the best.
    pub(crate) fn reviewed(pgn: &str, scores: &[Eval]) -> GameReview {
        let game = parsed(pgn);
        let found: Vec<Found> = scores
            .iter()
            .enumerate()
            .map(|(ply, &score)| match game.moves.get(ply) {
                None => Found::at_the_end(GameStatus::Checkmate).unwrap(),
                Some(next) => Found::from_lines(vec![
                    Line {
                        score,
                        moves: vec![next.uci.clone(), "a7a6".to_owned()],
                    },
                    Line {
                        score: Eval::Mate(-4),
                        moves: vec!["h2h3".to_owned()],
                    },
                ])
                .unwrap(),
            })
            .collect();
        chesson_analysis::review(&game, &found).unwrap()
    }

    pub(crate) const MATE: &str =
        "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.01\"]\n\n1. f3 e5 2. g4 Qh4# 0-1";
    pub(crate) const SCORES: [Eval; 5] = [
        Eval::Cp(20),
        Eval::Cp(-70),
        Eval::Cp(-60),
        Eval::Mate(-1),
        Eval::Mate(0),
    ];
}

#[cfg(test)]
mod tests {
    use chesson_analysis::{MotifRecord, Outcome};
    use chesson_core::{
        Motif, Tactic,
        shakmaty::{Role, Square},
    };

    use super::{testing::*, *};
    use crate::{GameQuery, GameSort};

    // Verifies: FR-REV-02, FR-REV-03, FR-DB-01
    #[test]
    fn a_review_comes_back_as_it_was() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, MATE);
        assert_eq!(store.review(game, Pass::Quick).unwrap(), None);
        let accuracy = store.summary(game).unwrap().unwrap().accuracy;
        assert_eq!(accuracy, BothSides::default());

        let review = reviewed(MATE, &SCORES);
        assert!(store.save_review(game, &made_with(), &review, &[]).unwrap());
        let stored = store.review(game, Pass::Quick).unwrap().unwrap();
        assert_eq!(stored.made_with, made_with());
        assert_eq!(stored.review, review);
        assert_eq!(
            store.summary(game).unwrap().unwrap().accuracy,
            review.accuracy
        );

        // A second one takes the place of the first.
        let engine = "Stockfish 20".to_owned();
        let other = MadeWith {
            engine,
            ..made_with()
        };
        assert!(store.save_review(game, &other, &review, &[]).unwrap());
        assert_eq!(
            store.review(game, Pass::Quick).unwrap().unwrap().made_with,
            other
        );

        // Only a whole review is kept, and only of a game that is there.
        let mut part = review.clone();
        part.positions.pop();
        assert!(!store.save_review(game, &other, &part, &[]).unwrap());
        assert!(!store.save_review(99, &other, &review, &[]).unwrap());
    }

    // Verifies: FR-REV-10
    #[test]
    fn a_deep_review_is_kept_beside_the_quick_one_and_counts() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, MATE);
        let quick = reviewed(MATE, &SCORES);
        let mut scores = SCORES;
        scores[1] = Eval::Cp(-30);
        let deep = reviewed(MATE, &scores);
        assert_ne!(quick.accuracy, deep.accuracy);
        let of = |search| MadeWith {
            search,
            ..made_with()
        };
        let accuracy = |store: &Store| store.summary(game).unwrap().unwrap().accuracy;
        let search = Search::Deep(Effort::Depth(22));
        store.save_review(game, &of(search), &deep, &[]).unwrap();
        store.save_review(game, &made_with(), &quick, &[]).unwrap();
        assert_eq!(accuracy(&store), deep.accuracy);
        assert_eq!(
            store
                .games(&GameQuery {
                    limit: 9,
                    ..GameQuery::default()
                })
                .unwrap()
                .games
                .len(),
            1
        );

        let stored = store.review(game, Pass::Deep).unwrap().unwrap();
        assert_eq!((stored.made_with, &stored.review), (of(search), &deep));
        let stored = store.review(game, Pass::Quick).unwrap().unwrap();
        assert_eq!((stored.made_with, &stored.review), (made_with(), &quick));
        assert_eq!(store.shown_review(game).unwrap().unwrap().review, deep);

        // Another deep one takes its place, and so does a quick one by newer rules.
        let search = Search::Deep(Effort::Seconds(5));
        store.save_review(game, &of(search), &deep, &[]).unwrap();
        let stored = store.review(game, Pass::Deep).unwrap().unwrap();
        assert_eq!(stored.made_with.search, search);
        let newer = MadeWith {
            scoring_version: 4,
            ..made_with()
        };
        store.save_review(game, &newer, &quick, &[]).unwrap();
        assert_eq!(store.review(game, Pass::Deep).unwrap(), None);
        assert_eq!(store.shown_review(game).unwrap().unwrap().review, quick);
        assert_eq!(accuracy(&store), quick.accuracy);
    }

    // Verifies: FR-REV-21
    #[test]
    fn the_tactics_are_kept_with_the_review() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, MATE);
        let review = reviewed(MATE, &SCORES);
        let placed = |role, square| Placed { role, square };
        let fork = Tactic {
            motif: Motif::Fork,
            by: placed(Role::Knight, Square::C7),
            targets: vec![
                placed(Role::King, Square::E8),
                placed(Role::Rook, Square::A8),
            ],
            is_new: true,
        };
        let threat = Tactic {
            motif: Motif::MateThreat,
            by: placed(Role::Queen, Square::H4),
            targets: vec![placed(Role::King, Square::E1)],
            is_new: true,
        };
        let insight = |tactic: &Tactic, outcome| Insight {
            explanation: None,
            motifs: vec![MotifRecord {
                tactic: tactic.clone(),
                outcome,
            }],
            ..Insight::default()
        };
        let insights = [
            Insight::default(),
            insight(&fork, Outcome::Missed),
            insight(&threat, Outcome::Found),
            insight(&threat, Outcome::Allowed),
        ];
        let rows = |store: &Store| -> Vec<String> {
            let mut rows = store
                .conn
                .prepare(
                    "SELECT concat_ws(' ', ply, side, outcome, motif, piece, square, targets) FROM motifs ORDER BY id",
                )
                .unwrap();
            let rows = rows.query_map([], |row| row.get(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        let expected = [
            "1 white missed fork n c7 ke8 ra8",
            "2 black found mate_threat q h4 ke1",
            "3 white allowed mate_threat q h4 ke1",
        ];
        // The second review takes the place of the first, and so do its tactics.
        for _ in 0..2 {
            store
                .save_review(game, &made_with(), &review, &insights)
                .unwrap();
            assert_eq!(rows(&store), expected);
        }
        store.save_review(game, &made_with(), &review, &[]).unwrap();
        assert_eq!(rows(&store), [""; 0]);
    }

    // Verifies: FR-APP-14
    #[test]
    fn a_deleted_game_comes_back_with_its_review() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, MATE);
        let review = reviewed(MATE, &SCORES);
        store.save_review(game, &made_with(), &review, &[]).unwrap();
        store.delete_game(game).unwrap();
        assert_eq!(store.review(game, Pass::Quick).unwrap(), None);
        assert_eq!(store.summary(game).unwrap(), None);
        store.restore_game(game).unwrap();
        assert_eq!(
            store.review(game, Pass::Quick).unwrap().unwrap().review,
            review
        );

        // Once it is gone for good, so is the review.
        store.conn.execute("DELETE FROM games", []).unwrap();
        for table in ["reviews", "review_positions"] {
            let count = format!("SELECT count(*) FROM {table}");
            let left: u32 = store.conn.query_row(&count, [], |row| row.get(0)).unwrap();
            assert_eq!(left, 0, "{table}");
        }
    }

    #[test]
    fn a_game_that_goes_on_needs_a_new_review() {
        let mut store = Store::open_in_memory().unwrap();
        let tags = "[Site \"https://lichess.org/abcdefgh\"]\n[Date \"2026.12.01\"]\n\n";
        let short = format!("{tags}1. f3 *");
        let game = insert(&mut store, &short);
        let review = reviewed(&short, &SCORES[..2]);
        assert!(store.save_review(game, &made_with(), &review, &[]).unwrap());
        assert_eq!(insert(&mut store, &format!("{tags}1. f3 e5 *")), game);
        assert_eq!(store.review(game, Pass::Quick).unwrap(), None);
        // One that was made meanwhile comes too late.
        assert!(!store.save_review(game, &made_with(), &review, &[]).unwrap());
    }

    // Verifies: FR-DB-01
    #[test]
    fn games_are_sorted_by_opening_and_accuracy() {
        let mut store = Store::open_in_memory().unwrap();
        let berlin = insert(
            &mut store,
            "[White \"Ann\"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 *",
        );
        let dutch = insert(&mut store, "[Black \"ann\"]\n\n1. d4 f5 *");
        let odd = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n\n1. e4 *";
        let none = insert(&mut store, odd);
        let summary = store.summary(berlin).unwrap().unwrap();
        assert_eq!(summary.eco.as_deref(), Some("C65"));
        assert_eq!(
            summary.opening.as_deref(),
            Some("Ruy Lopez: Berlin Defense")
        );

        // Only the player's own accuracy counts: White's here, Black's there.
        for (game, white, black) in [(berlin, 70.0, 99.0), (dutch, 60.0, 80.0)] {
            let accuracy =
                "INSERT INTO reviews (game_id, pass, scoring_version, engine, nodes, lines, hash_mb,
                white_accuracy, black_accuracy) VALUES (?1, 'quick', 3, '', 1, 1, 1, ?2, ?3)";
            store
                .conn
                .execute(accuracy, params![game, white, black])
                .unwrap();
        }
        let sorted = |store: &Store, sort, ascending| {
            let limit = 9;
            let query = GameQuery {
                sort,
                ascending,
                limit,
                ..GameQuery::default()
            };
            let games = store.games(&query).unwrap().games;
            games.iter().map(|game| game.id).collect::<Vec<_>>()
        };
        let by_opening = |ascending| sorted(&store, GameSort::Opening, ascending);
        assert_eq!(by_opening(true), [dutch, berlin, none]);
        assert_eq!(by_opening(false), [berlin, dutch, none]);

        // Games of others go by the average of both players.
        let by_accuracy = |store: &Store, asc| sorted(store, GameSort::Accuracy, asc);
        assert_eq!(by_accuracy(&store, true), [dutch, berlin, none]);
        // The name is the player's in each of the three ways.
        for way in 0..3 {
            match way {
                0 => store.set_profile_name("Ann").unwrap(),
                1 => {
                    store.set_profile_name("").unwrap();
                    store.mark_my_name("Ann", true).unwrap();
                }
                _ => {
                    store.mark_my_name("Ann", false).unwrap();
                    store.add_account("lichess", "ann", "{}").unwrap();
                }
            }
            assert_eq!(by_accuracy(&store, false), [dutch, berlin, none], "{way}");
            assert_eq!(by_accuracy(&store, true), [berlin, dutch, none], "{way}");
        }
    }
}
