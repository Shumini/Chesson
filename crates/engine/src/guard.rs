//! The guard between the app and an engine (NFR-COMP-01, ADR 0021).

use std::{ffi::OsString, process::ExitCode, time::Duration};

use tokio::{io, process::Command, time::timeout};

use crate::{priority, program::in_background};

/// The first argument of a process that is to be a guard.
pub(crate) const GUARD_ARGUMENT: &str = "--guard-engine";

/// How long the engine has to quit once its input has ended.
const LAST_CHANCE: Duration = Duration::from_secs(1);

/// Runs this process as the guard of an engine if it was started as one, and returns its exit code. The app calls this
/// first of all, and does nothing else when it gets a code.
///
/// A guard passes its input on to the engine. The input ends when the app closes it, and also when the app is gone for
/// whatever reason, because the system closes it then. The engine gets a second to quit and is then killed. The engine
/// writes straight to the app.
///
/// The guard also lowers the priority of the engine, by lowering its own before it starts it (NFR-SAFE-01).
#[must_use]
pub fn guard_if_asked() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    (args.next()? == GUARD_ARGUMENT).then(|| guard(args.next(), args))
}

fn guard(engine: Option<OsString>, args: impl Iterator<Item = OsString>) -> ExitCode {
    priority::give_way();
    #[cfg(target_os = "linux")]
    priority::leave_session();
    let ended = engine
        .ok_or_else(|| io::Error::other("no engine was named"))
        .and_then(|engine| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(guard_process(engine, args))
        });
    match ended {
        Ok(code) => code,
        Err(error) => {
            // The app reads this as the engine's last words.
            eprintln!("could not run the engine: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn guard_process(
    engine: OsString,
    args: impl Iterator<Item = OsString>,
) -> io::Result<ExitCode> {
    let mut command = Command::new(engine);
    command
        .args(args)
        .stdin(std::process::Stdio::piped())
        .kill_on_drop(true);
    in_background(&mut command);
    let mut child = command.spawn()?;
    #[cfg(target_os = "linux")]
    tokio::spawn(priority::lower_session());
    let mut to_engine = child.stdin.take();
    let mut input = io::stdin();
    let status = tokio::select! {
        status = child.wait() => status?,
        // A failed write means that the engine has closed its input, so it is about to end as well.
        _ = pass_on(&mut input, to_engine.as_mut()) => {
            drop(to_engine.take());
            if let Ok(status) = timeout(LAST_CHANCE, child.wait()).await {
                status?
            } else {
                child.kill().await?;
                child.wait().await?
            }
        }
    };
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    // Leaves without waiting for the thread that reads this process's input: it may never get any more.
    std::process::exit(i32::from(code.unwrap_or(1)));
}

async fn pass_on(
    input: &mut io::Stdin,
    to_engine: Option<&mut tokio::process::ChildStdin>,
) -> io::Result<()> {
    if let Some(to_engine) = to_engine {
        io::copy(input, to_engine).await?;
    }
    Ok(())
}
