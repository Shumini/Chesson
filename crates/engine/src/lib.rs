//! Talks to UCI chess engines such as Stockfish.
//!
//! [`uci`] is a pure parser for the protocol's text lines. [`Engine`] owns one
//! engine process, performs the handshake, and runs searches with timeouts.
//! [`Live`] keeps one engine thinking about whatever is on the board.
//! [`Pool`] searches many positions side by side, each the same way on every computer.
//! Engines run as separate processes so a crash never takes the app down, and
//! behind a guard ([`guard_if_asked`]) so that none is left when the app is gone.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod budget;
mod engine;
mod guard;
mod heat;
mod live;
mod pool;
mod priority;
mod program;
mod stderr;
pub mod uci;

pub use budget::Machine;
pub use engine::{Engine, EngineError, EngineInfo, Limit, Question, SearchResult};
pub use guard::guard_if_asked;
pub use heat::Heat;
pub use live::{Failure, Line, Live, News, Order, Settings, State};
pub use pool::{Answer, Pool, PoolError, Recipe, Run, Searcher, Spent, Urgency};
pub use program::Program;
pub use uci::{Bound, Info, Score};
