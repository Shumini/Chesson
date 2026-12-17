#![allow(clippy::unwrap_used)]
//! Drives the scripted `fake-uci` binary through the real process code path.
use std::time::Duration;

use chesson_engine::{Engine, EngineError, Limit, Score};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn fake_engine() -> Engine {
    Engine::spawn(env!("CARGO_BIN_EXE_fake-uci"), std::iter::empty::<&str>())
        .await
        .unwrap()
}

#[tokio::test]
async fn handshake_search_and_multipv() {
    let mut engine = Engine::spawn(env!("CARGO_BIN_EXE_fake-uci"), std::iter::empty::<&str>())
        .await
        .unwrap();
    assert_eq!(engine.info().name, "FakeFish 1");
    assert_eq!(engine.info().options, ["MultiPV", "Stall", "IgnoreStop"]);

    engine.set_option("MultiPV", "3").await.unwrap();
    engine.new_game().await.unwrap();

    let mut progress = 0;
    let result = engine
        .search(START, Limit::Depth(12), |_| progress += 1)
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
    let mut engine = Engine::spawn(env!("CARGO_BIN_EXE_fake-uci"), std::iter::empty::<&str>())
        .await
        .unwrap();
    assert!(engine.set_option("Hash", "16\nquit").await.is_err());
    assert!(
        engine
            .search("8/8/8/8/8/8/8/8 w - - 0 1\ngo", Limit::Depth(1), |_| {})
            .await
            .is_err()
    );
    assert!(
        Engine::spawn("/definitely/not/an/engine", std::iter::empty::<&str>())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn timed_out_search_does_not_leak_into_the_next_one() {
    let mut engine = fake_engine().await;
    engine.set_search_grace(Duration::from_millis(200));
    engine.set_option("Stall", "true").await.unwrap();
    let err = engine
        .search(START, Limit::MoveTimeMs(1), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("go")), "{err:?}");

    // The stalled search's late `bestmove d2d4` must not answer this search.
    engine.set_option("Stall", "false").await.unwrap();
    let result = engine
        .search(START, Limit::Depth(12), |_| {})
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
        engine.search(START, Limit::Depth(30), |_| {}),
    )
    .await;
    assert!(cancelled.is_err(), "the stalled search should still run");

    engine.set_option("Stall", "false").await.unwrap();
    engine.wait_ready().await.unwrap();
    let result = engine
        .search(START, Limit::Depth(12), |_| {})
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
        .search(START, Limit::MoveTimeMs(1), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("go")), "{err:?}");

    let err = engine
        .search(START, Limit::Depth(12), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, EngineError::Timeout("stop")), "{err:?}");
    engine.shutdown().await.unwrap();
}
