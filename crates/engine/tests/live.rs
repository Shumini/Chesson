#![allow(clippy::unwrap_used)]
//! Live analysis, with the scripted engine and, where `CHESSON_ENGINE` names one, with a real Stockfish.
use std::{
    sync::{
        PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use chesson_core::GameStatus;
use chesson_engine::{Failure, Heat, Live, News, Order, Program, Question, Score, Settings, State};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uci");
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const SETTINGS: Settings = Settings {
    threads: 2,
    hash_mb: 64,
};

/// The tests of this file run side by side, and Stockfish takes every core it gets. A test that measures time waits until
/// it has the computer to itself.
static COMPUTER: RwLock<()> = RwLock::new(());

fn shared() -> RwLockReadGuard<'static, ()> {
    COMPUTER.read().unwrap_or_else(PoisonError::into_inner)
}

fn alone() -> RwLockWriteGuard<'static, ()> {
    COMPUTER.write().unwrap_or_else(PoisonError::into_inner)
}

fn live(program: Program) -> (Live, Receiver<News>) {
    live_with(program, None)
}

fn live_with(program: Program, heat: Option<Heat>) -> (Live, Receiver<News>) {
    let (tell, news) = channel();
    let live = Live::new(program, SETTINGS, heat, move |news| {
        let _ = tell.send(news);
    })
    .unwrap();
    (live, news)
}

fn order(id: u32, moves: &[&str], lines: u32) -> Order {
    Order {
        id,
        question: Question {
            start_fen: START.to_owned(),
            moves: moves.iter().map(|&mv| mv.to_owned()).collect(),
        },
        lines,
        time: None,
    }
}

/// The first news that fits. Fails after 20 seconds.
fn until(news: &Receiver<News>, fits: impl Fn(&News) -> bool) -> News {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let news = news.recv_timeout(left).unwrap();
        if fits(&news) {
            return news;
        }
    }
}

// Verifies: FR-ANA-01
#[test]
fn analyses_the_newest_position_with_the_lines_asked_for() {
    let _computer = shared();
    let (live, news) = live(Program::new(FAKE).arg("--think"));
    live.analyse(order(1, &[], 3));
    let first = until(&news, |news| !news.lines.is_empty());
    assert_eq!((first.id, first.lines.len()), (1, 3));
    assert_eq!(first.engine.as_deref(), Some("FakeFish 1"));
    assert_eq!(first.lines[0].score, Score::Cp(30));
    assert_eq!(first.depth, 12);

    live.analyse(order(2, &["e2e4"], 1));
    let second = until(&news, |news| news.id == 2 && !news.lines.is_empty());
    assert_eq!(second.lines.len(), 1);
    assert!(!second.is_white_to_move);

    live.stop();
    let stopped = until(&news, |news| news.state == State::Stopped);
    assert_eq!(stopped.lines, second.lines, "what was found stays");
    // Nothing more comes once it has stopped.
    assert!(news.recv_timeout(Duration::from_millis(300)).is_err());
}

// Verifies: FR-ANA-01
#[test]
fn the_engine_rests_when_it_is_told_to_and_when_there_is_nothing_to_search() {
    let _computer = shared();
    let folder = tempfile::tempdir().unwrap();
    let diary = folder.path().join("diary");
    let (live, news) = live(Program::new(FAKE).arg("--think-aloud").arg(&diary));
    live.analyse(order(1, &[], 1));
    until(&news, |news| !news.lines.is_empty());
    live.stop();
    until(&news, |news| news.state == State::Stopped);
    let read = || std::fs::read_to_string(&diary).unwrap();
    assert_eq!(read(), "go infinite\nstop\n");

    live.analyse(order(2, &["e2e4"], 1));
    until(&news, |news| news.id == 2 && !news.lines.is_empty());
    live.analyse(order(3, &["f2f3", "e7e5", "g2g4", "d8h4"], 1));
    until(&news, |news| matches!(news.state, State::GameOver(_)));
    let end = Instant::now() + Duration::from_secs(10);
    while read() != "go infinite\nstop\ngo infinite\nstop\n" {
        assert!(Instant::now() < end, "{}", read());
        std::thread::sleep(Duration::from_millis(20));
    }
}

