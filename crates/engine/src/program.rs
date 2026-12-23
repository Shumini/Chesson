use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
};

use tokio::process::Command;

use crate::guard::GUARD_ARGUMENT;

/// An engine's program, and how to start it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    path: PathBuf,
    args: Vec<OsString>,
    guard: Option<PathBuf>,
}

impl Program {
    /// An engine that is started directly. It has to quit by itself when the app is gone.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            args: Vec::new(),
            guard: None,
        }
    }

    /// Adds an argument for the engine.
    #[must_use]
    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Starts the engine through `guard`, so that it never outlives the app (NFR-COMP-01). The guard is a program that
    /// calls [`crate::guard_if_asked`] first of all: the app itself.
    #[must_use]
    pub fn guarded_by(mut self, guard: impl Into<PathBuf>) -> Self {
        self.guard = Some(guard.into());
        self
    }

    /// Where the engine is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = if let Some(guard) = &self.guard {
            let mut command = Command::new(guard);
            command.arg(GUARD_ARGUMENT).arg(&self.path);
            command
        } else {
            let mut command = Command::new(&self.path);
            // A guard isn't killed: it has to end the engine first, and does so when its input closes.
            command.kill_on_drop(true);
            command
        };
        command
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        without_window(&mut command);
        command
    }
}

/// Windows opens a console for a program like Stockfish, unless told not to.
#[cfg(windows)]
pub(crate) fn without_window(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn without_window(_command: &mut Command) {}
