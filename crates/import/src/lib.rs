//! Imports PGN files, folders and pasted text into the library.
//!
//! Games are read, checked and stored in chunks, so memory use doesn't grow with the size of a file. The calls here
//! block until they are done, report their progress on the way and can be cancelled from another thread.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod find;
mod path;
mod pipeline;
mod regulars;
mod session;
mod source;

use std::{
    ops::AddAssign,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use chesson_store::StoreError;
use serde::{Deserialize, Serialize};

pub use find::{Found, find_pgn_files};
pub use pipeline::{count_games, import, import_games};
pub use session::{Offer, Session, State};

/// Something to read games from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// A PGN file, whatever its name ends in.
    File(#[serde(with = "path")] PathBuf),
    /// PGN text, such as from the clipboard.
    Text(String),
}

/// Tells a running import to stop. Clones share the same signal.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// Asks the import to stop. It finishes the chunk it is storing, which takes well under a second.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`cancel`](Self::cancel) was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// How far an import has come.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    /// Games read so far, whatever became of them.
    pub read: u64,
    /// New games in the library.
    pub stored: u64,
    /// Unfinished games in the library that got new moves or a result.
    pub continued: u64,
    /// Games the library already had, and those fetched from a site that the player had deleted from it.
    pub already_present: u64,
    /// Games of a chess variant, which are skipped.
    pub variants: u64,
    /// Games that could not be read.
    pub broken: u64,
}

impl AddAssign for Totals {
    fn add_assign(&mut self, more: Self) {
        self.read += more.read;
        self.stored += more.stored;
        self.continued += more.continued;
        self.already_present += more.already_present;
        self.variants += more.variants;
        self.broken += more.broken;
    }
}

/// A game that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokenGame {
    /// Position of its source in the list that was imported, from 0.
    pub source: usize,
    /// Position of the game in its source, from 1.
    pub number: u64,
    /// The line the game starts on, from 1.
    pub line: u64,
    /// What is wrong with it.
    pub reason: String,
}

/// A file or folder that could not be read, or not to its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unreadable {
    /// The file or folder.
    #[serde(with = "path")]
    pub path: PathBuf,
    /// What the system says.
    pub reason: String,
}

/// What there is to import, before the games are checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Count {
    /// How many games there are.
    pub games: u64,
    /// The players who may be the one who imports, the most frequent first.
    pub regulars: Vec<Regular>,
    /// Files that could not be read, or not to their end.
    pub unreadable: Vec<Unreadable>,
}

/// A player in so many of the games that they may all be this player's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regular {
    /// The name as it is first written.
    pub name: String,
    /// How many of the games they played.
    pub games: u64,
}

/// How an import ended. The games counted in its [`Report`] are in the library in every case.
#[derive(Debug)]
pub enum End {
    /// Every source was read.
    Finished,
    /// It was cancelled. It can go on with the same report.
    Cancelled,
    /// The library could not take more games, for example because the disk is full.
    Failed(StoreError),
}

/// What an import did so far. An import that was interrupted goes on from here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// How many games there were, and what became of them.
    pub totals: Totals,
    /// The first [`MAX_LISTED`] games that could not be read, in order. [`Totals::broken`] counts them all.
    pub broken: Vec<BrokenGame>,
    /// Files that could not be read. The games before the problem are imported.
    pub unreadable: Vec<Unreadable>,
    /// Where to go on.
    pub next: Position,
}

/// The next game to import.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Position of its source in the list, from 0.
    source: usize,
    /// How many games come before it in its source.
    games: u64,
    /// What the file was like. A file that has changed is read from its start.
    version: Option<Version>,
    /// What the report had when its source was begun, to go back to then.
    totals_before: Totals,
    broken_before: usize,
}

/// Tells one version of a file from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Version {
    bytes: u64,
    /// In nanoseconds of Unix time.
    changed: Option<i64>,
}

/// How many broken games a report lists, so that a file that isn't PGN at all doesn't fill the memory.
pub const MAX_LISTED: usize = 10_000;
