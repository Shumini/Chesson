//! Signs the packages of a release, and writes the file that an update channel offers them with (FR-LIC-05,
//! NFR-SEC-04, ADR 0036).
//!
//! Whatever it writes, it checks with the code of the app, so that no release is made that installed copies refuse.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod packages;
mod signer;
mod updates;

pub use packages::{Package, packages};
pub use signer::Signer;
pub use updates::{FILE, ReleaseError, check, public_key, write};
