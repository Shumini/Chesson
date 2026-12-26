//! Runs long work in the background: imports, syncs, reviews and downloads (FR-APP-07).
//!
//! [`Jobs`] keeps the list of jobs and runs them, each kind in a lane of its own. Within a lane, one runs after the
//! other. A job can be paused, resumed, cancelled and retried. Unfinished ones are saved in the library, so they go on
//! after a restart. What the app can do in the background is in [`Work`].

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod current;
mod network;
mod notice;
mod reviews;
mod runner;
mod work;

pub use current::{Schedule, set_sync_every, sync_every};
pub use network::{is_offline, set_offline};
pub use notice::{Notice, set_wants_notices, wants_notices};
pub use reviews::{
    cancel, cancel_deep_review, remove, request_deep_review, request_reviews, resume,
    review_new_games,
};
pub use runner::{Change, Finish, Job, Jobs, Progress, State, Task};
pub use work::{Tools, Work, WorkReport};
