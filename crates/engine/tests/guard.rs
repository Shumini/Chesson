#![allow(clippy::unwrap_used)]
//! An engine is gone when the app is, however that ends.
use std::{
    io::{BufRead, BufReader, Read},
    net::TcpListener,
    process::{Command, Stdio},
    time::Duration,
};

use chesson_engine::{Engine, Limit, Program, Question};

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uci");
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[tokio::test]
async fn a_guarded_engine_works_like_any_other() {
    let program = Program::new(FAKE).guarded_by(FAKE);
    let mut engine = Engine::start(&program).await.unwrap();
    let result = engine
        .search(&Question::about(START), Limit::Depth(12), |_| {})
        .await
        .unwrap();
    assert_eq!(result.best_move.as_deref(), Some("e2e4"));
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_guard_passes_on_a_crash_and_a_missing_program() {
    let program = Program::new(FAKE).arg("--crash").guarded_by(FAKE);
    let mut engine = Engine::start(&program).await.unwrap();
    let search = engine
        .search(&Question::about(START), Limit::Depth(12), |_| {})
        .await;
    assert!(search.is_err());
    assert_eq!(engine.last_words().await, ["out of ideas"]);

    let missing = Program::new("/definitely/not/an/engine").guarded_by(FAKE);
    assert!(Engine::start(&missing).await.is_err());
}

// Verifies: NFR-COMP-01
#[test]
fn an_engine_that_ignores_everything_is_gone_when_the_app_is_killed() {
    for _ in 0..5 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let mut app = Command::new(FAKE)
            .args(["--app", FAKE, &address])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut started = String::new();
        BufReader::new(app.stdout.take().unwrap())
            .read_line(&mut started)
            .unwrap();
        assert_eq!(started.trim(), "started");
        let (mut engine, _) = listener.accept().unwrap();

        app.kill().unwrap();
        app.wait().unwrap();

        // The connection of the engine ends with its process. Windows calls that a reset.
        engine
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        match engine.read(&mut [0]) {
            Ok(0) => {}
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
            other => panic!("the engine is still there: {other:?}"),
        }
    }
}
