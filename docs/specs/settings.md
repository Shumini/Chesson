---
requirements:
  - FR-APP-05
  - FR-APP-09
  - FR-APP-16
  - FR-UI-01
  - FR-UI-05
  - FR-UI-07
  - FR-UI-08
  - FR-UI-09
  - FR-ACC-05
  - FR-ACC-06
  - NFR-A11Y-02
  - NFR-A11Y-05
  - NFR-LEG-02
---

# Settings for the board, pieces, sounds and keys

Slice 11 of Phase 1 ([#96](https://github.com/Shumini/Chesson/issues/96)). The player makes the app their own: the colours of
the app and the board, the pieces, how they move, the sounds and the keys. Each choice works at once and is there after a
restart. The player's names and accounts have [their own spec](your-profile.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-09, FR-UI-01, FR-UI-05 | Board theme, piece set and palette with live previews; every board reads them; kept for the next start; Diagram is not offered | `board-settings.stories.svelte`, `look.test.ts` |
| FR-APP-09, FR-UI-09 | Light, dark, high contrast or as the system | `appearance.test.ts`, `display-settings.stories.svelte` |
| FR-APP-09 | Coordinates, animation speed and the way to move pieces | `board-settings.stories.svelte`, `look.test.ts` |
| FR-APP-16 | Whatever moves the pieces, the keyboard plays too | `board-settings.stories.svelte` |
| FR-APP-05, NFR-A11Y-02 | Each action's shortcut can be changed and put back; it persists, works at once and shows in the sheet and the palette; one that another action has is refused, with that action's name | `shortcuts.test.ts`, `keys.test.ts`, `action-center.stories.svelte`, "Changed shortcuts" |
| FR-UI-08, FR-APP-09 | Only sounds for a move, a capture and a check; each has a switch, and so have all together; volume; CC0 | `sounds.test.ts`, `sounds.stories.svelte`, `analyze-screen.stories.svelte`, "Sounds" |
| FR-UI-07 | A captured piece fades and shrinks to 90% in 100 ms while the other one glides for 150 ms, both from tokens | `chessboard.stories.svelte`, "Capture" |
| FR-UI-07, FR-ACC-06, NFR-A11Y-05 | With reduced motion every animation is instant | `.storybook/motion.ts`, after every story in the high-contrast run |
| FR-ACC-05 | The chosen preview has a tick, not only another colour | `board-settings.stories.svelte` |

## Flow, screens and states

### Colour theme

In the Display card: System, Light, Dark or High contrast. System follows the computer's light or dark mode and its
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
- Settings has one switch for all of them, the volume, and a switch for each. What is turned on, and a new volume, are heard
  at once. At first all are on, at 60%.
- The sounds are our own and CC0: `design/sounds/make_sounds.py` computes them from the tones of a piece on a wooden
  board. They are part of the code, because the page may fetch nothing, and the app reads them itself, so it needs no
  codec of the system.
- After each sound the audio output rests, so the app doesn't keep a computer awake.

### Keyboard shortcuts

Settings has a card that opens the window "Change shortcuts", with every action of the app, also those without a
shortcut. Change waits for the new keys, which work from then on instead of the old ones.

- Refused, with the reason, while the window goes on waiting: keys of another action, which the message names; Enter,
  Space, Delete and others that work the controls; Mod with A, C, X, V, Q, W, H or M, which belong to the system or to
  text fields; and Alt.
- Tab leaves the field, so it is no trap for the keyboard. Escape ends the waiting and not the window.
- A changed shortcut has a button that puts the first one back, unless another action has got it by now. Reset all
  does so for every action.
- The keys of the board itself, such as Enter to pick up a piece, are fixed.

### Where the settings are kept

The look of the app and the board, the sounds and the shortcuts belong to this computer's screen, speakers and keyboard. So the
webview keeps them, like the text size ([app-shell.md](app-shell.md)), and not the library. They are there before the
first screen is drawn, so no board changes its colours before the player's eyes.

## Edge cases

- In high contrast every board is High contrast (FR-UI-01), also in the previews. The card says so, and the choice is
  kept for later.
- A saved choice that this version doesn't know, such as a theme of a later one, becomes the default.
- A pawn that is taken en passant goes at once: chessground only fades a piece on the square that the other one moves
  to.
- If a later version gives an action the shortcut that the player gave another one, the player's choice stays.
- With reduced motion pieces never glide, whatever the speed.
- The position editor has the same look, but there pieces are always dragged and clicked, because that is how they are put
  on the board and taken off.

## Out of scope

- The low-time sound (FR-UI-08): Phase 1 has no clock that could run low. It comes with timed games (FR-PLY-03, Phase 2).
- Commissioned sounds instead of these, before 1.0: [#38](https://github.com/Shumini/Chesson/issues/38).
- Language (NFR-I18N-02): Phase 2.

## Plan

- `apps/ui/src/lib/board`: `look.svelte.ts` keeps the choices, `BoardCard` and `BoardPreview` show them.
- `apps/ui/src/lib/design`: the colour theme in `appearance.svelte.ts`.
- `apps/ui/src/lib/actions`: `shortcuts.svelte.ts` has the shortcuts as they are now, `keys.ts` reads new ones, and
  `ShortcutsEditor` changes them.
- `apps/ui/src/lib/sounds`: the sounds, `player.ts` and the card. `design/sounds` has the script that makes them.
- `apps/desktop`: `set_window_theme` for the frame of the window.
