//! Updates of the app (FR-LIC-05, FR-LIC-06): which one there is, bringing it, making sure that it comes from the makers
//! of the app, and when it may be installed. Installing is up to the shell, because every system does it its own way.
//!
//! An update is downloaded while the app runs, and installed when it starts again (ADR 0036).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod kept;
mod key;
mod offer;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod updates;

pub use kept::Channel;
pub use key::Key;
pub use offer::check;
pub use semver::Version;
pub use updates::{Asked, Package, Stage, State, ThisCopy, UpdateError, Updates};
