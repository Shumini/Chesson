//! What is kept about updates between two starts of the app.
//!
//! It has a file of its own and isn't in the library: it belongs to this copy of the app, it must be known before
//! anything opens the library, and going back to a backup must not change it.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::Path,
};

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tracing::warn;

/// Which updates the player gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    /// Versions that others have tried for a while.
    Stable,
    /// Every version as soon as it is there.
    Beta,
}

/// An update that waits to be installed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ready {
    pub(crate) version: Version,
    pub(crate) signature: String,
    pub(crate) manifest: Value,
    /// Whether the player pressed the button that installs it.
    pub(crate) is_asked: bool,
    /// Whether it was tried. If this version still runs then, it didn't work.
    pub(crate) is_tried: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Kept {
    pub(crate) automatic: bool,
    /// `None` until the player chooses one.
    pub(crate) channel: Option<Channel>,
    /// When the channel was asked last, in milliseconds of Unix time.
    pub(crate) looked_at: Option<i64>,
    pub(crate) ready: Option<Ready>,
    /// The version that couldn't be installed last.
    pub(crate) failed: Option<Version>,
    /// The version that used the library last.
    pub(crate) used: Option<Version>,
    /// The version whose news the player has seen.
    pub(crate) seen: Option<Version>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            automatic: true,
            channel: None,
            looked_at: None,
            ready: None,
            failed: None,
            used: None,
            seen: None,
        }
    }
}

impl Kept {
    /// What is in the file. The default if there is none.
    pub(crate) fn read(file: &Path) -> Self {
        let read = match fs::read(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            read => read.and_then(|bytes| Ok(serde_json::from_slice(&bytes)?)),
        };
        read.unwrap_or_else(|e| {
            warn!("what is kept about updates can't be read: {e}");
            // The player may have turned them off.
            Self {
                automatic: false,
                ..Self::default()
            }
        })
    }

    pub(crate) fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let unfinished = file.with_extension("new");
        let mut out = File::create(&unfinished)?;
        out.write_all(&serde_json::to_vec(self)?)?;
        out.sync_all()?;
        fs::rename(unfinished, file)
    }
}
