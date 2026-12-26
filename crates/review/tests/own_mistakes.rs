#![allow(clippy::unwrap_used)]
//! The puzzles from the mistakes in reference games have one solution each, by a much deeper search (FR-TAC-05).
//!
//! It needs the real engine, as `reference_games.rs` does.

use std::{collections::BTreeMap, iter};

use chesson_analysis::{Eval, Label};
use chesson_core::PgnGames;
use chesson_engine::{Limit, Machine, Pool, Program, Question, Recipe, Score, Searcher, Urgency};
use chesson_review::{Reviewer, Sheet};

const GAMES: &str = include_str!("games/reference.pgn");
/// So many of them have enough mistakes, and don't take minutes.
const FIRST: usize = 15;
/// So many of the mistakes that make no puzzle are looked at.
const REJECTED: usize = 10;

/// What a review doesn't have the time for: 15 times the nodes of its closest look.
const DEEP: Recipe = Recipe {
    warm_up: 0,
    limit: Limit::Nodes(1_500_000),
    lines: 2,
    hash_mb: 64,
};
/// A move that costs so many points of the chance to win is a Mistake.
const MISTAKE: f64 = 10.0;

/// A mistake in one of the games, with the move that the review calls the best instead.
struct Mistake {
    name: String,
    question: Question,
    is_white: bool,
    best: String,
    is_puzzle: bool,
}

// Verifies: FR-TAC-05
#[test]
fn every_puzzle_has_one_solution_and_the_ambiguous_ones_are_rejected() {
    let Some(engine) = std::env::var_os("CHESSON_ENGINE") else {
        return;
    };
    let pool = || Pool::new(Program::new(&engine), Machine::this().engines(), None);
    let mistakes = mistakes(&Reviewer::new(pool()));

    let runs = mistakes.iter().enumerate();
    let runs = runs.map(|(i, mistake)| vec![(i, mistake.question.clone())]);
    let mut answers = BTreeMap::new();
    pool()
        .search(
            runs.collect(),
            DEEP,
            Urgency::Now,
            &|| false,
            &mut |i, answer| {
                answers.insert(i, answer);
            },
        )
        .unwrap();

    let (mut puzzles, mut ambiguous) = (0, 0);
    for (i, mistake) in mistakes.iter().enumerate() {
        let win = |score: Score| {
            let eval = match score.for_white(mistake.is_white) {
                Score::Cp(value) => Eval::Cp(value),
                Score::Mate(value) => Eval::Mate(value),
            };
            let white = eval.white_win_percent(mistake.is_white);
            if mistake.is_white {
                white
            } else {
                100.0 - white
            }
        };
        let [best, second] = &answers[&i].lines[..] else {
            panic!("{} has a single move", mistake.name);
        };
        let gap = win(best.score) - win(second.score);
        if mistake.is_puzzle {
            assert_eq!(best.moves[0], mistake.best, "{}", mistake.name);
            assert!(gap >= MISTAKE, "{} by {gap}", mistake.name);
            puzzles += 1;
        } else if gap < MISTAKE {
            ambiguous += 1;
        }
    }
    // The games have enough of both.
    assert!(
        puzzles >= 10 && ambiguous >= 5,
        "{puzzles} puzzles, {ambiguous} ambiguous"
    );
}

/// The Mistakes and Blunders of the first games, reviewed as the app does it.
fn mistakes(reviewer: &Reviewer) -> Vec<Mistake> {
    let mut mistakes = Vec::new();
    let games = PgnGames::new(GAMES.as_bytes()).take(FIRST);
    for (number, game) in iter::zip(1.., games) {
        let mut sheet = Sheet::new(&game.unwrap().text.unwrap()).unwrap();
        reviewer
            .fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})
            .unwrap();
        let review = sheet.review().unwrap();
        let insights = sheet.insights(&review).unwrap();
        let game = sheet.game();
        let rejected = |mistakes: &[Mistake]| mistakes.iter().filter(|m| !m.is_puzzle).count();
        for (ply, position) in review.positions.iter().enumerate().skip(1) {
            let played = position.played.as_ref().unwrap();
            let is_puzzle = insights[ply].puzzle.is_some();
            if !matches!(played.label, Label::Mistake | Label::Blunder) {
                assert!(!is_puzzle);
                continue;
            }
            if !is_puzzle && rejected(&mistakes) == REJECTED {
                continue;
            }
            let before = game.moves[..ply - 1].iter();
            mistakes.push(Mistake {
                name: format!("half-move {ply} of game {number}"),
                question: Question {
                    start_fen: game.start_fen.clone(),
                    moves: before.map(|played| played.uci.clone()).collect(),
                },
                is_white: (ply % 2 == 1) == review.is_white_first,
                best: review.positions[ply - 1].found.lines[0].moves[0].clone(),
                is_puzzle,
            });
        }
    }
    mistakes
}
