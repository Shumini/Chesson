# ADR 0033: A backup takes the library's place when the app starts

Date: 2026-12-26. Status: accepted.

## Context

A player can restore a backup (FR-DAT-04) or delete all data (FR-DAT-06), and a damaged library has to give way to one (NFR-REL-08). The library is one
SQLite file that is in use all the time: the screens share a connection, every import, sync and review has its own, and
SQLite keeps the latest changes in a second file beside it. Whoever replaces the file under an open connection destroys
it. The app or the computer can stop at any moment (NFR-REL-02), and what the player had must not be lost, not even when
they chose the wrong backup.

## Decision

- **While the app runs it only prepares the other library**: a complete copy that was read through, in the same folder,
  with a name of its own (`next-<time>.sqlite`). Then the app starts again.
- **The next start puts it in place before anything opens the library.** There are only names to change: the library
  goes to the backups, the prepared one gets its name. The prepared file is the only sign that there is something to
  do, so a start that was cut off is simply repeated, from any step.
- **What was replaced is kept** as a backup that can be restored the same way, the last three of them. Before that,
  SQLite writes its second file into the first. A library that can't be read is set aside as it is, with that file.
- **Every running app holds a shared lock** on `library.lock`. Only one that has the lock alone replaces the library. It
  waits up to ten seconds, because the app that asked for it is still ending then. If Chesson is open twice, the library
  stays, and the player is told.
- **A copy is made by SQLite's `VACUUM INTO`**, on a connection of its own. It is the library at one moment, whatever is
  written meanwhile, in one file. It gets its final name once it was read through and is on the disk.
- **The copy says itself when it was made and by which version**, in two settings that a library doesn't have. A
  library that was copied by hand can be restored too.
- **An app that finds no library, but backups of one, makes no new one.** An empty library would look as if everything
  was lost, and after a week the daily backups would be those of the empty one.
- **The library is read through after the start, not before it.** That takes a few seconds for a gigabyte, and the first
  screen must not wait (NFR-PERF-01). A file that isn't a database any more is noticed at once.
- **Deleting all data (FR-DAT-06) works the same way.** The app leaves a file, `erase`, and starts again. The next start has
  the lock alone and deletes everything in the app's folders, before Tauri opens the window, because the web view and
  the window's size have files there too. That file goes last, or as soon as the library can't be deleted: a later start
  must never delete what the player has done since.
- **Moving the library (FR-DAT-09) works the same way** too, see [ADR 0035](0035-move-the-library.md).
- **`crates/backup` knows the files, `crates/store` what is in them.** Everything that opens the library asks the first
  for it.

## Alternatives

- Closing all connections and replacing the file while the app runs: every job, thread and screen would have to give up
  the library and begin again with another, in any state it can be in. Each part that is added later could get that wrong.
- SQLite's backup interface: it can write into an open library, but not into a damaged one, and the library that was
  there is gone halfway through.
- Copying the file: it misses what SQLite keeps beside it.
- Reading the library through before the first screen: safest, and seconds of waiting at every start for something that
  almost never happens.

## Consequences

- Restoring takes a restart of about a second. The page tells the player before.
- A library needs its own size again on the disk for each of the seven daily backups. No daily backup is made that would
  leave less than 1 GB free (NFR-SAFE-02), and Settings says so.
- An app on a phone can't start itself again. The phone version (Phase 4) asks the player to do it.
- Until the launch, a backup opens only in the version of the library that it was made in (ADR 0013).