// Verifies: NFR-SAFE-01
#[test]
fn a_computer_that_gets_hot_gives_half_of_the_threads() {
    let _computer = shared();
    let folder = tempfile::tempdir().unwrap();
    let diary = folder.path().join("diary");
    let program = Program::new(FAKE).arg("--tell-threads").arg(&diary);
    let heat = Heat::told_by(|| true).unwrap();
    // The first search begins before the system has answered, and then begins again.
    let (live, news) = live_with(program, Some(heat));
    live.analyse(order(1, &[], 1));
    let end = Instant::now() + Duration::from_secs(10);
    while std::fs::read_to_string(&diary).unwrap_or_default() != "2\n1\n" {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
    live.analyse(order(2, &["e2e4"], 1));
    let next = until(&news, |news| news.id == 2 && !news.lines.is_empty());
    assert_eq!(next.state, State::Thinking);
    assert_eq!(std::fs::read_to_string(&diary).unwrap(), "2\n1\n");
}

// Verifies: FR-APP-09, FR-ANA-01
#[test]
fn a_search_ends_when_its_time_is_up_and_keeps_what_it_found() {
    let _computer = shared();
    let folder = tempfile::tempdir().unwrap();
    let diary = folder.path().join("diary");
    let (live, news) = live(Program::new(FAKE).arg("--think-aloud").arg(&diary));
    let time = Duration::from_millis(400);
    let begin = Instant::now();
    live.analyse(Order {
        time: Some(time),
        ..order(1, &[], 1)
    });
    let end = until(&news, |news| news.state == State::TimeUp);
    assert!(begin.elapsed() >= time);
    assert_eq!((end.id, end.lines.len()), (1, 1));
    assert_eq!(
        std::fs::read_to_string(&diary).unwrap(),
        "go infinite\nstop\n",
        "the engine rests"
    );

    // Asked again, it goes on, and a new wish comes before the end of the time.
    live.analyse(Order {
        time: Some(Duration::from_secs(60)),
        ..order(2, &[], 1)
    });
    until(&news, |news| news.id == 2 && !news.lines.is_empty());
    live.stop();
    until(&news, |news| news.state == State::Stopped);
}

#[test]
fn a_position_where_the_game_is_over_is_not_searched() {
    let _computer = shared();
    let (live, news) = live(Program::new("/no/engine/is/needed"));
    live.analyse(order(1, &["f2f3", "e7e5", "g2g4", "d8h4"], 3));
    let over = until(&news, |_| true);
    assert_eq!(over.state, State::GameOver(GameStatus::Checkmate));

    live.analyse(order(2, &["e2e5"], 3));
    let refused = until(&news, |_| true);
    assert!(matches!(
        refused.state,
        State::Failed {
            failure: Failure::Illegal,
            ..
        }
    ));
}

// Verifies: NFR-REL-02
#[test]
fn a_crash_is_tried_once_more_and_then_told_with_the_engines_last_words() {
    let _computer = shared();
    let folder = tempfile::tempdir().unwrap();
    let marker = folder.path().join("crashed");
    let (once, news) = live(Program::new(FAKE).arg("--crash-once").arg(&marker));
    once.analyse(order(1, &[], 1));
    until(&news, |news| news.state == State::Finished);
    assert!(marker.exists());

    let (always, news) = live(Program::new(FAKE).arg("--crash"));
    always.analyse(order(1, &[], 1));
    let failed = until(&news, |news| matches!(news.state, State::Failed { .. }));
    assert_eq!(
        failed.state,
        State::Failed {
            failure: Failure::Crashed,
            last_words: vec!["out of ideas".to_owned()],
        }
    );
}

#[test]
fn a_missing_engine_is_told_at_once() {
    let _computer = shared();
    let (live, news) = live(Program::new("/definitely/not/an/engine"));
    live.analyse(order(1, &[], 1));
    until(&news, |news| {
        matches!(
            news.state,
            State::Failed {
                failure: Failure::NotStarted,
                ..
            }
        )
    });
}

// Verifies: FR-ANA-01, NFR-PERF-10
#[test]
fn a_new_position_and_a_stop_take_effect_at_once() {
    let _computer = alone();
    let (live, news) = live(Program::new(FAKE).arg("--think"));
    live.analyse(order(0, &[], 3));
    until(&news, |news| !news.lines.is_empty());
    measure(&live, &news, Duration::from_millis(100));
}

/// The real engine. CI sets `CHESSON_ENGINE` on every system; `pnpm engine:fetch` says where it is.
// Verifies: FR-ANA-01, NFR-PERF-10, NFR-COMP-03
#[test]
fn stockfish_does_all_of_it_too() {
    let Some(engine) = std::env::var_os("CHESSON_ENGINE") else {
        return;
    };
    let _computer = alone();
    let (live, news) = live(Program::new(engine).guarded_by(FAKE));
    live.analyse(order(0, &[], 3));
    let deep = until(&news, |news| news.depth >= 12);
    assert_eq!(deep.lines.len(), 3);
    assert!(deep.engine.unwrap().starts_with("Stockfish 19"));
    assert!(deep.nodes_per_second > 0);
    let Score::Cp(cp) = deep.lines[0].score else {
        panic!("no mate from the start: {:?}", deep.lines[0]);
    };
    assert!((-50..150).contains(&cp), "{cp}");
    measure(&live, &news, Duration::from_millis(100));

    // One legal move gives one line, however many are asked for.
    live.analyse(Order {
        id: 99,
        question: Question::about("7k/8/8/8/8/8/6q1/7K w - - 0 1"),
        lines: 3,
        time: None,
    });
    let forced = until(&news, |news| news.id == 99 && !news.lines.is_empty());
    assert_eq!(forced.lines.len(), 1);
}

/// Every answer in time, over several positions. Half the time limit is left for the way to the screen.
fn measure(live: &Live, news: &Receiver<News>, limit: Duration) {
    let moves = ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"];
    let mut id = 0;
    for count in 1..=moves.len() {
        in_time(limit, || {
            id += 1;
            let asked = Instant::now();
            live.analyse(order(id, &moves[..count], 3));
            until(news, |news| news.id == id && news.state == State::Thinking);
            let took = asked.elapsed();
            until(news, |news| news.id == id && !news.lines.is_empty());
            took
        });
    }
    in_time(Duration::from_millis(200), || {
        id += 1;
        live.analyse(order(id, &[], 3));
        until(news, |news| news.id == id && !news.lines.is_empty());
        let asked = Instant::now();
        live.stop();
        until(news, |news| news.state == State::Stopped);
        asked.elapsed()
    });
}

/// Fails if this takes too long three times in a row. The machines that run the tests stand still for a moment now and
/// then, which makes one answer late. An engine that is slow is late every time.
fn in_time(limit: Duration, mut measure: impl FnMut() -> Duration) {
    let mut late = Vec::new();
    while late.len() < 3 {
        let took = measure();
        if took < limit {
            return;
        }
        late.push(took);
    }
    panic!("took {late:?}, where {limit:?} is the limit");
}
