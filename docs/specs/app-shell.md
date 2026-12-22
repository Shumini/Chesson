---
requirements: [FR-APP-01, FR-APP-04, FR-APP-05, FR-APP-06, FR-APP-07, FR-APP-11, NFR-A11Y-05, C-9]
---

# App shell

The frame every screen sits in: how a player moves between Today, Review, Train, Analyze and Settings, on any window
from a phone to a large monitor. The first pull request brings the navigation. The rest of the slice builds on it.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-01 | Four primary items and Settings in one order; bar, rail or sidebar by the window rule; Ctrl or Cmd and 1 to 4 | `navigation.test.ts`, `app-shell.stories.svelte` |
| C-9 | The labelled sidebar never makes the board smaller | `app-shell.stories.svelte` |
| NFR-A11Y-05 | Labels in the bar and the rail stop growing at 1.3 times | `app-shell.stories.svelte`, "Bottom bar, text at 200%" |
| FR-APP-06 | Screens without content say what will be there | `app-shell.stories.svelte`, "Screen without content" |
| FR-APP-04, FR-APP-05, FR-APP-07, FR-APP-11 | Later pull requests of this slice and the online import slice | |

## Flow, screens and states

- **Bottom bar** in windows under 600 px wide.
- **Rail**, 64 px, in other windows: icons with labels, Settings at the bottom.
- **Sidebar**, 256 px, instead of the rail where the board beside it stays as big as beside the rail, and the panel
  keeps at least 320 px. Short windows, under 480 px tall, always have the rail.

The form depends on the window only, not on the screen that is open, so it doesn't jump between screens.
`navigation.ts` works out the board size with the same rule as `BoardScreen.svelte`. The stories compare the two.

Each destination has a colour for its icon, from the art direction. Text stays ink. In high contrast, lines mark the
current screen and the edge of the navigation.

Today, Review, Train and Settings are empty until their slices fill them. The analysis board moves from the start
screen to Analyze and keeps its game while the player looks at another screen.

| Window | Navigation | Board |
| --- | --- | --- |
| 393 × 852 | Bottom bar | 360 |
| 852 × 393 | Rail | 360 |
| 960 × 640 | Rail | 504 |
| 1280 × 820 | Rail | 768 |
| 1920 × 1000 | Sidebar | 936 |

## Edge cases

- On keyboards whose number row types other signs, such as French ones, the key's place counts.
- With large text the rail, the sidebar and the panel are wider, so the sidebar needs a wider window.

## Out of scope

- On a Mac the navigation starts below the standard title bar. Drawing it up to the window's top edge:
  [#72](https://github.com/Shumini/Chesson/issues/72).
- A large label on a long press, and the Text size setting: [#63](https://github.com/Shumini/Chesson/issues/63).

## Plan

`apps/ui/src/lib/shell`: `navigation.ts` (destinations, window rule, shortcuts), `AppShell.svelte` and
`EmptyScreen.svelte`. The root layout wraps every route in the shell. New tokens in `app.css`: the four tab colours,
the navigation's sizes and its label size.
