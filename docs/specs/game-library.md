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
  - FR-ACC-05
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
| FR-IMP-07 | A file with 5% broken games imports the other 95% and lists the broken ones | Generated file: index, line and reason of each broken game |
| FR-IMP-08 | The same 500 games by API and as PGN leave 500 games | The same games in Lichess, Chess.com and stripped headers |
| FR-IMP-10 | Games under a second name show the player's side | Two names marked "me", checked in the games list |
| FR-IMP-12 | Clock comments give the time spent on each move | Stored clocks compared with the PGN |
| FR-DB-01 | 50,000 rows scroll within the frame budget, sorted and filtered | `crates/store/tests/games_list.rs`: rows and order on every pull request, and 1.5 s at most for a page of 50,000 games in the `Import soak` workflow; frame timing in the real app |
| FR-DB-06 | An excluded game still opens and is left out of statistics | Store test on the query that statistics use |
| FR-DAT-07 | A forced migration failure leaves the database untouched | Failing migration on a copy of a version 1 file |
| FR-DAT-09 | One SQLite file holds the profile | Files in the app-data folder after an import |
| FR-APP-14 | Undo restores a deleted game | Delete, undo and compare every row |
| FR-ACC-05 | Wins, losses, draws and time controls differ by sign and shape, not by colour alone | `games-screen.stories.svelte` |
| NFR-FUNC-03 | 1,000,000 Lichess games round-trip | The `Lichess soak` workflow, monthly and when a change touches how games are read or stored; a file per program on every pull request |
| NFR-COMP-02 | Lichess, Chess.com, ChessBase and SCID samples import without loss | One file per program, SCID's made by SCID itself |
| NFR-REL-03 | No corruption after 1,000 forced kills | The `Import soak` workflow, monthly and when a change touches the store or the import; 10 kills on every pull request |
| NFR-REL-04 | Every earlier schema version migrates | Fixture database per version |
| NFR-PERF-12 | 2,000 games a second | Benchmark on the reference machine |

## Flow, screens and states

1. The player drops files or a folder on the window, picks them in a dialog, or pastes PGN.
2. The import sheet shows the file names, the number of games, and which player names are "me".
3. The import runs in the background with a count and Cancel. The player keeps using the app.
4. A message gives the totals: imported, already in the library, skipped variants, broken. Details lists each broken
   game with its line and reason, and "Copy report".
5. Review shows the games list: default, loading, empty (with "Import games"), filtered to nothing, and error.

The window asks "Which of these is you?" when a player is in at least 5 of the games and in one of every 5. That
finds the owner of an export under all their names, and nobody in a collection of other people's games. A tick is kept
at once, whether the import follows or not. Settings has the same names in the player's profile, to add and remove
(`your-profile.md`). In the list, the player's own name is "You". Names are compared as in "When two games are the same".

Each row has a menu: "Open in Analyze", "Leave out of statistics" (or "Count in statistics") and "Delete". A deleted
game leaves the list at once, and a message offers Undo for 10 seconds. Deletions in quick succession share one
message, which undoes all of them.

The import window can be closed while an import runs. The button on Review then shows the progress and opens it again.
When the import ends, the window shows the result if it is open. Otherwise a message shows it on whatever screen the
player is.

The list has date, White, Black, ratings, result, time control, number of moves and source. Date, players, result and
time control sort. The player's name, the kind of time control and the result filter. Only the rows in view are read
from the library and drawn.

A row has two lines, 56 px together (44 px in the compact density with a pointer):

- White stands above Black, each with a disc in the colour of their pieces, and their score is on the same line. The
  player is in bold. In a game of other people the winner is.
- A game of the player has a badge beside the score: a green plus for a win, a red minus for a loss, a grey equals
  sign for a draw. A game of other people has none, and neither has one without a result. The sign and the word for
  screen readers say the same as the colour (FR-ACC-05).
- The kind of time control is a picture, each with its own shape and colour, beside the time: a rocket for bullet, a
  bolt for blitz, a stopwatch for rapid, an hourglass for classical, a sun for daily. The word shows on hover, in the
  filter, and in the row itself when the PGN's time control can't be written shortly.
- The source stands under the date. Under 768 px of room the time control does, and the ratings, the moves and the
  source are left out.

## When two games are the same

The first rule that applies decides.

1. Both carry a game ID (a Lichess or Chess.com link in the `Site` or `Link` tag): same site and ID, same game;
   different IDs, different games. A bare `GameId` tag doesn't count, because other programs number games too.
2. Both have a UTC start time and the times differ: different games.
3. Otherwise they are the same when players, date, start position and main-line moves all match. Names ignore case
   and spacing, and "Last, First" equals "First Last". The date is `UTCDate`, or `Date` when that is missing.

The date in rule 3 is as much of it as the PGN has, so `1987.??.??` and `1991.??.??` differ.

What happens to a copy of a stored game:

- If the stored game has no result and the copy goes on from its last move or ends it, the stored game takes over the
  new moves and result. That covers correspondence games imported while they were still being played. If the finished
  game was already stored from another copy, the unfinished one is removed.
- Otherwise the stored game stays, and takes over the ID, start time and clocks if only the copy has them.
- What only the stored game has is kept, such as ratings and clocks. Comments in its PGN text are replaced when the
  copy has more moves.

## Deleted and excluded games

A deleted game is only marked, so that Undo brings back everything that belongs to it. It is removed for good when the
app starts, but not within a minute. Importing it again in that minute brings it back, and later starts afresh. A
deleted copy never comes back while another copy of the same game is in the library.
Statistics read the view `counted_games`, which has neither deleted nor excluded games.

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
3. **`import` (new crate, ADR 0014):** find the files, count the games, then check and store them in chunks, with
   progress, cancel and a report. Also the monthly tests with 1,000 kills and 1,000,000 Lichess games.
4. **UI:** the import sheet and the games list, with the commands they call. The file dialog and dropped paths are
   handled in Rust, so the page never passes a path.
5. **UI:** exclude, delete with undo, and "me" names.

Storing 100,000 games with 80 different positions each was measured on the build container (4 cores). With an index
on the position keys, storing slowed from 3,300 to under 1,000 games a second. Without it, it stayed above 7,500.
Building the index afterwards took 4 seconds. So positions are stored without an index, and the search by position
(FR-DB-02, Phase 2) adds it.

`cargo run --release -p chesson-import --example import_benchmark` measures a whole import. On the build container it
imports 7,600 games a second and uses 19 MB. The reference machine for NFR-PERF-12 is still to be chosen (Q-11).

A page of 100 rows from 50,000 annotated games takes 0.12 to 0.2 s on the same container. SQLite sorts all games for each
page, because an index for every column that sorts would slow the import. The limit of 1.5 s in the test is an alarm
for a query that becomes much slower, on CI's noisy computers. It is not the frame budget of FR-DB-01.
