#![allow(clippy::unwrap_used)]
//! An engine is gone when the app is, however that ends.
use std::{
    io::{BufRead, BufReader, Read},
    net::{TcpListener, TcpStream},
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

// Verifies: NFR-SAFE-01
#[cfg(unix)]
#[tokio::test]
async fn a_guarded_engine_gives_way_to_everything_else() {
    // A higher number means a lower priority. 19 is the lowest there is.
    let own = rustix::process::getpriority_process(None).unwrap();
    let program = Program::new(FAKE).arg("--tell-priority").guarded_by(FAKE);
    let mut engine = Engine::start(&program).await.unwrap();
    let search = engine
        .search(&Question::about(START), Limit::Depth(12), |_| {})
        .await;
    assert!(search.is_err());
    let told = engine.last_words().await;
    assert_eq!(told[0], (own + 10).min(19).to_string());
    if cfg!(target_os = "linux") {
        assert!(["10", "none"].contains(&told[1].as_str()), "{told:?}");
    }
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

        assert_gone(&mut engine);
    }
}

// Verifies: NFR-COMP-01
#[tokio::test]
async fn an_engine_that_ignores_everything_is_gone_after_a_shutdown() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let program = Program::new(FAKE)
        .arg("--deaf")
        .arg(address)
        .guarded_by(FAKE);
    let engine = Engine::start(&program).await.unwrap();
    let (mut connection, _) = listener.accept().unwrap();
    engine.shutdown().await.unwrap();
    assert_gone(&mut connection);
}

/// The connection of the engine ends with its process. Windows calls that a reset.
fn assert_gone(engine: &mut TcpStream) {
    engine
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    match engine.read(&mut [0]) {
        Ok(0) => {}
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
        other => panic!("the engine is still there: {other:?}"),
    }
}
