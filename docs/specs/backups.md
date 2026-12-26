---
requirements:
  - FR-DAT-03
  - FR-DAT-04
  - FR-APP-14
  - NFR-REL-08
  - NFR-SEC-03
  - NFR-SAFE-02
  - UF-16
---

# Backups and recovery

First part of slice 12 of Phase 1 ([#97](https://github.com/Shumini/Chesson/issues/97)). Nobody loses their games: the
app backs up everything every day, the player can save a backup anywhere, and a library that can't be read gives way to
the latest one.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-DAT-03 | One button backs up everything to one file | `crates/backup/src/tests.rs`, `backups.stories.svelte`, `backups.test.ts` |
| FR-DAT-03 | A backup every day, the last 7 are kept | `crates/backup/src/tests.rs`, `tools/e2e/test/backups.e2e.ts` in the real app |
| FR-DAT-03 | A backup during a review restores to a library that goes on with it; one during any writing is of one moment | `review.rs`, `crates/store/src/backup.rs` |
| FR-DAT-04 | Date, number of games and version are shown first; then the backup takes the place of the library | `backups.stories.svelte`, "Preview"; `crates/backup/src/tests.rs`; `tools/e2e/test/backups.e2e.ts` |
| FR-DAT-04 | An older backup is brought up to date, a newer one is refused | `crates/store/src/backup.rs` |
| FR-APP-14 | The window names what is replaced or left behind | `backups.stories.svelte`, "Preview"; `recovery.stories.svelte`, "Without a backup" |
| NFR-REL-08, UF-16 | A damaged library is noticed at the start, and the latest backup is offered | `crates/store/src/backup.rs`, `backup.rs`, `recovery.stories.svelte`, `tools/e2e/test/backups.e2e.ts` |
| UF-16 | Without a backup, the games that can be read are saved, and the player starts again | `crates/backup/src/tests.rs`, `recovery.stories.svelte` |
| NFR-SEC-03 | No token gets into a backup | `accounts.rs` |
| NFR-SAFE-02 | A daily backup leaves 1 GB free | `crates/backup/src/tests.rs` |

## Flow, screens and states

| Backups in Settings | Before restoring |
| --- | --- |
| ![The backups](../screenshots/settings-data-light.png) | ![What is in a backup](../screenshots/backup-restore-light.png) |

| Damaged library | Without a backup, dark |
| --- | --- |
| ![Recovery](../screenshots/recovery-light.png) | ![Recovery without a backup](../screenshots/recovery-no-backup-dark.png) |

### Backing up

- **By itself, once a day** at most, where the player is: after the start, and every hour while the app runs. The files are
  in `backups` beside the library and are called after the day. A library without games, accounts and solved puzzles is
  not backed up.
- **Back up now**, in **Settings > Your data > Backups**, asks for a place and suggests a name with the date and the number
  of games, such as `chesson-2026-12-26-1156-games.sqlite`. The folder of the app itself is refused, so that no backup is
  written over the library.
- **What is in it**: the whole library, so games, reviews, puzzles, plans, accounts, settings and the work that waits. The
  puzzle packs are not, because they can be downloaded again, and neither is the Lichess token (NFR-SEC-03).

### Restoring

1. The player takes one from the list, which also has the last three libraries that were replaced, or chooses a file.
2. A window shows when it was made, how many games it has, and by which version. It names what is replaced.
3. **Restore and restart** makes a complete library of the backup and starts the app again, which puts it in place
   ([ADR 0033](../adr/0033-replace-the-library-at-the-start.md)). A message says that it worked.

What belongs to this computer and not to the player stays as it is: whether the app is offline, and whether there is a token
in the keychain.

### When the library can't be used

The recovery screen takes the place of the app.

| What is wrong | How it is noticed | Ways out |
| --- | --- | --- |
| Damaged | It can't be opened, or the check after the start finds it | Latest backup, another backup, save the games that can be read, start empty |
| Gone | There is no file, but there are backups | Try again, latest backup, another backup, start empty |
| Used by a newer version | Its version number | Try again after an update, latest backup, another backup |
| Anything else, such as no permission | It can't be opened | Try again, latest backup, another backup |

Once damage is found, the app closes the library and pauses all jobs, so that nothing makes it worse. The damaged file is
never deleted: the last three are kept in `backups`.

## Edge cases

- The disk is full: what was half written is removed, the library stays, and the player is told.
- The app or the computer stops while the library is replaced: the next start goes on, from any step.
- Chesson is open twice: the library is replaced once both have ended, and a message says so.
- A library that was copied by hand can be restored. Its date is the one of its file.
- The clock was wrong: the backup that was just made always stays. Those with a later date count as older.
- The drive fails and doesn't give back a part of the library: that is damage too.
- The damaged library can't tell any more whether the app was offline. Then the setting of the backup counts. It can't
  tell either whether there is a Lichess token, so the app looks in the keychain.
- Chesson makes no new library as long as `backups` has any library, even one that this version can't read.
- Saving the games goes on past the damaged parts. If the start of the file is gone, no game can be found.

## Out of scope

- Export and deleting all data: the next part of [#97](https://github.com/Shumini/Chesson/issues/97).
- Moving the library to another folder: [#103](https://github.com/Shumini/Chesson/issues/103).

## Plan

- `crates/store/src/backup.rs`: copying, looking into a copy, making a library of one, the check, saving games.
- `crates/backup`: the files, which are kept, and what happens at the start.
- `apps/desktop/src/backup.rs`: the commands, the check and the daily backup in the background.
- `apps/ui/src/lib/backup`: the card, the window and the recovery screen.
