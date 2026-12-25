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
[#94](https://github.com/Shumini/Chesson/issues/94), and has five parts:

1. **The pack builder**: in this version of the spec.
2. **The puzzle rating**: in this version of the spec.
3. **The attempts in the library**: in this version of the spec.
4. **Downloading packs**: in this version of the spec.
5. **The puzzle screen in Train**: last.

Part 5 adds its screen, states and tests here before its code is written.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-TAC-09 | The starter pack has 200 puzzles or more of every theme in every band of 100 points from 600 to 2800, or all that Lichess has (see [Too few puzzles](#too-few-puzzles)) | `crates/puzzle-pack/src/choose.rs` (property test), `crates/puzzle-pack/tests/build.rs`; the report of each build shows the real numbers |
| FR-TAC-02, NFR-FUNC-06 | The rating equals a reference implementation of Glicko-2 within 0.000001 | `crates/training/tests/reference.rs` |
| NFR-MNT-02 | `training` has 90% line coverage or more, and no surviving mutants in changed code | The CI jobs of `docs/specs/test-strength.md` |
| FR-TAC-12 | An attempt creates one record with date, duration, result, mode, rating change and themes | `crates/store/src/puzzles.rs`; from the screen on in part 5 |
| FR-TAC-03 | The statistics of a theme equal the attempts filtered by it | `crates/store/src/puzzles.rs`; choosing themes in part 5 |
| FR-DAT-01 | A corrupted download is rejected and tried again; one that breaks off goes on where it was; a half-downloaded pack is never listed; the size is shown before the download | `crates/puzzles/src/install/tests.rs`, `crates/net/src/tests.rs`, `puzzle-packs.stories.svelte` |
| FR-DAT-02 | Settings lists each pack with size and version, and updates or deletes it; deleting frees the space | `apps/desktop/src/puzzles.rs`, `crates/puzzles/src/install/tests.rs`, `apps/ui/src/lib/puzzles/format.test.ts`, `puzzle-packs.stories.svelte`; the empty state in Train in part 5 |
| FR-APP-07, UF-01 (E3) | A download is a job with progress; it pauses while offline and goes on when the network is back | `crates/jobs/src/work/tests.rs`, `crates/jobs/src/network.rs`, `apps/ui/src/lib/jobs/format.test.ts`, `jobs.stories.svelte` |
| FR-DAT-08, NFR-SEC-02 | The Network page lists the two hosts of GitHub; requests go nowhere else | `apps/desktop/src/background.rs`, `crates/net/src/tests.rs` |
| NFR-SAFE-02 | A download starts only if 1 GB stays free after it | `crates/puzzles/src/install/tests.rs` |
| NFR-SEC-06 | A list with a wrong signature is refused, and so is a pack with another hash than in the list | `crates/puzzles/src/catalogue.rs`, `crates/puzzles/src/install/tests.rs`, `crates/puzzle-pack/tests/publish.rs` |
| FR-TAC-02 (chart), FR-TAC-01, 04, 10, FR-APP-06, NFR-PERF-04 | | Part 5 |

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
request that changes the builder runs it too. The workflow keeps three files for 30 days, as an artifact of the run. It
publishes them only if the maintainer ticks that ([Publishing a pack](#publishing-a-pack)).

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

Lichess has fewer than 200 puzzles in some combinations of theme and band. There the pack takes all of them, as
FR-TAC-09 allows, and the report shows where. The first count is in
[#94](https://github.com/Shumini/Chesson/issues/94).

## Publishing a pack

Publishing is for the project owner to decide, each time.

1. Start the workflow **Puzzle packs** on `main` with **Sign the pack and publish it for every player** ticked.
2. It builds the pack again from today's database, signs the new list and uploads both to the release `puzzle-packs`.
   This release is no version of the app and is never shown as the latest one.

**The list**, `catalogue.json`, names the newest version of each pack with its size and SHA-256. It is signed with
Ed25519, and the app has the public key (`PublicKey::CHESSON`). So the packs are safe even if somebody else could change
the files of the release (ADR 0030).

**A version is never changed** once it is published, because players who have it would not get the new one. A build with a
corrected builder waits for the next database, which Lichess publishes once a month.

**If uploading the list breaks off**, the next run stops and says so. The list of each run is kept as an artifact of the
run for 90 days, to upload it by hand.

**The private key** is with the project owner and in the secret `PUZZLE_PACK_KEY` of the environment `puzzle-packs`,
which only runs on `main` can use. Only the step that signs gets it. If it is lost or stolen, a new pair is made, and an
update of the app brings the new public key.

## Downloading a pack

| Offered | On its way | Installed |
| --- | --- | --- |
| ![A pack with its sizes](../screenshots/puzzle-packs-offered-light.png) | ![A download under way](../screenshots/puzzle-packs-download-light.png) | ![An installed pack in the dark](../screenshots/puzzle-packs-installed-dark.png) |

Settings lists the packs in **Your data**. Opening it asks GitHub for the list of packs, unless Chesson is offline.

| State | What the player sees | What they can do |
| --- | --- | --- |
| Asking GitHub | "Looking for puzzles" | |
| Offered | Number of puzzles, size of the download and on the computer | Download |
| On its way | How much is here, the time left, a progress bar | Cancel; pause it in the jobs panel |
| Waiting for GitHub | Seconds until the next try | Cancel |
| Offline is switched on | "Waiting until you turn off Stay offline", or how to download if nothing was started | Cancel |
| Failed | The reason, such as how much space to free | Retry, Cancel |
| Installed | Day of the database, size | Delete |
| Newer version | The same, and the size of the new one | Update, Delete |
| GitHub not reached | The reason. Installed packs are listed all the same | Retry |

**What happens, in order** (`crates/puzzles/src/install.rs`):

1. The list is fetched and its signature checked. Offers in a format that this version can't read are left out.
2. The download starts if the pack fits, compressed and unpacked, and 1 GB stays free.
3. It goes to a file named `.download`. If it breaks off, the next try asks only for the rest. After 14 tries in a row
   without a byte, over about half an hour, the job fails.
4. Size and SHA-256 are compared with the list. A damaged file is deleted and downloaded once more.
5. The pack is unpacked to a file named `.unpacked`, and opened to see whether it is the pack that was promised.
6. It is renamed to `<pack>-<version>.sqlite` in the folder `packs` beside the library. Only files with such a name are
   packs, so nothing that is half done is ever used. Then the version from before is deleted.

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

## The attempts in the library

- **An attempt is one row** in `puzzle_attempts`: the puzzle, how it went, when, how long the player thought, and the
  puzzle rating afterwards. It is written once, when the result is known, in one transaction with the new rating.
- **It keeps what it needs of the puzzle**, with rating, deviation and themes, because the pack can be deleted.
- **The puzzle rating is that of the last attempt.** It is stored nowhere else, so the two can't disagree.
- **It has a random id**, so that the libraries of two devices can be put together later (FR-SYN). The ratings are then
  calculated again from all attempts, in the order of their dates.

## Edge cases

- **Chesson closes during a download**: the job goes on after the next start, with what is here already.
- **A download is cancelled**: what is here already is deleted. A paused or failed one keeps it.
- **A connection that is refused**, such as one with a wrong certificate, fails at once instead of waiting.
- **A newer pack is published during a download**: the job goes on with the newer one from the start.
- **A pack is deleted during its download**: the download ends too.
- **A theme that Lichess adds** is in the next pack without a change to the builder.
- **The same puzzle twice** in the database: the first one counts.
- **A player far above or below a puzzle**: the rating still moves, but hardly more than for a puzzle 800 points away.

## Out of scope

- Rush and puzzles from the player's own mistakes: [#95](https://github.com/Shumini/Chesson/issues/95).

## Plan

- `crates/puzzle-pack`: `database.rs` reads the CSV, `choose.rs` chooses, `pack.rs` writes the SQLite file, `report.rs`
  the report. `build.rs` puts them together.
- `crates/training`: `rating.rs`.
- `crates/store`: `puzzles.rs`, and two tables in the schema.
- `crates/puzzles`: `format.rs` the format of a pack, `catalogue.rs` the signed list, `packs.rs` what is installed and
  offered, `install.rs` the download.
- `crates/net`: `Client::download`, for the files of the release. `crates/jobs`: `Work::Download`.
- `crates/puzzle-pack`: `publish.rs` and the program `publish-puzzle-pack`.
- `.github/workflows/puzzle-packs.yml`.
- Commands: `installed_packs`, `offered_packs`, `download_pack`, `delete_pack`.
- Components: `PuzzlePacksCard`.
