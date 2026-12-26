//! Writes what the app does to files on this computer, so that a problem can be looked into later (NFR-PRIV-04).
//!
//! The files stay small, and tokens and keys are taken out of every line before it is written. Nothing here sends
//! them anywhere. The other crates only use `tracing`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod file;
mod newest;
mod redact;

use std::{io, panic, path::Path, sync::Mutex};

use tracing::{Subscriber, error, level_filters::LevelFilter};
use tracing_subscriber::{
    Layer, filter::Targets, fmt, fmt::time::UtcTime, layer::SubscriberExt, registry,
    util::SubscriberInitExt,
};

pub use newest::{Excerpt, newest};

use file::LogFile;
use redact::Redacted;

/// What the crates of the app call themselves in `tracing` begins with this.
const OURS: &str = "chesson";

/// Writes the app's log to this folder from now on, including the reason when it crashes. Call it once, at the start.
///
/// # Errors
/// Fails if the folder or the file can't be written. The app works without a log.
pub fn start(folder: &Path) -> io::Result<()> {
    to(LogFile::open(folder, file::LIMIT)?)
        .try_init()
        .map_err(io::Error::other)?;
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        error!("crashed: {info}");
        before(info);
    }));
    Ok(())
}

fn to(file: LogFile) -> impl Subscriber + Send + Sync {
    let lines = fmt::layer()
        .with_ansi(false)
        .with_timer(UtcTime::rfc_3339())
        .with_writer(Mutex::new(Redacted(file)));
    let ours = Targets::new()
        .with_target(OURS, LevelFilter::INFO)
        .with_default(LevelFilter::WARN);
    registry().with(lines.with_filter(ours))
}

#[cfg(test)]
mod tests;
