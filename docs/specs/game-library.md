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
  - FR-APP-06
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
| FR-DB-01 | Every filter finds the right games, and its number of games is right | `crates/store/src/games/tests.rs`, with "Filter by your result" and "Filter by time control" in `games-screen.stories.svelte` |
| FR-DB-01 | Each order can be turned round | `crates/store/src/games/tests.rs`, and "Sort" in `games-screen.stories.svelte` |
| FR-APP-06 | A list without a game of the player says what to do | "Games of other people" in `games-screen.stories.svelte` |
| FR-DB-06 | An excluded game still opens and is left out of statistics | Store test on the query that statistics use |
| FR-DAT-07 | A forced migration failure leaves the database untouched | Failing migration on a copy of every version 1 library, in `crates/store/src/migrate/version_1/tests.rs` |
| FR-DAT-09 | One SQLite file holds the profile | Files in the app-data folder after an import |
| FR-APP-14 | Undo restores a deleted game | Delete, undo and compare every row |
| FR-ACC-05 | Wins, losses, draws and time controls differ by word and shape, not by colour alone | `games-screen.stories.svelte` |
| NFR-FUNC-03 | 1,000,000 Lichess games round-trip | The `Lichess soak` workflow, monthly and when a change touches how games are read or stored; a file per program on every pull request |
| NFR-COMP-02 | Lichess, Chess.com, ChessBase and SCID samples import without loss | One file per program, SCID's made by SCID itself |
| NFR-REL-03 | No corruption after 1,000 forced kills | The `Import soak` workflow, monthly and when a change touches the store or the import; 10 kills on every pull request |
| NFR-REL-04 | Every earlier schema version migrates | A library per schema in `crates/store/tests/libraries`, each written by the build it is named after |
| NFR-PERF-12 | 2,000 games a second | Benchmark on the reference machine |

## Flow, screens and states

1. The player drops files or a folder on the window, picks them in a dialog, or pastes PGN.
2. The import sheet shows the file names, the number of games, and which player names are "me".
3. The import runs in the background with a count and Cancel. The player keeps using the app.
4. A message gives the totals: imported, already in the library, skipped variants, broken. Details lists each broken
   game with its line and reason, and "Copy report".
5. History shows the games list: default, loading, empty (with "Import games"), filtered to nothing, and error.

The window asks "Which of these is you?" when a player is in at least 5 of the games and in one of every 5. That
finds the owner of an export under all their names, and nobody in a collection of other people's games. A tick is kept
at once, whether the import follows or not. Settings has the same names in the player's profile, to add and remove
(`your-profile.md`). In the list, the player's own name is "You". Names are compared as in "When two games are the same".

