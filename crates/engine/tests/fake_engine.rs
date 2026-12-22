#![allow(clippy::unwrap_used)]
//! Drives the scripted `fake-uci` binary through the real process code path.
use std::time::Duration;

use chesson_engine::{Engine, EngineError, Limit, Program, Question, Score};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uci");

fn start() -> Question {
    Question::about("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
}

async fn fake_engine() -> Engine {
    Engine::start(&Program::new(FAKE)).await.unwrap()
}

#[tokio::test]
async fn handshake_search_and_multipv() {
    let mut engine = fake_engine().await;
    assert_eq!(engine.info().name, "FakeFish 1");
    assert_eq!(engine.info().options, ["MultiPV", "Stall", "IgnoreStop"]);

    engine.set_option("MultiPV", "3").await.unwrap();
    engine.new_game().await.unwrap();

    let mut progress = 0;
    let result = engine
        .search(&start(), Limit::Depth(12), |_| progress += 1)
        .await
        .unwrap();
    assert_eq!(result.best_move.as_deref(), Some("e2e4"));
    assert_eq!(result.lines.len(), 3, "bound lines are not kept as final");
    assert_eq!(result.lines[0].score, Some(Score::Cp(30)));
    assert!(progress >= 4);
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn rejects_injection_and_missing_binary() {
    let mut engine = fake_engine().await;
    assert!(engine.set_option("Hash", "16\nquit").await.is_err());
    let missing = Program::new("/definitely/not/an/engine");
    assert!(matches!(
        Engine::start(&missing).await,
        Err(EngineError::Spawn(_))
    ));
}

#[tokio::test]
async fn an_illegal_position_never_reaches_the_engine() {
    let mut engine = fake_engine().await;
    let mut wrong_move = start();
    wrong_move.moves = vec!["e2e5".to_owned()];
    for question in [
        Question::about("8/8/8/8/8/8/8/8 w - - 0 1\ngo"),
        Question::about("4k3/8/8/8/8/8/8/3KK3 w - - 0 1"),
        Question::about("4k3/8/8/8/8/8/8/4RK2 w - - 0 1"),
        Question::about("P3k3/8/8/8/8/8/8/4K3 w - - 0 1"),
        wrong_move,
    ] {
        let refused = engine.search(&question, Limit::Depth(1), |_| {}).await;
        assert!(
            matches!(refused, Err(EngineError::IllegalPosition(_))),
            "{question:?}"
        );
    }
}

#[tokio::test]
async fn text_that_is_not_utf_8_does_no_harm() {
    let engine = Engine::start(&Program::new(FAKE).arg("--odd-author"))
        .await
        .unwrap();
    assert_eq!(engine.info().author, "J\u{fffd}rg");
}

#[tokio::test]
async fn a_long_silence_is_no_error_while_the_engine_still_answers() {
    let mut engine = fake_engine().await;
    engine.set_silence(Duration::from_millis(50));
    engine.set_option("Stall", "true").await.unwrap();
    let search = tokio::time::timeout(
        Duration::from_millis(400),
        engine.search(&start(), Limit::Depth(60), |_| {}),
    )
    .await;
    assert!(search.is_err(), "the search should still run: {search:?}");
    engine.wait_ready().await.unwrap();
}

#[tokio::test]
async fn an_engine_that_crashes_leaves_its_last_words() {
    let mut engine = Engine::start(&Program::new(FAKE).arg("--crash"))
        .await
        .unwrap();
    let error = engine
        .search(&start(), Limit::Depth(1), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(error, EngineError::Closed), "{error:?}");
    assert_eq!(engine.last_words().await, ["out of ideas"]);
}

#[tokio::test]
async fn timed_out_search_does_not_leak_into_the_next_one() {
    let mut engine = fake_engine().await;
    engine.set_search_grace(Duration::from_millis(200));
    engine.set_option("Stall", "true").await.unwrap();
    let err = engine
        .search(&start(), Limit::MoveTimeMs(1), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("go")), "{err:?}");

    // The stalled search's late `bestmove d2d4` must not answer this search.
    engine.set_option("Stall", "false").await.unwrap();
    let result = engine
        .search(&start(), Limit::Depth(12), |_| {})
        .await
        .unwrap();
    assert_eq!(result.best_move.as_deref(), Some("e2e4"));
    assert_eq!(result.lines.len(), 1);
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn cancelled_search_is_finished_before_the_next_command() {
    let mut engine = fake_engine().await;
    engine.set_option("Stall", "true").await.unwrap();
    let cancelled = tokio::time::timeout(
        Duration::from_millis(100),
        engine.search(&start(), Limit::Depth(30), |_| {}),
    )
    .await;
    assert!(cancelled.is_err(), "the stalled search should still run");

    engine.set_option("Stall", "false").await.unwrap();
    engine.wait_ready().await.unwrap();
    let result = engine
        .search(&start(), Limit::Depth(12), |_| {})
        .await
        .unwrap();
    assert_eq!(result.best_move.as_deref(), Some("e2e4"));
    assert_eq!(result.lines.len(), 1);
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn engine_that_ignores_stop_reports_a_timeout_not_stale_output() {
    let mut engine = fake_engine().await;
    engine.set_search_grace(Duration::from_millis(100));
    engine.set_option("Stall", "true").await.unwrap();
    engine.set_option("IgnoreStop", "true").await.unwrap();
    let err = engine
        .search(&start(), Limit::MoveTimeMs(1), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("go")), "{err:?}");

    let err = engine
        .search(&start(), Limit::Depth(12), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("stop")), "{err:?}");
    engine.shutdown().await.unwrap();
}
