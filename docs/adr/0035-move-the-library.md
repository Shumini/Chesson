# ADR 0035: A moved library is copied first, and its place is noted in the app's folder

Date: 2026-12-26. Status: accepted.

## Context

The player can keep the library in another folder, for example on a bigger drive (FR-DAT-09, decided by the project owner in
[#103](https://github.com/Shumini/Chesson/issues/103)). A library can have gigabytes, the app or the computer can stop at
any moment, and the new folder can be on a drive that is unplugged tomorrow. SQLite's write-ahead log needs shared memory,
which doesn't work across computers, and a service that copies the library while it is written can damage it.

## Decision

- **Only `library.sqlite` moves.** Backups, puzzle packs, logs and the lock stay in the app's folder, so a lost drive doesn't
  take the backups along. A file there, `library-folder`, has the path. Without it the library is in the app's folder.
- **The app moves it when it starts**, before anything opens it, like everything that replaces the library
  ([ADR 0033](0033-replace-the-library-at-the-start.md)). It has the lock alone then. The window opens at once and says
  that the library is being copied, because a copy of gigabytes takes longer than a player waits for a window.
- **Copy, check, switch, remove.** SQLite copies the library under a name of its own, reads the copy through, and the copy is
  on the disk before `library-folder` changes. The old file goes last. Until the switch the old library counts, from then on
  the new one. `move-from` has the old folder meanwhile, so that a later start can finish. `move-copy` has the new
  one until no unfinished copy is left there.
- **Never back to a library that is gone.** If the new folder isn't there when a move goes on, the old library counts again
  only if it is still whole. The old file is removed before what SQLite keeps beside it, so half of one is never taken for
  the library.
- **A library that isn't where it should be is missing, and never replaced by an empty one.** The recovery screen names the
  folder. A backup, or an empty library, then goes to the app's folder.
- **A library that can't be read stays where the player had put it**, and what takes its place goes to the app's folder. Its
  drive may be failing, so nothing is written there, and nothing has to be read from it.
- **A folder on another computer is refused**, by what the system says: the kind of file system on Linux, `mount` on macOS, and
  the real path on Windows. On Linux a program can show files from anywhere, so of those only the known local ones count
  as local.
- **A folder of a cloud service gets a warning.** It is known by its name, which is only a guess, so the player decides.

## Alternatives

- Moving the whole folder: a lost drive takes the backups along, and the web view's files can't move while it runs.
- Moving while the app runs: everything that has the library open would have to let go of it, see ADR 0033.
- Keeping the path in the system's settings, such as the registry: a second place for the player's data, and one more thing
  to delete.
- Refusing folders of cloud services: a folder that is only called so would be refused too.
- Asking the system for the kind of a drive through its own functions: that needs `unsafe` code, which the workspace forbids,
  or another dependency.

## Consequences

- A move needs room for a second copy of the library. If there is none, nothing changes, and the player hears why.
- When a backup takes the place of a library on another drive, the old one has to be copied to the backups, and not only
  renamed. The window says so then too.
- Two computers that open one library on a drive of their own network are still possible, if the system calls that drive a
  local one. SQLite's own locks are all there is then.
