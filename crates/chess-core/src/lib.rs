//! Chess rules, notation and PGN handling for Chesson.
//!
//! This crate is pure: no I/O, no threads, no global state. Everything the
//! rest of the app knows about chess positions goes through here, so it is
//! the one place to fuzz and property-test.

// Perft check of move generation in CI: https://github.com/Shumini/Chesson/issues/18

// A pure crate prints nothing: it returns what it has to say. The crate-rules check also bans
// the console handles in `std::io` (docs/specs/crate-rules.md).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod error;
mod pgn;
mod position;

pub use error::CoreError;
pub use pgn::{ParsedGame, Ply, parse_pgn};
pub use position::{
    GameStatus, LegalMove, PlayedMove, STARTING_FEN, legal_moves, play, position_key,
};

/// Re-export of the underlying rules engine for crates that need full access.
pub use shakmaty;
