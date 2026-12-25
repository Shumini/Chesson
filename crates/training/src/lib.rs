//! Training logic: what to practise, and how strong the player is at it.
//!
//! So far it holds the [puzzle rating](rating) and [solving a puzzle](solving). This crate is pure: no I/O, no clock, no
//! global state.

// A pure crate prints nothing: it returns what it has to say. The crate-rules check also bans
// the console handles in `std::io` (docs/specs/crate-rules.md).
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod rating;
pub mod solving;
