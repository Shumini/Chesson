---
requirements:
  - FR-APP-05
  - FR-APP-09
  - FR-APP-16
  - FR-UI-01
  - FR-UI-05
  - FR-UI-07
  - FR-UI-09
  - FR-ACC-05
  - FR-ACC-06
  - NFR-A11Y-05
---

# Settings for the board, pieces and keys

Slice 11 of Phase 1 ([#96](https://github.com/Shumini/Chesson/issues/96)). The player makes the app their own: the colours of
the app and the board, the pieces, and how they move. Each choice works at once and is there after a
restart. The player's names and accounts have [their own spec](your-profile.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-09, FR-UI-01, FR-UI-05 | Board theme, piece set and palette with live previews; every board reads them; kept for the next start; Diagram is not offered | `board-settings.stories.svelte`, `look.test.ts` |
| FR-APP-09, FR-UI-09 | Light, dark, high contrast or as the system | `appearance.test.ts`, `display-settings.stories.svelte` |
| FR-APP-09 | Coordinates, animation speed and the way to move pieces | `board-settings.stories.svelte`, `look.test.ts` |
| FR-APP-16 | Whatever moves the pieces, the keyboard plays too | `board-settings.stories.svelte` |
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

### Where the settings are kept

The look of the app and the board belongs to this computer's screen and mouse, so the webview keeps it, like the text size
([app-shell.md](app-shell.md)). It is there before the first screen is drawn, so no board changes its colours before the
player's eyes.

## Edge cases

- In high contrast every board is High contrast (FR-UI-01), also in the previews. The card says so, and the choice is
  kept for later.
- A saved choice that this version doesn't know, such as a theme of a later one, becomes the default.
- A pawn that is taken en passant goes at once, as chessground only fades a piece on the square that the other one moves to.
- With reduced motion pieces never glide, whatever the speed.
- The position editor has the same look, but there pieces are always dragged and clicked, because that is how they are put
  on the board and taken off.

## Out of scope

- Language (NFR-I18N-02): Phase 2.

## Plan

- `apps/ui/src/lib/board`: `look.svelte.ts` keeps the choices, `BoardCard` and `BoardPreview` show them.
- `apps/ui/src/lib/design`: the colour theme in `appearance.svelte.ts`.
- `apps/desktop`: `set_window_theme` for the frame of the window.
