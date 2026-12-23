# ADR 0023: Puzzle packs are SQLite files, and training gets its own crate

Date: 2026-12-23. Status: accepted.

## Context

Rated puzzles (FR-TAC-01 to 04) need about 300,000 puzzles on the player's computer, found by rating and theme within
20 ms (NFR-PERF-04), and a Glicko-2 rating (FR-TAC-02). A pack is downloaded, checked and installed as one thing
(FR-DAT-01). Lichess publishes its puzzles as one CSV file of several million lines, under CC0.

## Decision

- **A pack is one SQLite file.** The app opens it as it is, read-only, next to the player's own database. It is
  downloaded compressed with Zstandard, and a small JSON manifest gives its size and SHA-256.
- **`crates/puzzle-pack` builds packs.** It is a program for maintainers. The app does not depend on it, so nothing of
  it ships.
- **`crates/training` holds the training logic**, starting with the puzzle rating. It is pure, like `chess-core` and
  `analysis`. The requirements already name it (NFR-MNT-02).
- **Glicko-2 is our own code**, about 100 lines, tested against the crate `skillratings` (MIT or Apache-2.0), which is
  only a test dependency.

## Alternatives

- The CSV file itself, read into the player's database: minutes of work at the first start, a larger file to back up,
  and deleting a pack would have to pick its rows out again.
- Our own binary format: smaller, but SQLite already has the indexes, and the app already contains SQLite.
- gzip instead of Zstandard: larger downloads. Lichess publishes in Zstandard, so the builder needs it anyway.
- `skillratings` in the app: it brings many rating systems for the one that is needed. It also stops the deviation at
  350 in a period without games, which Glickman's paper does not.

## Consequences

- The pack's format has a number, in SQLite's `user_version`. A change to its tables raises it, and the app must refuse
  a pack with a number that it does not know.
- The app will need a Zstandard decoder to install a pack.
- A pack stays separate from the player's data. An attempt has to store what it needs from a puzzle, because the pack
  can be deleted.
- New dependencies: `zstd` (BSD-3-Clause and BSD-2-Clause) in the builder, `skillratings` in tests.
