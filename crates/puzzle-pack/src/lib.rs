//! Builds puzzle packs from the [Lichess puzzle database](https://database.lichess.org/#puzzles), which is CC0.
//!
//! [`build`] reads the database, chooses the puzzles, and writes three files: the pack, a manifest with its size and
//! hash, and a report that says how many puzzles each theme has in each rating band. What is in a pack and how its
//! puzzles are chosen: `docs/specs/rated-puzzles.md`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod build;
mod choose;
mod counts;
mod database;
mod hashed;
mod pack;
mod report;

pub use build::{BuildError, Built, Manifest, Size, Source, build};
pub use pack::{APPLICATION_ID, FORMAT};
