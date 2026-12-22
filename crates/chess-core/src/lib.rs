//! Chess rules, notation and PGN handling for Chesson.
//!
//! This crate is pure: no I/O, no threads, no global state. Everything the
//! rest of the app knows about chess positions goes through here, so it is
//! the one place to fuzz and property-test.

// A pure crate prints nothing: it returns what it has to say. The crate-rules check also bans
// the console handles in `std::io` (docs/specs/crate-rules.md).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod error;
mod perft;
mod pgn;
mod pgn_lexer;
mod pgn_stream;
mod position;
mod speed;
mod time_spent;

pub use error::CoreError;
pub use perft::perft;
pub use pgn::{ParsedGame, Ply};
pub use pgn_stream::{PgnGames, RawGame};
pub use position::{
    GameStatus, LegalMove, PlayedMove, STARTING_FEN, Variant, legal_moves, play, position_key,
};

/// Re-export of the underlying rules engine for crates that need full access.
pub use shakmaty;
pub use speed::Speed;
pub use time_spent::time_spent;
