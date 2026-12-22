//! Chess rules, notation and PGN handling for Chesson.
//!
//! This crate is pure: no I/O, no threads, no global state. Everything the
//! rest of the app knows about chess positions goes through here, so it is
//! the one place to fuzz and property-test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod error;
mod perft;
mod pgn;
mod position;

pub use error::CoreError;
pub use perft::perft;
pub use pgn::{ParsedGame, Ply, parse_pgn};
pub use position::{
    GameStatus, LegalMove, PlayedMove, STARTING_FEN, Variant, legal_moves, play, position_key,
};

/// Re-export of the underlying rules engine for crates that need full access.
pub use shakmaty;
