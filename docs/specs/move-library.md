---
requirements:
  - FR-DAT-09
  - FR-DAT-04
  - FR-DAT-06
  - FR-APP-09
  - NFR-REL-08
---

# Moving the library

Last part of slice 12 of Phase 1 ([#97](https://github.com/Shumini/Chesson/issues/97),
[#103](https://github.com/Shumini/Chesson/issues/103)). The player keeps the file with all their data where they want it on
their computer, and no step of the way there can lose it.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-DAT-09 | The library moves to another folder and back, with everything in it | `crates/backup/src/tests.rs`, `move_library.rs`, `tools/e2e/test/backups.e2e.ts` in the real app |
| FR-DAT-09 | A move that fails or is cut off, at any step, leaves one whole library in use | `crates/backup/src/tests.rs` |
| FR-DAT-09 | A library that is in the chosen folder is never replaced, and a network drive is refused | `crates/backup/src/tests.rs`, `folder.rs` |
| FR-DAT-09 | A folder of a cloud service gets a warning first | `folder.rs`, `data-file.stories.svelte` |
| FR-DAT-09, NFR-REL-08 | If the folder isn't there, the player tries again or chooses a backup, and never gets an empty library unasked | `crates/backup/src/tests.rs`, `move_library.rs`, `recovery.stories.svelte` |
| FR-DAT-04, FR-DAT-06 | Restoring a backup and deleting all data work with a moved library | `crates/backup/src/tests.rs` |
| FR-APP-09 | The buttons in Settings. The move takes a restart | `data-file.stories.svelte`, `data-file.test.ts` |

## Flow, screens and states

| Before moving | The folder isn't there |
| --- | --- |
| ![Move your library](../screenshots/move-light.png) | ![Chesson can't find your library](../screenshots/recovery-moved-light.png) |

1. **Settings > Your data** shows the file. **Move…** opens the system's window for folders. A folder that can't be used is
   refused right there, with the reason.
2. A window shows from where to where, and warns if the folder seems to belong to a cloud service. **Move and restart** starts
   the app again.
3. While the library is copied, the window says that it is getting ready. A small one takes less than a second.
4. The app opens where the player was. A message says that the library was moved, or why not.
5. **Move back…** is there as long as the library is in another folder. It does the same without a choice of folder.

[ADR 0035](../adr/0035-move-the-library.md) has the order of the steps and the reasons.

## Edge cases

- The disk is full, the folder can't be written or the library is damaged: nothing changes, and a message gives the reason.
- The app or the computer stops during the move: the next start goes on, or begins again.
- The old file can't be removed: the move counts, and the message names the file. Moving back is refused as long as it is there.
- Chesson is open twice: the library stays, and the player has to ask again.
- The drive is unplugged at a start: the recovery screen names the folder. Once the drive is back, **Try again** opens the
  library. A backup that is restored instead goes to the app's folder, and the library on the drive stays there. The player
  can restore from that file later.
- The drive is unplugged while the library is copied: nothing changes. Once it is back, the next start removes the part of the
  library that is there.
- The moved library is damaged: a backup, or an empty library, goes to the app's folder. The damaged file stays where it is.
- The player restores a backup over a library on another drive: the old one is copied to the backups first, and the window
  says that the library is getting ready.
- Everything is deleted while the drive is unplugged: the message names the file on the drive.
- `library-folder` can't be read: the library counts as missing, and the player chooses a backup or an empty one.
- A file that the player saves, such as an export, never replaces the moved library. Beside it there is room for others.
- The name of the folder can't be written as text, as Linux allows: it is refused.

## Out of scope

- Phones: the system decides where the file is.
- Moving the backups, puzzle packs and logs: they stay in the app's folder.
- Several libraries: profiles come in Phase 3.

## Plan

- `crates/backup/src/moving.rs`: where the library is, and the move at the start. `folder.rs`: what kind of folder it is.
- `apps/desktop/src/move_library.rs`: the commands. `backup.rs` has everyone wait who needs the library meanwhile.
- `apps/ui/src/lib/library`: the card and the window. `apps/ui/src/lib/backup`: the screen while it moves.
