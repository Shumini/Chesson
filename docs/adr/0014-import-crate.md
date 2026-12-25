# ADR 0014: A crate of its own for imports

Date: 2026-12-22. Status: accepted.

## Context

An import reads files, checks every move, stores games, reports progress and can be cancelled (UF-02). `chess-core`
does no file access (ADR 0001) and `store` knows nothing about where games come from. The code needs both, and
`apps/desktop` may hold no logic. Online import will need the same steps with a download in front.

## Decision

`crates/import` (`chesson-import`) uses `chesson-core` and `chesson-store`. An import is one blocking function that
runs on the caller's thread, with a callback for progress and a signal to cancel. It works in chunks of 500 games:

1. Read a chunk from the file, in order.
2. Check its games on all processor cores but one.
3. Store it in one transaction, in the order of the file. Then report progress.

Only standard threads are used, no thread pool crate and no async code. The threads that check games stay for the whole
import. They were new ones for each chunk until 2026-12-25: beside the app's other threads, Linux then gave each its own
part of the memory in turn and kept it, about 100 MB in all. The app runs the function on its pool for blocking work.

## Consequences

- Of two copies of a game in a file, the first is always the one kept.
- Memory use doesn't depend on the size of the file. 100,000 games of 80 half-moves took 19 MB at most. In the app,
  with its web view and without engines, they took 461 MB at most, of the 500 MB that NFR-PERF-07 allows.
- Cancelling waits for the chunk in progress, well under a second. What is stored stays, and importing again adds
  only the rest. The same holds when the app is killed or the disk is full.
- Reading and checking wait while a chunk is stored. Storing takes most of the time, so overlapping them would gain
  little. 100,000 games took 13 seconds on four cores, 7,600 a second. The requirement is 2,000 (NFR-PERF-12).
