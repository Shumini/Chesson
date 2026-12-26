---
requirements:
  - FR-DAT-05
  - FR-DAT-06
  - FR-APP-14
  - FR-TAC-12
  - NFR-PRIV-02
  - NFR-SEC-03
---

# Export and deleting all data

Second part of slice 12 of Phase 1 ([#97](https://github.com/Shumini/Chesson/issues/97)). The data belongs to the player:
they can take it to another program, and they can have Chesson forget it.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-DAT-05 | The JSON export validates against the published schema | `crates/store/src/export/tests.rs`; a column that is added later fails a test until it is exported or left out on purpose |
| FR-DAT-05 | The PGN export gives the same games when it is imported | `crates/store/src/export/tests.rs` |
| FR-DAT-05 | Statistics as CSV | `crates/store/src/export/tests.rs` |
| FR-DAT-05 | Each of them at any time, from Settings | `crates/backup/src/tests.rs`, `your-data.stories.svelte`, `your-data.test.ts` |
| FR-TAC-12 | Every attempt at a puzzle is in the export | `crates/store/src/export/tests.rs` |
| FR-DAT-06, NFR-PRIV-02 | Library, backups on request, packs and all other files are gone, and the app starts as on the first run | `crates/backup/src/tests.rs`, `tools/e2e/test/backups.e2e.ts` in the real app |
| FR-DAT-06 | The entry in the keychain is gone too, or the player is told | `erase.rs`, `your-data.stories.svelte`, "Token stays" |
| FR-APP-14 | The window names what is lost, and the player types a word | `your-data.stories.svelte`, "Asking first" |
| NFR-SEC-03 | No token gets into an export; the library doesn't have it | `crates/store/src/export/tests.rs`, `accounts.rs` |

## Flow, screens and states

| Export in Settings | Before everything is deleted |
| --- | --- |
| ![Export](../screenshots/export-light.png) | ![Delete all data](../screenshots/erase-light.png) |

### Export

**Settings > Your data > Export** has four files. The player says where each goes, and a message says how much is in it.
Without any game or attempt there is no file, and the message says that. The folder of the app is refused, as for a backup.

| What | Name | What is in it |
| --- | --- | --- |
| Games | `chesson-games-2026-12-26.pgn` | All games and saved analyses, with side lines and comments |
| Game statistics | `chesson-game-statistics-2026-12-26.csv` | A row per game: players, the player's colour and result, opening, accuracy, estimated rating, and how many moves got each label |
| Puzzle statistics | `chesson-puzzle-statistics-2026-12-26.csv` | A row per attempt, in every mode |
| Everything | `chesson-everything-2026-12-26.json` | All data, as [`export-1.schema.json`](../spec/export-1.schema.json) describes it |

[ADR 0034](../adr/0034-export-formats.md) has the reasons for the formats.

- **A game goes out as it came in**, letter by letter. Only if the library knows more than its text, because the same game
  came from two places, the missing tags and clock times are added.
- **A saved analysis has the tag `ChessonAnalysis`** with its key. An import then knows it for what it is, and not for a
  second copy of the game that it is about. Other programs ignore the tag.
- **Two copies can disagree about the day.** Then the file has the day that Chesson shows, without the hour of the start, and
  the game stays the same one.
- **A side line can have what no board shows**, such as a move that is left out. Such a text stays as it is, and only its
  tags and its result are completed. The clock times of its moves are in the JSON file.
- **PGN has no place for** the reviews, and for which games the player left out of the statistics. Those are in the JSON
  file. A backup is what brings everything back, and the card says so.

### Deleting all data

**Settings > Your data > Delete all data**, at the end of the page.

1. A window names what is lost, and that it can't be undone. The latest daily backup stays unless the player ticks
   it: it gets a name of its own, so that those of the new library don't push it out. **Delete all data** can be pressed once the word that the window asks for is typed. Capital letters don't matter.
2. The Lichess token is deleted from the keychain first, because that can fail: the keychain may be locked. Then nothing is
   deleted, the window gives the reason, and the player tries again or deletes everything else.
3. The app starts again and deletes the files before it opens a window
   ([ADR 0033](../adr/0033-replace-the-library-at-the-start.md)). The screen for a new player opens, and a message says that
   the data was deleted.

What is deleted: everything in the app's folders for data, settings, cache and logs, so the library, packs, logs, the size of
the window and the files of the web view. An empty file, `library.lock`, stays, because the running app holds it.

## Edge cases

- The app or the computer stops while everything is deleted: the next start goes on.
- Chesson is open twice, or the library can't be deleted: it stays whole, and a message gives the reason. Only the Lichess
  token is gone then, and the message says that too. The player has to ask again. A later start never deletes by surprise
  what they did in between.
- The disk is full, or the app stops while the player confirms: the app starts as usual. Only a complete note has the next
  start delete anything, and only one that says so takes the backups along.
- A file is still being saved, for example a big export: the app finishes it first.
- The library is in another folder ([move-library.md](move-library.md)): it is deleted there, and nothing else in that folder
  is. If its drive is not connected, the message names the file.
- Something else can't be deleted, for example a file that a virus scanner reads: the app tries for ten seconds, then
  the message names what is left.
- A link in the app's folders is deleted, not what it leads to.
- The backups stay: Chesson makes an empty library at once, because with backups and no library it would think that the
  library was lost.
- The computer has no keychain, and the player never gave a token: nobody is asked about it.
- Files that the player saved elsewhere, such as backups and exports, are theirs. Chesson doesn't know where they are.
- A name that begins like a formula gets an apostrophe before it in a CSV file, so that a spreadsheet doesn't run it.

## Out of scope

- Reading a JSON export back: a backup does that.
- Moving the library to another folder: [move-library.md](move-library.md).

## Plan

- `crates/store/src/export`: the three formats. `crates/store/src/analyses.rs`: a saved analysis from an exported file.
- `crates/backup`: writes the files, and deletes everything at the start.
- `apps/desktop/src/export.rs` and `erase.rs`: the commands, and the plugin that deletes before the window opens.
- `apps/ui/src/lib/your-data`: the two cards and the window.
