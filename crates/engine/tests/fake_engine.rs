#![allow(clippy::unwrap_used)]
//! Drives the scripted `fake-uci` binary through the real process code path.
use chesson_engine::{Engine, Limit, Score};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[tokio::test]
async fn handshake_search_and_multipv() {
    let mut engine = Engine::spawn(env!("CARGO_BIN_EXE_fake-uci"), std::iter::empty::<&str>())
        .await
        .unwrap();
    assert_eq!(engine.info().name, "FakeFish 1");
    assert_eq!(engine.info().options, ["MultiPV"]);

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
