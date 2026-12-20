//! Talks to UCI chess engines such as Stockfish.
//!
//! [`uci`] is a pure parser for the protocol's text lines. [`Engine`] owns one
//! engine process, performs the handshake, and runs searches with timeouts.
//! Engines run as separate processes so a crash never takes the app down.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod engine;
pub mod uci;

pub use engine::{Engine, EngineError, EngineInfo, Limit, SearchResult};
pub use uci::{Bound, Info, Score};
