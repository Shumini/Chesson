#![allow(clippy::unwrap_used)]
//! The pool of engines, with the scripted engine and, where `CHESSON_ENGINE` names one, with a real Stockfish.
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use chesson_engine::{
    Answer, Failure, Pool, PoolError, Program, Question, Recipe, Score, Searcher, Urgency,
};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uci");
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const RECIPE: Recipe = Recipe {
    nodes: 1000,
    lines: 3,
    hash_mb: 16,
};

fn starts(count: usize) -> Vec<(usize, Question)> {
    (0..count).map(|i| (i, Question::about(START))).collect()
}

/// Asks for `questions` and returns the answers by their numbers.
fn ask(
    pool: &Pool,
    questions: Vec<(usize, Question)>,
) -> (Vec<Option<Answer>>, Result<(), PoolError>) {
    let mut answers = vec![None; questions.len()];
    let result = pool.search(
        questions,
        RECIPE,
        Urgency::Now,
        &|| false,
        &mut |i, answer| assert!(answers[i].replace(answer).is_none()),
    );
    (answers, result)
}

// Verifies: FR-REV-02
#[test]
fn every_position_gets_one_answer_with_its_lines() {
    let pool = Pool::new(Program::new(FAKE), 3);
    let (answers, result) = ask(&pool, starts(50));
    assert_eq!(result, Ok(()));
    for answer in answers {
        let answer = answer.unwrap();
        assert_eq!(answer.engine, "FakeFish 1");
        let scores: Vec<Score> = answer.lines.iter().map(|line| line.score).collect();
        assert_eq!(scores, [Score::Cp(30), Score::Cp(20), Score::Cp(10)]);
    }
    assert_eq!(ask(&pool, Vec::new()).1, Ok(()));
}

// Verifies: NFR-REL-02
#[test]
fn a_crash_is_tried_once_more_and_then_told() {
    let folder = tempfile::tempdir().unwrap();
    let marker = folder.path().join("crashed");
    let once = Pool::new(Program::new(FAKE).arg("--crash-once").arg(&marker), 1);
    let (answers, result) = ask(&once, starts(5));
    assert_eq!(result, Ok(()));
    assert!(answers.iter().all(Option::is_some));
    assert!(marker.exists());

    let always = Pool::new(Program::new(FAKE).arg("--crash"), 2);
    let (answers, result) = ask(&always, starts(5));
    let last_words = vec!["out of ideas".to_owned()];
    let failure = Failure::Crashed;
    assert_eq!(
        result,
        Err(PoolError::Failed {
            failure,
            last_words
        })
    );
    assert!(answers.iter().all(Option::is_none));

    let missing = Pool::new(Program::new("/definitely/not/an/engine"), 2);
    assert!(matches!(
        ask(&missing, starts(1)).1,
        Err(PoolError::Failed {
            failure: Failure::NotStarted,
            ..
        })
    ));
    let illegal = vec![(0, Question::about("8/8/8/8/8/8/8/8 w - - 0 1"))];
    assert!(matches!(
        ask(&once, illegal).1,
        Err(PoolError::Failed {
            failure: Failure::Illegal,
            ..
        })
    ));
}

#[test]
fn what_is_waited_for_goes_first() {
    let pool = Pool::new(Program::new(FAKE), 1);
    // Also when the background is held back.
    pool.hold_back(true);
    let later = AtomicUsize::new(0);
    let at_the_end_of_now = Mutex::new(None);
    thread::scope(|scope| {
        let ask_now = || {
            assert_eq!(ask(&pool, starts(20)).1, Ok(()));
            *at_the_end_of_now.lock().unwrap() = Some(later.load(Ordering::Relaxed));
        };
        let result = pool.search(
            starts(2000),
            RECIPE,
            Urgency::Later,
            &|| at_the_end_of_now.lock().unwrap().is_some(),
            &mut |_, _| {
                if later.fetch_add(1, Ordering::Relaxed) == 0 {
                    scope.spawn(ask_now);
                }
            },
        );
        assert_eq!(
            result,
            Err(PoolError::Cancelled),
            "the later work ended first"
        );
    });
    assert!(at_the_end_of_now.lock().unwrap().unwrap() < 2000);
}

// Verifies: FR-APP-07
#[test]
fn a_cancel_is_quick_and_leaves_the_pool_usable() {
    // This engine never ends a search by itself.
    let pool = Pool::new(Program::new(FAKE).arg("--think"), 2);
    let is_cancelled = AtomicBool::new(false);
    thread::scope(|scope| {
        let waiting = scope.spawn(|| {
            let is_cancelled = || is_cancelled.load(Ordering::Relaxed);
            pool.search(
                starts(9),
                RECIPE,
                Urgency::Later,
                &is_cancelled,
                &mut |_, _| {},
            )
        });
        thread::sleep(Duration::from_millis(200));
        let start = Instant::now();
        is_cancelled.store(true, Ordering::Relaxed);
        assert_eq!(waiting.join().unwrap(), Err(PoolError::Cancelled));
        assert!(start.elapsed() < Duration::from_secs(1));
    });
}

/// The real engine. CI sets `CHESSON_ENGINE` on every system; `pnpm engine:fetch` says where it is.
// Verifies: NFR-FUNC-04
#[test]
fn stockfish_gives_the_same_answers_whoever_searches_and_in_whatever_order() {
    let Some(engine) = std::env::var_os("CHESSON_ENGINE") else {
        return;
    };
    let game = "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1 b7b5 a4b3 d7d6";
    let moves: Vec<String> = game.split(' ').map(str::to_owned).collect();
    let questions: Vec<(usize, Question)> = (0..=moves.len())
        .map(|ply| {
            let moves = moves[..ply].to_vec();
            let start_fen = START.to_owned();
            (ply, Question { start_fen, moves })
        })
        .collect();
    let answers = |size, reverse: bool| {
        let pool = Pool::new(Program::new(&engine).guarded_by(FAKE), size);
        let mut questions = questions.clone();
        if reverse {
            questions.reverse();
        }
        let (answers, result) = ask(&pool, questions);
        assert_eq!(result, Ok(()));
        answers
    };
    let alone = answers(1, false);
    assert!(alone.iter().flatten().all(|answer| answer.lines.len() == 3));
    assert_eq!(answers(3, true), alone);
}
