//! Puzzle packs in the app: [which there are](Offer), downloading, checking and installing them ([`Packs`]), and
//! [choosing a puzzle](Pack::choose).
//!
//! A pack is an SQLite file of its own beside the player's library. What is in it: [`mod@format`] and
//! `docs/specs/rated-puzzles.md`. Where packs come from and why they can be trusted: ADR 0030.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod catalogue;
mod choose;
pub mod format;
mod install;
mod packs;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use catalogue::{
    CATALOGUE, CatalogueError, Offer, PublicKey, SigningKey, read, read_all, sign,
};
pub use choose::{Pack, Puzzle, Wish};
pub use format::{PackName, Version};
pub use install::Download;
pub use packs::{Installed, PackError, Packs};
