//! Lets engines give way to everything else that runs on the computer (NFR-SAFE-01, ADR 0029).

/// How far engines stand back, from 0 to 19. With 10, an engine gets about a tenth of a core that something else needs,
/// and all of one that nothing else needs.
#[cfg(unix)]
const NICENESS: i32 = 10;

/// Lowers the priority of this process and of those that it starts from now on. Call it before there are other threads:
/// on Linux it counts for the thread that calls it. On Windows, [`crate::program::in_background`] does the same.
///
/// A system that refuses leaves the engine as fast as before.
#[cfg(unix)]
pub(crate) fn give_way() {
    let _ = rustix::process::nice(NICENESS);
}

#[cfg(not(unix))]
pub(crate) fn give_way() {}

/// Linux shares the processor between sessions first, and looks at the priority of a process only within its own. So
/// this moves the process, and those that it starts from now on, to a session of their own, whose priority
/// [`lower_session`] then lowers.
#[cfg(target_os = "linux")]
pub(crate) fn leave_session() {
    let _ = rustix::process::setsid();
}

/// Lowers the priority of the session, see [`leave_session`]. The system takes one such change in a tenth of a second,
/// from all programs together, so with several engines it takes a few tries.
#[cfg(target_os = "linux")]
pub(crate) async fn lower_session() {
    use std::{fs, io::ErrorKind, time::Duration};

    const TRIES: u32 = 50;
    for _ in 0..TRIES {
        // Without this file, sessions don't count on this system.
        match fs::write("/proc/self/autogroup", NICENESS.to_string()) {
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                tokio::time::sleep(Duration::from_millis(110)).await;
            }
            _ => return,
        }
    }
}
