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
mod exchange;
mod line;
mod openings;
mod perft;
mod pgn;
mod pgn_lexer;
mod pgn_stream;
mod phase;
mod position;
mod setup;
mod speed;
mod study;
mod suggest;
mod tactics;
mod time_spent;
mod tree;

pub use error::CoreError;
pub use exchange::{Exchange, exchange, material_won, material_won_in_the_end, value};
pub use line::{Standing, passed, san_line, standing};
pub use openings::{Opening, Theory, longest_opening, theory};
pub use perft::perft;
pub use pgn::{ParsedGame, Ply};
pub use pgn_stream::{PgnGames, RawGame};
pub use phase::{Phases, phases};
pub use position::{
    GameStatus, LegalMove, PlayedMove, STARTING_FEN, Variant, legal_moves, play, position_key,
};

pub use setup::{Castling, Draft, DraftCheck, PositionProblem, check_draft, position_problems};
/// Re-export of the underlying rules engine for crates that need full access.
pub use shakmaty;
pub use speed::{Pace, Speed};
pub use study::Study;
pub use suggest::suggest_moves;
pub use tactics::{
    Followed, Motif, Placed, Tactic, Taken, follow, material, moved, tactics, threatens_mate,
    until_a_gift,
};
pub use time_spent::time_spent;
pub use tree::{GameTree, Loaded, MoveId, TreeMove};
