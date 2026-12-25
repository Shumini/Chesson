//! What an engine made of the games (FR-REV-02, FR-REV-03, ADR 0026).

use chesson_analysis::{
    BothSides, Eval, Found, GameReview, Insight, Label, Line, ReviewedMove, ReviewedPosition,
};
use chesson_core::{Phases, Placed};
use rusqlite::{OptionalExtension, Row, TransactionBehavior, params, types::Type};

use crate::{ANALYSIS, Store, StoreError, mistakes};

/// What a review was made with. The same again gives the same review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeWith {
    /// The version of the scoring model.
    pub scoring_version: u32,
    /// The engine's name and version.
    pub engine: String,
    /// How many nodes it searched in each position.
    pub nodes: u64,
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
    /// Keeps the review of a game in the place of the one before, with the tactics (FR-REV-21) and the puzzles in it
    /// (FR-TAC-05). Returns whether it was kept: not if the game is gone or got more moves meanwhile.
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
        tx.prepare_cached("DELETE FROM reviews WHERE game_id = ?1")?
            .execute([game])?;
        let id: i64 = tx
            .prepare_cached(
                "INSERT INTO reviews (game_id, scoring_version, engine, nodes, lines, hash_mb, white_accuracy,
                    black_accuracy, white_rating, black_rating, middlegame_ply, endgame_ply)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) RETURNING id",
            )?
            .query_row(
                params![
                    game,
                    made_with.scoring_version,
                    made_with.engine,
                    made_with.nodes.cast_signed(),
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
        tx.commit()?;
        Ok(true)
    }

    /// The review of a game, or `None` if there is none.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn review(&self, game: i64) -> Result<Option<StoredReview>, StoreError> {
        let mut head = self.conn.prepare_cached(
            "SELECT reviews.id, scoring_version, engine, nodes, lines, hash_mb, white_accuracy, black_accuracy,
                white_rating, black_rating, middlegame_ply, endgame_ply, start_fen LIKE '% w %'
             FROM reviews JOIN games ON games.id = game_id WHERE game_id = ?1 AND deleted_at IS NULL",
        )?;
        let found = head
            .query_row([game], |row| {
                let stored = StoredReview {
                    made_with: MadeWith {
                        scoring_version: row.get(1)?,
                        engine: row.get(2)?,
                        nodes: row.get::<_, i64>(3)?.cast_unsigned(),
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

    /// The games without a review among the newest `newest` in the library, newest first. A game without moves and an
    /// analysis of the player don't count: there is nothing to judge.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn unreviewed(&self, newest: u32) -> Result<Vec<i64>, StoreError> {
        // In the order of the games list.
        let mut rows = self.conn.prepare_cached(
            "SELECT id FROM (
                SELECT id FROM games WHERE deleted_at IS NULL AND source <> ?1 AND ply_count > 0
                ORDER BY played_on DESC NULLS LAST, started_at DESC NULLS LAST, id DESC LIMIT ?2
             ) AS newest WHERE NOT EXISTS (SELECT 1 FROM reviews WHERE game_id = newest.id)",
        )?;
        let ids = rows.query_map(params![ANALYSIS, newest], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }
}

/// A piece on its square, as `ke8`.
fn named(piece: Placed) -> String {
    format!("{}{}", piece.role.char(), piece.square)
}

/// One line per row, as `cp 31 e2e4 e7e5` or `mate -2 ...`.
fn written(lines: &[Line]) -> String {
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

fn read(lines: &str) -> Option<Vec<Line>> {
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

fn position(row: &Row<'_>) -> rusqlite::Result<ReviewedPosition> {
    let unreadable = |column: usize| {
        let error = "not as this version writes it".into();
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error)
    };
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

#[cfg(test)]
mod tests {
    use chesson_analysis::{MotifRecord, Outcome};
    use chesson_core::{
        GameStatus, GameTree, Motif, ParsedGame, Tactic,
        shakmaty::{Role, Square},
    };

    use super::*;
    use crate::{GameQuery, GameSort, Inserted, NewGame};

    fn parsed(pgn: &str) -> ParsedGame {
        GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap().1
    }

    fn insert(store: &mut Store, pgn: &str) -> i64 {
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

    fn made_with() -> MadeWith {
        MadeWith {
            scoring_version: 3,
            engine: "Stockfish 19".to_owned(),
            nodes: 200_000,
            lines: 3,
            hash_mb: 16,
        }
    }

    /// A review of the game with these evaluations, each with the move that comes next as the best.
    fn reviewed(pgn: &str, scores: &[Eval]) -> GameReview {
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

    const MATE: &str =
        "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.01\"]\n\n1. f3 e5 2. g4 Qh4# 0-1";
    const SCORES: [Eval; 5] = [
        Eval::Cp(20),
        Eval::Cp(-70),
        Eval::Cp(-60),
        Eval::Mate(-1),
        Eval::Mate(0),
    ];

    // Verifies: FR-REV-02, FR-REV-03, FR-DB-01
    #[test]
    fn a_review_comes_back_as_it_was() {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert(&mut store, MATE);
        assert_eq!(store.review(game).unwrap(), None);
        let accuracy = store.summary(game).unwrap().unwrap().accuracy;
        assert_eq!(accuracy, BothSides::default());

        let review = reviewed(MATE, &SCORES);
        assert!(store.save_review(game, &made_with(), &review, &[]).unwrap());
        let stored = store.review(game).unwrap().unwrap();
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
        assert_eq!(store.review(game).unwrap().unwrap().made_with, other);

        // Only a whole review is kept, and only of a game that is there.
        let mut part = review.clone();
        part.positions.pop();
        assert!(!store.save_review(game, &other, &part, &[]).unwrap());
        assert!(!store.save_review(99, &other, &review, &[]).unwrap());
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
        assert_eq!(store.review(game).unwrap(), None);
        assert_eq!(store.summary(game).unwrap(), None);
        store.restore_game(game).unwrap();
        assert_eq!(store.review(game).unwrap().unwrap().review, review);

        // Once it is gone for good, so is the review.
        store.conn.execute("DELETE FROM games", []).unwrap();
        for table in ["reviews", "review_positions"] {
            let count = format!("SELECT count(*) FROM {table}");
            let left: u32 = store.conn.query_row(&count, [], |row| row.get(0)).unwrap();
            assert_eq!(left, 0, "{table}");
        }
    }

    // Verifies: FR-REV-01
    #[test]
    fn the_newest_games_without_a_review_are_found() {
        let mut store = Store::open_in_memory().unwrap();
        let on = |day: u32| MATE.replace("12.01", &format!("12.{day:02}"));
        let games: Vec<i64> = [3, 5, 4, 1].map(|day| insert(&mut store, &on(day))).into();
        // Neither counts as one of the newest.
        insert(&mut store, "[Date \"2026.12.31\"]\n\n*");
        let tree = GameTree::from_text("1. e4").unwrap().tree;
        store.save_analysis(None, &tree).unwrap();

        assert_eq!(store.unreviewed(3).unwrap(), [games[1], games[2], games[0]]);
        assert_eq!(store.unreviewed(0).unwrap(), [0_i64; 0]);
        let review = reviewed(MATE, &SCORES);
        store
            .save_review(games[2], &made_with(), &review, &[])
            .unwrap();
        assert_eq!(store.unreviewed(3).unwrap(), [games[1], games[0]]);
        assert_eq!(store.unreviewed(9).unwrap(), [games[1], games[0], games[3]]);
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
        assert_eq!(store.review(game).unwrap(), None);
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
                "INSERT INTO reviews (game_id, scoring_version, engine, nodes, lines, hash_mb,
                white_accuracy, black_accuracy) VALUES (?1, 3, '', 1, 1, 1, ?2, ?3)";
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
