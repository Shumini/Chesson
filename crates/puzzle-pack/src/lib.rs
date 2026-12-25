//! Builds puzzle packs from the [Lichess puzzle database](https://database.lichess.org/#puzzles), which is CC0.
//!
//! [`build`] reads the database, chooses the puzzles, and writes three files: the pack, a manifest with its size and
//! hash, and a report that says how many puzzles each theme has in each rating band. What is in a pack and how its
//! puzzles are chosen: `docs/specs/rated-puzzles.md`.
//!
//! [`publish`] adds a pack to the signed list from which the app downloads.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod build;
mod choose;
mod counts;
mod database;
mod hashed;
mod pack;
mod publish;
mod report;

pub use build::{BuildError, Built, Manifest, Size, Source, build};
pub use publish::{PublishError, publish};