Each game has a button, "Review", and a press anywhere on its card does the same: it opens the
[review](game-review.md), seen from the player's side. An analysis that the player saved opens in Analyze instead. When
the player comes back, the list is where it was. The card shows the opening, and how accurate both players were once
the game is reviewed (FR-DB-01). Each game also has a menu: "Open in Analyze", "Leave out of statistics" (or "Count in
statistics") and "Delete". A deleted game leaves the list at once, and a message offers Undo for 10 seconds. Deletions
in quick succession share one message, which undoes all of them.

The import window can be closed while an import runs. The button on History then shows the progress and opens it again.
When the import ends, the window shows the result if it is open, with "See your games" if there are new ones, which
leads to the newest games on History. Otherwise a message shows it on whatever screen the player is. The list grows while
games come in, from files and from accounts: the first ones show at once, and later ones at most every three seconds.

The list has date, White, Black, ratings, result, time control, number of moves and source. A menu sorts by date,
White, Black, result, time control, opening or accuracy, each named once. The arrow beside it turns the order round, and says what comes
first now, such as "Newest first", on hover and to screen readers. Only the games in view are read from the library and
drawn.

Three filters work together: the result, the time control, and a player's name.

- **The result is the player's own:** won, drawn or lost, with either colour, as the word and the colour of the cards
  say. Sorting by result puts their wins or their losses first. The rule for it is in `crates/store/src/games.rs` only,
  and the cards and the filter both use it. A game of other people, or without a result, is neither won, drawn nor lost,
  so it shows under "All" only. Sorted by result, games of other people come last, from White's wins to Black's or
  the other way round. The results are buttons side by side, and one of them is always chosen, so a press on
  "Lost" takes the place of "Won".
- **The time control is a kind, or one exact time in it.** Seconds added for each move make another time: 3+0, 3+1 and
  3+2 are three choices under Blitz, and the menu explains how to read them. It has the kinds that the library has, each
  with its number of games and its times, at most the six that were played most. A time with several stages, such as
  40 moves in 2 hours, has no choice of its own and is found under its kind.
- **The numbers go by the other filters:** with "Lost" chosen, the menu counts the losses of each kind. A choice without
  games can't be pressed, but "All" and "Any time" always can.
- **The filters take no row of their own.** They stand beside the heading, with the order and "Import games", or in one
  row under it where the list has less than 1152 px. Where there is not enough room for that either, such as on a phone
  or with large text, they wrap.
- With a filter, the line under the heading says how many of all games are left ("427 of 1,284 games"), with "Clear
  filters" beside it. That lifts the filters and keeps the order.
- If none of the games is the player's, there is nothing to win or lose. Then the list says so in place of the results,
  with a link to the names in Settings (FR-APP-06), and the arrow says "White’s wins first" when they sort by result.

Every game is a card of 96 px with 8 px between two cards (72 px in the compact density with a pointer). A list of cards
reads as games, where a table read as data:

- The whole card has the colour of how the game ended for the player: green for a win, red for a loss, grey for a
  draw. A game of other people, or without a result, is a plain card. The word "Won", "Lost" or "Drawn" stands on the
  card above the score, so nothing is said by colour alone (FR-ACC-05). The colours are the `--outcome-*` tokens, and
  the text on them has the contrast of all other text in every theme.
- White stands above Black, each with their king on a square of the board and their rating beside the name. A game
  whose PGN has no rating has nothing in its place. The player is in bold. In a game of other people the winner is.
- The kind of time control is a picture on a tile, each with its own shape and colour, above the time: a rocket for
  bullet, a bolt for blitz, a stopwatch for rapid, an hourglass for classical, a sun for daily. The word shows on hover,
  in the filter, and on the tile itself when the PGN's time control can't be written shortly.
- When the window changes its size, the game at the top of the list stays there.
- The card stands on a lip and sinks when it is pressed, like the app's buttons.
- With less than 768 px of room, the date, the moves and the source stand under the players, and the card is 120 px
  tall (104 px in the compact density). Nothing is left out, except the tile where there is less than 320 px.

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
- Text without a tag, a move or a result, such as a letter, is no game. It isn't counted, and a file with nothing else
  has no games. A text that has one of these but can't be played is a broken game, and is listed.
- An analysis that was saved without names of players is called "Saved analysis" in the list.
- One game may be at most 1 MB, so a damaged file cannot fill the memory. A larger one is reported as broken.
- Cancelling keeps the games already stored. Importing the file again adds only the rest.
- A full disk stops the import with a clear message and no half-written game.

## Out of scope

- Online import and resuming after a restart: the online import slice.
- Watched folders (FR-IMP-09) and search by position (FR-DB-02): Phase 2.

## Libraries from older versions

The app updates an older library when it opens it, in one transaction and after copying it to `backups` beside it
([ADR 0013](../adr/0013-all-or-nothing-migrations.md)).

Version 1 is a special case. Until 25 December 2026 migration 1 was changed in place, while builds of `main` were
already in use ([#135](https://github.com/Shumini/Chesson/issues/135)). So a library of version 1 can have one of five
older schemas or the complete one. Step 2 looks at what the library has, and adds what is missing:

- `games` is made again with the columns `excluded`, `deleted_at` and `opening` in their places. All rows are kept.
- Tables, indexes and the view that aren't there are added, empty.
- If `deleted_games` was missing, the games that are marked as deleted are written to it, so that a later sync leaves
  them out.
- If `opening` was missing, the opening and its code are found from the stored positions, as for a new game. Before,
  the code came from the PGN.
- A complete library stays as it is.
- Reviews from before the tactics were kept are judged again when they are opened, because the scoring version has
  changed since.

A library that lacks anything else is refused before it is touched, and the message says what to do. No build that could
import games made one like that.

On the build container the update of 100,000 games with 80 positions each took 4 seconds, with the backup. It needs room
for a copy of the library and for the games once more.

## Plan

At most five pull requests, in this order:

1. **`chess-core`:** split a reader into games one at a time, keeping each game's original text and first line. Store
   position keys per move instead of FEN text ([#30](https://github.com/Shumini/Chesson/issues/30)).
2. **`store`:** site ID, content key, start time and clocks, the sameness rule, inserts in batches, a backup before
   each migration (ADR 0013), and a busy timeout ([#37](https://github.com/Shumini/Chesson/issues/37)). Migrations
   are only added, never changed ("Libraries from older versions"). The tables for import reports, "me" names, and
   excluded and deleted games come with the pull requests that use them.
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

A page of 100 rows from 50,000 annotated games takes 0.14 to 0.2 s on the same container. SQLite sorts all games for each
page, because an index for every column that sorts would slow the import. The numbers in the filters take 0.05 s of
it: one read of all games counts them for every choice. The limit of 1.5 s in the test is an alarm
for a query that becomes much slower, on CI's noisy computers. It is not the frame budget of FR-DB-01.
