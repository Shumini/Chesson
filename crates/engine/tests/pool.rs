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
    Answer, Failure, Limit, Pool, PoolError, Program, Question, Recipe, Run, Score, Searcher,
    Urgency,
};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uci");
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const RECIPE: Recipe = Recipe {
    warm_up: 0,
    limit: Limit::Nodes(1000),
    lines: 3,
    hash_mb: 16,
};

/// So many runs of one position.
fn starts(count: usize) -> Vec<Run> {
    (0..count)
        .map(|i| vec![(i, Question::about(START))])
        .collect()
}

/// Asks for `runs` and returns the answers by their numbers.
fn ask(pool: &Pool, runs: Vec<Run>) -> (Vec<Option<Answer>>, Result<(), PoolError>) {
    ask_for(pool, runs, RECIPE)
}

fn ask_for(
    pool: &Pool,
    runs: Vec<Run>,
    recipe: Recipe,
) -> (Vec<Option<Answer>>, Result<(), PoolError>) {
    let mut answers = vec![None; runs.iter().map(Vec::len).sum()];
    let result = pool.search(runs, recipe, Urgency::Now, &|| false, &mut |i, answer| {
        assert!(answers[i].replace(answer).is_none());
    });
    (answers, result)
}

// Verifies: FR-REV-02
#[test]
fn every_position_gets_one_answer_with_its_lines() {
    let pool = Pool::new(Program::new(FAKE), 3, None);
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
    let once = Pool::new(Program::new(FAKE).arg("--crash-once").arg(&marker), 1, None);
    let (answers, result) = ask(&once, starts(5));
    assert_eq!(result, Ok(()));
    assert!(answers.iter().all(Option::is_some));
    assert!(marker.exists());

    let always = Pool::new(Program::new(FAKE).arg("--crash"), 2, None);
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

    let missing = Pool::new(Program::new("/definitely/not/an/engine"), 2, None);
    assert!(matches!(
        ask(&missing, starts(1)).1,
        Err(PoolError::Failed {
            failure: Failure::NotStarted,
            ..
        })
    ));
    let illegal = vec![vec![(0, Question::about("8/8/8/8/8/8/8/8 w - - 0 1"))]];
    assert!(matches!(
        ask(&once, illegal).1,
        Err(PoolError::Failed {
            failure: Failure::Illegal,
            ..
        })
    ));
}

const TWO_ROUNDS: Recipe = Recipe {
    warm_up: 300,
    ..RECIPE
};

/// A run with the start and the position after 1. e4.
fn two_positions() -> Run {
    let games = [vec![], vec!["e2e4".to_owned()]];
    let questions = games.map(|moves| Question {
        start_fen: START.to_owned(),
        moves,
    });
    questions.into_iter().enumerate().collect()
}

// Verifies: NFR-REL-02
#[test]
fn a_run_goes_on_after_a_crash_as_long_as_it_gets_further() {
    let folder = tempfile::tempdir().unwrap();
    // The run has four searches. The second crash comes later in it than the first one, or sooner.
    for (crashes, is_fine) in [("2,6", true), ("4,6", false)] {
        let diary = folder.path().join(crashes);
        let program = Program::new(FAKE)
            .arg("--crash-at")
            .arg(crashes)
            .arg(&diary);
        let (_, result) = ask_for(
            &Pool::new(program, 1, None),
            vec![two_positions()],
            TWO_ROUNDS,
        );
        assert_eq!(result.is_ok(), is_fine, "{crashes}");
    }
}

// Verifies: NFR-FUNC-04, NFR-REL-02
#[test]
fn a_run_is_searched_from_its_end_and_then_from_its_start_and_again_after_a_crash() {
    let folder = tempfile::tempdir().unwrap();
    let diary = folder.path().join("diary");
    // At the second answer.
    let program = Program::new(FAKE).arg("--crash-at").arg("4").arg(&diary);
    let pool = Pool::new(program, 1, None);
    let (answers, result) = ask_for(&pool, vec![two_positions()], TWO_ROUNDS);
    assert_eq!(result, Ok(()));
    assert!(answers.iter().all(Option::is_some));

    let whole_run = [
        "new game",
        "after e2e4, 300 nodes",
        "start, 300 nodes",
        "start, 1000 nodes",
        "after e2e4, 1000 nodes",
    ];
    let diary = std::fs::read_to_string(diary).unwrap();
    let mut asked = Vec::new();
    let mut position = "";
    for line in diary.lines() {
        if line == "ucinewgame" {
            asked.push("new game".to_owned());
        } else if let Some(nodes) = line.strip_prefix("go nodes ") {
            asked.push(format!("{position}, {nodes} nodes"));
        } else if line.ends_with(" moves e2e4") {
            position = "after e2e4";
        } else {
            position = "start";
        }
    }
    assert_eq!(asked, [whole_run, whole_run].concat());
}

