---
requirements:
  - FR-TAC-01
  - FR-TAC-02
  - FR-TAC-03
  - FR-TAC-04
  - FR-TAC-09
  - FR-TAC-10
  - FR-TAC-12
  - FR-DAT-01
  - FR-DAT-02
  - NFR-SAFE-02
  - NFR-SEC-06
  - NFR-FUNC-06
  - NFR-PERF-04
  - NFR-MNT-02
  - UF-05
---

# Rated puzzles

The player solves puzzles near their own strength, by theme if they like, without a connection. The puzzles come from the
Lichess puzzle database (CC0), as a pack that is downloaded once. This is slice 8 of Phase 1,
[#94](https://github.com/Shumini/Chesson/issues/94), and has four parts:

1. **The pack builder**: in this version of the spec.
2. **The puzzle rating**: in this version of the spec.
3. **Downloading packs**: later, as a background job (ADR 0016).
4. **The puzzle screen in Train**: later, after part 3.

Parts 3 and 4 add their screens, states and tests here before their code is written.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-TAC-09 | The starter pack has 200 puzzles or more of every theme in every band of 100 points from 600 to 2800 (see [Too few puzzles](#too-few-puzzles)) | `crates/puzzle-pack/src/choose.rs` (property test), `crates/puzzle-pack/tests/build.rs`; the report of each build shows the real numbers |
| FR-TAC-02, NFR-FUNC-06 | The rating equals a reference implementation of Glicko-2 within 0.000001 | `crates/training/tests/reference.rs` |
| NFR-MNT-02 | `training` has 90% line coverage or more and no surviving mutants | Run by hand for now, see [Out of scope](#out-of-scope) |
| FR-TAC-02 (chart), FR-TAC-01, 03, 04, 10, 12, NFR-PERF-04 | | Part 4 |
| FR-DAT-01, FR-DAT-02, NFR-SAFE-02, NFR-SEC-06 | | Part 3 |

## The pack

A pack is an SQLite file, compressed with Zstandard (ADR 0023).

| Table | What it holds |
| --- | --- |
| `pack` | One row: the pack's name, its version, where the puzzles come from and their licence |
| `puzzles` | The Lichess id, the position before the opponent's move, the moves in UCI notation (the opponent's first), rating, rating deviation, and the source game as in an address on lichess.org |
| `themes` | The names of the themes, as Lichess writes them (`mateIn2`) |
| `puzzle_themes` | Which puzzles have which theme, sorted by theme and rating |

- Puzzles are numbered in order of rating.
- The popularity, the number of plays and the opening of a puzzle are not in the pack: nothing in the app needs them.
- `application_id` marks the file as a puzzle pack, and `user_version` is the format, now 1.

## Building a pack

A maintainer starts the workflow **Puzzle packs** in the Actions tab, for the starter pack or for all puzzles. A pull
request that changes the builder runs it too. The workflow publishes nothing: it keeps three files for 30 days, as an
artifact of the run.

| File | What it is |
| --- | --- |
| `puzzles-starter-<date>.sqlite.zst` | The pack. `puzzles-full-<date>` when it has all puzzles |
| `puzzles-starter-<date>.json` | The manifest: format, number of puzzles, size, SHA-256, size once unpacked, and the hash of the database it was made from |
| `puzzles-starter-<date>.md` | The report: lines that were not used, and a table of how many puzzles each theme has in each band. The run's summary shows it |

The date is the day on which Lichess made the database. The same database always gives the same pack.

By hand, with `lichess_db_puzzle.csv.zst` from <https://database.lichess.org>:

```sh
cargo run --release -p chesson-puzzle-pack -- lichess_db_puzzle.csv.zst 2026-12-01 starter packs
```

**What is refused.** Every puzzle is played through with `chess-core`, as the app will do. A line is left out and counted
in the report when a move is illegal, when the player does not have the last move, or when a column makes no sense. If
more than one line in 1,000 is left out, or if a column that the pack needs is missing, the build fails.
Other columns are ignored, because Lichess adds some now and then.

**How the starter pack is chosen.**

1. Every theme gets its best 200 puzzles in every band from 600 to 2800. The rarest combination goes first, because its
   puzzles also count for their other themes.
2. The rest go one by one to the band with the fewest puzzles, up to 300,000, also below 600 and above 2800. A player
   rated 900 then has as much to solve as one rated 1500.

The best are those with a settled rating (a deviation of 110 or less, where Lichess stops showing a question mark), then
the most popular, then the most played.

### Too few puzzles

FR-TAC-09 can only be met where Lichess has 200 puzzles. Where it has fewer, the pack takes all of them and the report
says so. Whether the requirement changes is the project owner's decision, on the numbers in
[#94](https://github.com/Shumini/Chesson/issues/94).

## The puzzle rating

`chesson_training::rating` is Glicko-2 as in Glickman's paper
[Example of the Glicko-2 system](http://www.glicko.net/glicko/glicko2.pdf).

- **An attempt is a game against the puzzle.** Solving it wins, failing it loses. The puzzle's rating and deviation come
  from the pack and don't change.
- **A new player** starts at 1500, with a deviation of 350 and a volatility of 0.06 (assumption A-8). Starting from an
  imported online rating is still open (DI-1).
- **The system constant τ is 0.5**, the value of the paper's example.
- **Every attempt is a rating period of its own**, so that the rating changes after each puzzle. The deviation of a
  player who keeps solving settles at about 60, where a puzzle of equal strength moves the rating by about 10 points.
- **The reference** is the crate `skillratings`. Both run side by side on random sequences of up to 400 attempts, each
  going on from its own results, so that differences would add up. This covers more than a few recorded sequences.
- **The volatility is calculated more exactly than the paper suggests**, to 1e-12 instead of 1e-6. With 1e-6, two correct
  implementations differ by up to 0.0003 points after some hundred attempts, more than NFR-FUNC-06 allows.

## Edge cases

- **A theme that Lichess adds** is in the next pack without a change to the builder.
- **The same puzzle twice** in the database: the first one counts.
- **A player far above or below a puzzle**: the rating still moves, but hardly more than for a puzzle 800 points away.

## Out of scope

- Publishing a pack, and the key that signs it. Both are for the project owner to decide. Signing comes with the check of
  the signature, in part 3.
- Rush and puzzles from the player's own mistakes: [#95](https://github.com/Shumini/Chesson/issues/95).
- The CI jobs for coverage and mutants come with `docs/specs/test-strength.md`, which is not on `main` yet. `training`
  joins them there.

## Plan

- `crates/puzzle-pack`: `database.rs` reads the CSV, `choose.rs` chooses, `pack.rs` writes the SQLite file, `report.rs`
  the report. `build.rs` puts them together.
- `crates/training`: `rating.rs`.
- `.github/workflows/puzzle-packs.yml`.
- No command, table of the player's database or component yet.
