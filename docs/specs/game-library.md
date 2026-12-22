---
requirements:
  - FR-IMP-06
  - FR-IMP-07
  - FR-IMP-08
  - FR-IMP-10
  - FR-IMP-12
  - FR-DB-01
  - FR-DB-06
  - FR-DAT-07
  - FR-DAT-09
  - FR-APP-14
  - NFR-FUNC-03
  - NFR-COMP-02
  - NFR-REL-03
  - NFR-REL-04
  - NFR-PERF-07
  - NFR-PERF-12
  - UF-02
---

# Game library

A player drops PGN files into Chesson, sees how many games they hold, imports them, and browses them in a list. A
broken game never stops the rest, and the same game is never stored twice. This is the file half of UF-02 and the
storage that online import, review and Today build on.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-IMP-06 | 100,000 games import within the memory budget, with the count shown first | Generated file read as a stream, with peak memory measured |
| FR-IMP-07 | A file with 5% broken games imports the other 95% and lists the broken ones | TD-2 import: index, line and reason of each broken game |
| FR-IMP-08 | The same 500 games by API and as PGN leave 500 games | The same games in Lichess, Chess.com and stripped headers |
| FR-IMP-10 | Games under a second name show the player's side | Two names marked "me", checked in the games list |
| FR-IMP-12 | Clock comments give the time spent on each move | Stored clocks compared with the PGN |
| FR-DB-01 | 50,000 rows scroll within the frame budget, sorted and filtered | Store query test on TD-1; frame timing in the real app |
| FR-DB-06 | An excluded game still opens and is left out of statistics | Store test on the query that statistics use |
| FR-DAT-07 | A forced migration failure leaves the database untouched | Failing migration on a copy of a version 1 file |
| FR-DAT-09 | One SQLite file holds the profile | Files in the app-data folder after an import |
| FR-APP-14 | Undo restores a deleted game | Delete, undo and compare every row |
| NFR-FUNC-03 | 1,000,000 Lichess games round-trip | Scheduled workflow; TD-2 on every pull request |
| NFR-COMP-02 | Lichess, Chess.com, ChessBase and SCID samples import without loss | One fixture per program |
| NFR-REL-03 | No corruption after 1,000 forced kills | Scheduled soak test; a short run on every pull request |
| NFR-REL-04 | Every earlier schema version migrates | Fixture database per version |
| NFR-PERF-12 | 2,000 games a second | Benchmark on the reference machine |

## Flow, screens and states

1. The player drops files or a folder on the window, picks them in a dialog, or pastes PGN.
2. The import sheet shows the file names, the number of games, and which player names are "me".
3. The import runs in the background with a count and Cancel. The player keeps using the app.
4. A message gives the totals: imported, already in the library, skipped variants, broken. Details lists each broken
   game with its line and reason, and "Copy report".
5. Review shows the games list: default, loading, empty (with "Import games"), filtered to nothing, and error.

## When two games are the same

The first rule that applies decides.

1. Both carry a game ID (a Lichess or Chess.com link in the `Site` or `Link` tag): same site and ID, same game;
   different IDs, different games. A bare `GameId` tag doesn't count, because other programs number games too.
2. Both have a UTC start time and the times differ: different games.
3. Otherwise they are the same when players, date, start position and main-line moves all match. Names ignore case
   and spacing, and "Last, First" equals "First Last". The date is `UTCDate`, or `Date` when that is missing.

The date in rule 3 is as much of it as the PGN has, so `1987.??.??` and `1991.??.??` differ.

What happens to a copy of a stored game:

- If the stored game has no result and the copy goes on from its last move, the copy replaces it. That covers
  correspondence games imported while they were still being played.
- Otherwise the stored game stays, and takes over the ID, start time and clocks if only the copy has them.

So two quick draws with the same moves on one evening stay two games, and a game re-exported without its ID is still
recognised. A single unique index cannot express rule 1, so the store decides inside the insert transaction.
[#29](https://github.com/Shumini/Chesson/issues/29) asked for that index; this replaces it.

## Edge cases

- Chess960 and other variants are skipped and counted ([#34](https://github.com/Shumini/Chesson/issues/34)).
- Text that is not UTF-8 is read as Windows-1252, which older programs write.
- One game may be at most 1 MB, so a damaged file cannot fill the memory. A larger one is reported as broken.
- Cancelling keeps the games already stored. Importing the file again adds only the rest.
- A full disk stops the import with a clear message and no half-written game.

## Out of scope

- Online import, filters by time control and resuming after a restart: the online import slice.
- Openings by name and accuracy in the list: the review slice. Both columns stay hidden until then.
- Watched folders (FR-IMP-09) and search by position (FR-DB-02): Phase 2.

## Plan

At most five pull requests, in this order:

1. **`chess-core`:** split a reader into games one at a time, keeping each game's original text and first line. Store
   position keys per move instead of FEN text ([#30](https://github.com/Shumini/Chesson/issues/30)).
2. **`store`:** site ID, content key, start time and clocks, the sameness rule, inserts in batches, a backup before
   each migration (ADR 0013), and a busy timeout ([#37](https://github.com/Shumini/Chesson/issues/37)). No version of
   the app has written a library yet, so migration 1 changes in place. From the first test build on, migrations are
   only added. The tables for import reports, "me" names, and excluded and deleted games come with the pull requests
   that use them.
3. **`import` (new crate, with an ADR):** read, parse on several threads and store in batches, with progress and
   cancel. The file dialog and dropped paths are handled in Rust, so the page never passes a path.
4. **UI:** the import sheet and the games list.
5. **UI:** exclude, delete with undo, and "me" names.

Storing 100,000 games with 80 different positions each was measured on the build container (4 cores). With an index
on the position keys, storing slowed from 3,300 to under 1,000 games a second. Without it, it stayed above 8,700.
Building the index afterwards took 4 seconds. So positions are stored without an index, and the search by position
(FR-DB-02, Phase 2) adds it. The benchmark on the reference machine (NFR-PERF-12) comes with pull request 3.
