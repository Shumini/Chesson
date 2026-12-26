---
requirements:
  - FR-APP-04
  - FR-APP-05
  - FR-APP-09
  - FR-APP-11
  - FR-APP-16
  - FR-UI-01
  - FR-UI-05
  - FR-UI-07
  - FR-UI-08
  - FR-UI-09
  - FR-DAT-09
  - FR-ANA-01
  - FR-ACC-05
  - FR-ACC-06
  - NFR-A11Y-02
  - NFR-A11Y-05
  - NFR-LEG-02
---

# Settings

Slice 11 of Phase 1 ([#96](https://github.com/Shumini/Chesson/issues/96)). The player makes the app their own: the
colours of the app and the board, the pieces, how they move, the sounds, the keys, how long the engine thinks and where
the data is. Each choice works at once and is there after a restart. The player's names and accounts have [their own
spec](your-profile.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-09, NFR-A11Y-02 | From the index, every section opens with one click, tap or key press. The index stays in view beside the section, or is a list of its own in a narrow window | `settings-screen.stories.svelte`, `sections.test.ts` |
| FR-APP-09, NFR-A11Y-05, NFR-I18N-04 | The index and a section with text at 200%, and with longer texts | `large-text.stories.svelte`, "Index of Settings", "Section of Settings" and "Keyboard shortcuts" |
| FR-APP-11 | Settings opens at the section that was open last, also after a restart | `settings-screen.stories.svelte`, "Opens where it was left"; `remembered.test.ts`; `tools/e2e/test/settings.e2e.ts` |
| FR-APP-04 | The command palette finds every section by its name | `settings-screen.stories.svelte`, "From the command palette" |
| FR-APP-09, FR-UI-01, FR-UI-05 | Board theme, piece set and palette with live previews; every board reads them; kept for the next start; Diagram is not offered | `board-settings.stories.svelte`, `look.test.ts`, `tools/e2e/test/settings.e2e.ts` in the real app |
| FR-APP-09, FR-UI-09 | Light, dark, high contrast or as the system | `appearance.test.ts`, `display-settings.stories.svelte` |
| FR-APP-09 | Coordinates, animation speed and the way to move pieces | `board-settings.stories.svelte`, `look.test.ts` |
| FR-APP-16 | Whatever moves the pieces, the keyboard plays too | `board-settings.stories.svelte` |
| FR-APP-05, NFR-A11Y-02 | Each action's shortcut can be changed and put back; it persists, works at once and shows in the sheet and the palette; one that another action has is refused, with that action's name | `shortcuts.test.ts`, `keys.test.ts`, `action-center.stories.svelte`, "Changed shortcuts" |
| FR-APP-05, FR-APP-09, NFR-A11Y-02 | The section itself has every action with its shortcut, by group; the focus stays with the action; the sheet and the palette lead there | `action-center.stories.svelte`, "Shortcuts in Settings"; `settings-screen.stories.svelte`, "From the shortcuts sheet" and "From the command palette" |
| FR-UI-08, FR-APP-09 | Only sounds for a move, a capture and a check; each has a switch, and so have all together; volume; CC0 | `sounds.test.ts`, `sounds.stories.svelte`, `analyze-screen.stories.svelte`, "Sounds" |
| FR-APP-09, FR-ANA-01 | A time limit for the engine, 30 seconds unless the player chooses another or none, kept for the next start | `crates/engine/tests/live.rs`, `analyze.rs`, `engine-settings.stories.svelte`, `analyze-screen.stories.svelte`, "Time limit reached" |
| FR-DAT-09, FR-APP-09, FR-APP-11 | The library keeps every choice, and nothing else does | `apps/desktop/src/choices.rs`, `crates/store/src/settings.rs`, `choices.test.ts` |
| FR-DAT-09, FR-APP-09 | The path and size of the one file with all data, and a button that opens its folder | `library.rs`, `crates/store/src/tests.rs`, `data-file.stories.svelte`, `tools/e2e/test/settings.e2e.ts` |
| FR-UI-07 | A captured piece fades and shrinks to 90% in 100 ms while the other one glides for 150 ms, both from tokens | `chessboard.stories.svelte`, "Capture" |
| FR-UI-07, FR-ACC-06, NFR-A11Y-05 | With reduced motion every animation is instant | `.storybook/motion.ts`, after every story in the high-contrast run |
| FR-ACC-05 | The chosen preview has a tick, not only another colour | `board-settings.stories.svelte` |

## Flow, screens and states

| The index and a section | The index in a narrow window | A section in a narrow window |
| --- | --- | --- |
| ![The index beside the profile](../screenshots/settings-light.png) | ![The index alone](../screenshots/settings-index-phone-light.png) | ![Board and pieces on a phone](../screenshots/settings-board-phone-light.png) |

| Board and pieces, dark | Sounds | New keys for an action |
| --- | --- | --- |
| ![Board and pieces](../screenshots/settings-board-dark.png) | ![Sounds](../screenshots/settings-sounds-light.png) | ![Changing a shortcut](../screenshots/settings-shortcuts-light.png) |

| High contrast | Data |
| --- | --- |
| ![High contrast](../screenshots/settings-board-high-contrast-light.png) | ![The data file](../screenshots/settings-data-light.png) |

### Index and sections

Settings shows its index and one section at a time.

| Section | Address | What is in it |
| --- | --- | --- |
| Profile | `/settings/profile` | Name, accounts, fetching new games, Lichess token, club names ([your-profile.md](your-profile.md)) |
| Display | `/settings/display` | Colour theme, text size, density |
| Board and pieces | `/settings/board` | Board, pieces, colours, coordinates, moving pieces, animation speed |
| Sounds | `/settings/sounds` | Switches and volume |
| Keyboard shortcuts | `/settings/shortcuts` | Every action with its shortcut, and the way to change it |
| Engine | `/settings/engine` | Threads, memory, thinking time |
| Network and background | `/settings/network` | Offline, the list of sites, background work, automatic reviews, notifications ([online-import.md](online-import.md), [game-review.md](game-review.md)) |
| Your data | `/settings/data` | The data file and its folder, the backups ([backups.md](backups.md)), export and deleting all data ([export-and-delete.md](export-and-delete.md)), the puzzle packs ([rated-puzzles.md](rated-puzzles.md)) |
| About Chesson | `/settings/about` | Versions, the source code and all licences ([about.md](about.md)) |

- **Beside each other** in windows from 600 px wide, if the screen has 33.5 rem: 11 rem for the index and 22.5 rem for
  the section, which is the width of the smallest phone. The index is on the leading side, up to 14 rem wide, and the
  section up to 64 rem. Only the section scrolls. The open one has a bar, a card and bolder letters in the index, not
  only another colour.
- **One after the other** in narrower windows, with large text, and beside the labelled sidebar of a small window.
  Settings then opens with the index as a list, and a section starts with the link **All settings**.
- **What is in a section** has three steps: the section's name at 20 px, its groups at 16 px in bold, and the name of
  each setting at 14 px with what it does under it. Lines between the settings lead the eye to the control at the end.
- **Without a section in the address**, as from the main navigation, Settings opens at the section that was open last,
  and the first time at Profile. The section takes the place of the bare address, so going back leaves Settings. In the
  narrow layout the list opens. An address with a section that doesn't exist counts as one without.
- **Other ways to a section:** the command palette has each as "Settings: Sounds", also by words for what is in it, such
  as "dark". Offline in the navigation goes to its switch.
- **Focus.** After a section is chosen, its heading has the focus. A section that opens by itself doesn't take it. Back
  in the list, the focus is on the section that the player comes from.

### Colour theme

In Display: System, Light, Dark or High contrast. System follows the computer's light or dark mode and its
wish for more contrast. Light and Dark still follow that wish. High contrast is light or dark, as the computer is. The
frame of the window takes the same colours.

### Board and pieces

- **Board**: Tournament, Maple, Lagoon, Heather, Stone and High contrast.
- **Pieces**: Chesson Regular or cburnett. Chesson Regular has three palettes, and cburnett one look, so the
  palettes show only for Chesson Regular.
- Each choice is a small picture of four squares with both colours of pieces. It shows its own look together with the
  other choices made, so the previews change with them.
- **Coordinates** on or off.
- **Moving pieces**: drag or click, drag only, or click only. The keyboard and the field for moves always work.
- **Animation speed**: the durations below. They are tokens in `app.css`, which the board's `data-speed` picks.

| Speed | A piece glides | A captured piece fades |
| --- | --- | --- |
| Off | 0 | 0 |
| Fast | 80 ms | 60 ms |
| Normal | 150 ms | 100 ms |
| Slow | 300 ms | 200 ms |

FR-UI-07 fixes the durations of the app. They are those of Normal, which everyone starts with.

### Sounds

- A move, a capture and a check each have a sound, and no other event has one (FR-UI-08). A move makes the most special
  of its sounds that is on: check, then capture, then move. So a check without its own sound still sounds like a move.
- They play for a move that the player makes and for one step forward through a game. Steps back, jumps and a game that
  is loaded are silent.
- Settings has one switch for all of them, the volume, and a switch for each. What is turned on, and a new volume, are
  heard at once. At first all are on, at 60%.
- The sounds are recordings of chess pieces on a board, under CC0: `design/sounds/make_sounds.py` cuts single knocks out
  of them and gives them their loudness, and `design/sounds/README.md` says where each comes from. They are part of the
  code, because the page may fetch nothing, and the app reads them itself, so it needs no codec of the system.
- The audio output stays open while the player goes through a game, and rests 30 seconds after the last sound, so the
  app doesn't keep a computer awake. Opening it for every move delays the sound on a busy computer by about 0.2 s.
- If an output stops playing, the app notices within about two seconds and opens a new one for the next move. One that is
  still opening gets ten seconds, because a headset can need a few.

### Keyboard shortcuts

The section has every action of the app, also those without a shortcut. The groups are Go to, Games, Settings, Moves,
Board and analysis, and App: two columns where there is room, otherwise one below the other. Beside each action is a
button with its keys, or **Add**. It waits for the new keys in the action's own row, and they work from then on instead
of the old ones. Keys that work only while the board has the focus say so under the action.

- Refused, with the reason, while the row goes on waiting: keys of another action, which the message names; Enter,
  Space, Delete and others that work the controls; Mod with A, C, X, V, Q, W, H or M, which belong to the system or to
  text fields; and Alt.
- Tab leaves the field, so it is no trap for the keyboard. A click somewhere else ends the waiting too. Escape ends
  only the waiting, and the focus is on the action's button again.
- A changed shortcut has a button that puts the first one back, unless another action has got it by now. Reset all
  does so for every action.
- The sheet has the link **Change them in Settings**, and the command palette has "Settings: Keyboard shortcuts".
- The keys of the board itself, such as Enter to pick up a piece, are fixed. With the focus on a square, the arrows,
  Home and End move from square to square. Arrows with Mod or Shift are free for shortcuts there too.
- A key counts by what it types. By its place on an English keyboard count only letters of other alphabets, such as
  Cyrillic, and the number row with Mod, which has signs on a French keyboard.

### Thinking time

Engine has the budget of an analysis: how long the engine thinks about a position. It is 10 or 30 seconds, 1,
5 or 15 minutes, or No limit. Everyone starts with 30 seconds (FR-ANA-01), because an engine without a limit keeps the
computer busy for as long as a position is on the board. A new choice holds from the next position on.
When the time is up, the engine rests, what it found stays, and the panel says so. **Think longer** gives it the same
time again, and it goes on from what it remembers.

### Your data

This section shows the file with the player's games, analyses and profile, its size with what SQLite has not written
into it yet, and **Open folder** ([ADR 0024](../adr/0024-open-folder.md)). Below it are the backups
([backups.md](backups.md)): copying the file by hand while Chesson runs can miss a part of it, and a backup can't.

### Where the settings are kept

The library has all of them, so every backup has them too, and each profile can have its own once there are several.
What the page alone works by, such as the look of the board and the shortcuts, is JSON there, in `kv` under names that
begin with `page.`. Rust doesn't read it. The page asks for these choices once, before it draws the first screen, so no
board changes its colours before the player's eyes. A choice holds at once and is saved right after. If that fails, it
holds until the app is closed, and the log says why.

## Edge cases

- In high contrast every board is High contrast (FR-UI-01), also in the previews. The card says so, and the choice is
  kept for later.
- A saved choice that this version doesn't know, such as a theme of a later one, becomes the default.
- A pawn that is taken en passant goes at once: chessground only fades a piece on the square that the other one moves
  to ([#101](https://github.com/Shumini/Chesson/issues/101)).
- A folder that can't be opened gives the system's reason, and the path is there to go by.
- If a later version gives an action the shortcut that the player gave another one, the player's choice stays.
- With reduced motion pieces never glide, whatever the speed.
- The position editor has the same look, but there pieces are always dragged and clicked, because that is how they are
  put on the board and taken off.

## Out of scope

- The low-time sound (FR-UI-08): Phase 1 has no clock that could run low. It comes with timed games (FR-PLY-03, Phase
  2): [#102](https://github.com/Shumini/Chesson/issues/102).
- The budgets of game reviews. How many new games are reviewed by themselves (FR-REV-01) came with the reviews
  ([game-review.md](game-review.md)). The depth or time of a deep pass (FR-REV-10) is chosen where the player asks for
  one ([deep-analysis.md](deep-analysis.md)).
- Moving the data folder: [#103](https://github.com/Shumini/Chesson/issues/103). It comes with slice 12, after backup
  and restore.
- Commissioned sounds instead of these, before 1.0: [#38](https://github.com/Shumini/Chesson/issues/38).
- Language (NFR-I18N-02): Phase 2.

## Plan

- `apps/ui/src/lib/settings`: `sections.ts` names the sections and their addresses, `SettingsScreen` has the index and the
  layout, and `SectionCards` what is in each section. The route is `settings/[[section]]`.
- `apps/ui/src/lib/board`: `look.svelte.ts` keeps the choices, `BoardCard` and `BoardPreview` show them.
- `apps/ui/src/lib/design`: the colour theme in `appearance.svelte.ts`, and the rows of settings.
- `apps/ui/src/lib/actions`: `shortcuts.svelte.ts` has the shortcuts as they are now, `keys.ts` reads new ones, and
  `ShortcutsCard` is the section that changes them.
- `apps/ui/src/lib/sounds`: the sounds, `player.ts` and the card. `design/sounds` has the recordings and the
  script that makes them.
- `apps/ui/src/lib/choices.svelte.ts`: a `Choice` is a value that the library keeps for the next start.
- `apps/desktop`: `choices` and `keep_choice`, `set_window_theme` for the frame of the window, `data_file` and `open_data_folder`. `crates/engine`
  ends a search when its time is up.