#[test]
fn what_is_waited_for_goes_first() {
    let pool = Pool::new(Program::new(FAKE), 1, None);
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

// Verifies: NFR-PERF-02
#[test]
fn the_background_never_keeps_the_only_engine() {
    let pool = Pool::new(Program::new(FAKE), 1, None);
    let is_answered = AtomicBool::new(false);
    thread::scope(|scope| {
        let run: Run = (0..20_000).map(|i| (i, Question::about(START))).collect();
        let is_over = || is_answered.load(Ordering::Relaxed);
        let mut ask_now = Some(|| {
            assert_eq!(ask(&pool, starts(1)).1, Ok(()));
            is_answered.store(true, Ordering::Relaxed);
        });
        let result = pool.search(vec![run], RECIPE, Urgency::Later, &is_over, &mut |_, _| {
            if let Some(ask_now) = ask_now.take() {
                scope.spawn(ask_now);
            }
        });
        assert_eq!(result, Err(PoolError::Cancelled), "one run was all it did");
    });
}

// Verifies: FR-APP-07
#[test]
fn a_cancel_is_quick_and_stops_the_engines_in_the_middle_of_a_position() {
    // This engine never ends a search by itself.
    let folder = tempfile::tempdir().unwrap();
    let diary = folder.path().join("diary");
    let pool = Pool::new(Program::new(FAKE).arg("--think-aloud").arg(&diary), 2, None);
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
    let asked = || std::fs::read_to_string(&diary).unwrap();
    let start = Instant::now();
    while asked() != "go nodes 1000\nstop\n" {
        assert!(start.elapsed() < Duration::from_secs(9), "{:?}", asked());
        thread::sleep(Duration::from_millis(5));
    }
}

// Verifies: FR-REV-10
#[test]
fn a_position_is_searched_as_far_as_the_recipe_says() {
    let folder = tempfile::tempdir().unwrap();
    for (limit, go) in [
        (Limit::Depth(22), "go depth 22"),
        (Limit::MoveTimeMs(3000), "go movetime 3000"),
    ] {
        let diary = folder.path().join(go);
        // It writes down what it is asked and never crashes.
        let program = Program::new(FAKE).arg("--crash-at").arg("99").arg(&diary);
        let recipe = Recipe { limit, ..RECIPE };
        let (answers, result) = ask_for(&Pool::new(program, 1, None), starts(1), recipe);
        assert_eq!(result, Ok(()));
        let spent = answers[0].as_ref().unwrap().spent;
        assert_eq!((spent.nodes, spent.time), (1000, Duration::from_millis(5)));
        let asked = std::fs::read_to_string(diary).unwrap();
        assert_eq!(asked.lines().last(), Some(go));
    }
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
    let questions: Run = (0..=moves.len())
        .map(|ply| {
            let moves = moves[..ply].to_vec();
            let start_fen = START.to_owned();
            (ply, Question { start_fen, moves })
        })
        .collect();
    let recipe = Recipe {
        warm_up: 500,
        ..RECIPE
    };
    let answers = |size, reverse: bool| {
        let pool = Pool::new(Program::new(&engine).guarded_by(FAKE), size, None);
        let mut runs: Vec<Run> = questions.chunks(4).map(<[_]>::to_vec).collect();
        if reverse {
            runs.reverse();
        }
        let (answers, result) = ask_for(&pool, runs, recipe);
        assert_eq!(result, Ok(()));
        let answers = answers.into_iter().flatten();
        answers.map(|answer| answer.lines).collect::<Vec<_>>()
    };
    let alone = answers(1, false);
    assert_eq!(alone.len(), questions.len());
    assert!(alone.iter().all(|lines| lines.len() == 3));
    assert_eq!(answers(3, true), alone);
}
