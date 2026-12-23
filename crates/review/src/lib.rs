//! Reviews games (FR-REV-01): asks the engines about every position, has the moves judged, and keeps the result.
//!
//! A [`Sheet`] is one game with what is known about it so far. A [`Reviewer`] fills it in. [`review_newest`] does that
//! for the newest games of the library, one after another,
//! and a [`Session`] for the game that the player has open.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod annotate;
mod newest;
mod session;
mod sheet;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

use std::{
    fmt::{self, Debug, Formatter},
    sync::Arc,
};

use chesson_core::CoreError;
use chesson_engine::{Failure, PoolError, Recipe, Searcher, Urgency};
use chesson_store::StoreError;
use thiserror::Error;

pub use annotate::annotate;
pub use newest::{NewestReport, automatic_reviews, review_newest, set_automatic_reviews};
pub use session::{Opened, Session, Status};
pub use sheet::Sheet;

/// How each position of a quick review is searched. `docs/spec/scoring.md` says how the number of nodes was found. The
/// same on every computer, so that a game has the same review everywhere.
pub const QUICK: Recipe = Recipe {
    nodes: 200_000,
    lines: 3,
    hash_mb: 16,
};

/// Why a game has no review, or only a part of one.
#[derive(Debug, Error)]
pub enum ReviewError {
    /// Nobody wants it any more.
    #[error("the review was cancelled")]
    Cancelled,
    /// The engine's program is missing or can't be started.
    #[error("the engine could not be started")]
    NoEngine,
    /// The engine failed twice at the same position.
    #[error("the engine stopped twice at the same position")]
    EngineStopped {
        /// The last lines it wrote to its error output.
        last_words: Vec<String>,
    },
    /// The game can't be read.
    #[error("the game can't be reviewed: {0}")]
    Game(#[from] CoreError),
    /// The library can't be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<PoolError> for ReviewError {
    fn from(error: PoolError) -> Self {
        match error {
            PoolError::Cancelled => Self::Cancelled,
            PoolError::Failed {
                failure: Failure::NotStarted,
                ..
            } => Self::NoEngine,
            PoolError::Failed { last_words, .. } => Self::EngineStopped { last_words },
        }
    }
}

/// Fills in sheets. Clones share the same engines.
#[derive(Clone)]
pub struct Reviewer {
    searcher: Arc<dyn Searcher>,
    recipe: Recipe,
}

impl Debug for Reviewer {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reviewer")
            .field("recipe", &self.recipe)
            .finish_non_exhaustive()
    }
}

impl Reviewer {
    /// Makes quick reviews with these engines.
    pub fn new(searcher: impl Searcher + 'static) -> Self {
        Self {
            searcher: Arc::new(searcher),
            recipe: QUICK,
        }
    }

    /// Searches each position in another way.
    #[must_use]
    pub fn with(mut self, recipe: Recipe) -> Self {
        self.recipe = recipe;
        self
    }

    /// While this is on, the reviews in the background take up only one core, because the live analysis needs the rest.
    pub fn hold_back(&self, is_held_back: bool) {
        self.searcher.hold_back(is_held_back);
    }

    /// Finds out what the sheet doesn't know yet. Calls `on_progress` after each position, and `is_cancelled` at least
    /// ten times a second. What was found stays in the sheet whatever happens, so another call goes on from there.
    ///
    /// # Errors
    /// Fails if it is cancelled or the engine fails.
    pub fn fill(
        &self,
        sheet: &mut Sheet,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_progress: &mut dyn FnMut(&Sheet),
    ) -> Result<(), ReviewError> {
        sheet.use_recipe(self.recipe);
        let questions = sheet.questions();
        let result = self.searcher.search(
            questions,
            self.recipe,
            urgency,
            is_cancelled,
            &mut |ply, answer| {
                sheet.fill(ply, answer);
                on_progress(sheet);
            },
        );
        result?;
        if sheet.done() < sheet.positions() {
            // An engine whose lines can't be played is no use.
            return Err(ReviewError::EngineStopped {
                last_words: Vec::new(),
            });
        }
        Ok(())
    }
}
