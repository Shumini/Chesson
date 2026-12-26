---
requirements: [FR-APP-01, FR-APP-04, FR-APP-05, FR-APP-06, FR-APP-07, FR-APP-09, FR-APP-11, FR-ACC-06, NFR-A11Y-02, NFR-A11Y-05, NFR-A11Y-06, NFR-I18N-01, NFR-I18N-03, NFR-I18N-04, C-9]
---

# App shell

The frame every screen sits in: how a player moves between Today, History, Review, Train, Analyze and Settings, on any window
from a phone to a large monitor. The first pull request brings the navigation. The rest of the slice builds on it.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-01 | Five primary items and Settings in one order; bar, rail or sidebar by the window rule; Mod and 1 to 5 | `navigation.test.ts`, `app-shell.stories.svelte`, `action-center.stories.svelte` |
| C-9 | The labelled sidebar never makes the board smaller | `app-shell.stories.svelte` |
| FR-APP-09 | Text size and density, at once and after a restart. The colour theme and the other settings: [settings.md](settings.md) | `display-settings.stories.svelte`, `appearance.test.ts` |
| FR-ACC-06 | The text starts at the system's size | `appearance.test.ts`, `text_scale.rs` |
| FR-ACC-06, NFR-A11Y-05 | With text at 200% nothing is cut off, on any screen | `large-text.stories.svelte` with `.storybook/cut-off.ts` |
| FR-ACC-06, NFR-A11Y-05 | Labels in the bar and the rail stop growing at 1.3 times and show large while held down | `app-shell.stories.svelte`, the two stories with text at 200% |
| NFR-A11Y-06 | Every control is at least 28 × 28 px with a pointer and 48 × 48 px where the main pointer is a finger | `.storybook/target-size.ts`, after every story |
| NFR-I18N-01 | No text for the player outside the message files | the lint rule `chesson/no-hard-coded-text` and its test, `messages.test.ts` |
| NFR-I18N-04 | Every screen and window has room for texts that are 40% longer | `large-text.stories.svelte` in the test run `storybook:long-texts` |
| NFR-I18N-04 | Every screen is mirrored for text from right to left, and the board and its notation are not | `.storybook/mirrored.ts`, after every story in the light theme and on a touch screen; `board-screen.stories.svelte`, "Divider with text from right to left"; `toast.stories.svelte` |
| FR-APP-06 | Screens without content say what will be there | `app-shell.stories.svelte`, "Screen without content" |
| FR-APP-04 | The palette lists every action on offer, finds it by some of its letters, and does what its button does | `action-center.stories.svelte` |
| FR-APP-05 | The sheet lists every shortcut. The player can change them: [settings.md](settings.md) | `action-center.stories.svelte`, `keys.test.ts`, `catalogue.test.ts` |
| FR-APP-11 | After a restart the window, the divider and the screen are as they were, within 1 px | `board-screen.stories.svelte`, `board-size.test.ts`, `remembered.test.ts`; the restart itself by hand in the real app |
| FR-APP-07 | The jobs panel and its button in the navigation: see [online import](online-import.md) | `jobs.stories.svelte`, `app-shell.stories.svelte` |

## Flow, screens and states

- **Bottom bar** in windows under 600 px wide.
- **Rail**, 64 px, or wider in a language with long words, in other windows: icons with labels, Settings at the bottom.
- **Sidebar**, 224 px, instead of the rail where the board beside it stays as big as beside the rail, and the panel
  keeps at least 320 px, or the width that the player gave it. Short windows, under 480 px tall, always have the rail.

The form depends on the window only, not on the screen that is open, so it doesn't jump between screens.
It is worked out for a board with an evaluation bar beside it, as on Analyze, which needs the most width.
`navigation.ts` works out the board size with the same rule as `BoardScreen.svelte`. The stories compare the two.

Each destination has a colour for its icon, from the art direction. Text stays ink. In high contrast, lines mark the
current screen and the edge of the navigation.

Analyze and Review keep their game while the player looks at another screen. While they are at a task of the day, a strip
above the screen stands in the place of the navigation ([today.md](today.md)).

| Window | Navigation | Board |
| --- | --- | --- |
| 393 × 852 | Bottom bar | 360 |
| 852 × 393 | Rail | 360 |
| 960 × 640 | Rail | 504 |
| 1280 × 820 | Rail | 768 |
| 1920 × 1000 | Sidebar | 952 |

### Texts

Every text that a player reads or hears is in `apps/ui/messages/en.json` ([ADR 0018](../adr/0018-messages.md)).

- One message is one whole sentence or label. A sentence is never put together from pieces, because other languages
  order them differently. Numbers are part of the message, which writes them and picks the plural form by the locale.
- Lists such as `240 games imported, 3 skipped` go through `lib/locale.ts`.
- The rule `chesson/no-hard-coded-text` refuses text in markup, in attributes and in strings that read like words for
  a person. `messages.test.ts` finds messages that nothing uses any more.
- The test run `storybook:long-texts` shows every screen and window with words that are 40% longer and checks that
  nothing is cut off.
- The page's `dir` mirrors the layout, and the app sets it from its language. Class names therefore say start and end
  instead of left and right, which lint checks. After each story the tests turn it around and compare where every box
  and its text are. The direction in Storybook's toolbar shows the same by hand.
- The board, lists of moves, results, shortcuts and PGN have `dir="ltr"`: they read from left to right in every
  language.
- Texts that Rust writes, such as errors, are still English: [#88](https://github.com/Shumini/Chesson/issues/88).

### Commands and shortcuts

`apps/ui/src/lib/actions/catalogue.ts` names every action once: its label, its group, its shortcut and where the
shortcut works. A screen offers the actions it can do while it is open, with `offerActions`. One listener in the root
layout runs them.

- **Command palette**, Mod+K: the actions on offer now, by group, with their shortcuts. An action that can't be
  done now is greyed out. The palette opens on the first one every time.
- **Shortcuts sheet**, `?`: every shortcut of the app, also those of other screens, and the keys of the board.
- The keys decide where a shortcut works (`whereOf` in `keys.ts`), also one that the player chose. A single letter or
  digit, of any alphabet, works only while the board or its panel has the focus, and not where text is typed
  (WCAG 2.1.4). Signs such as `?`, keys such as the arrows, and what text fields do with Mod (Z, Y, the arrows, Home,
  End and the page keys) work outside text fields.
  Everything else with Mod works everywhere. A window or a menu on top keeps all keys to itself.

Mod is Cmd on a Mac and Ctrl on Windows and Linux. The other key does nothing, because on a Mac Ctrl belongs to the
system and to text fields. The app writes the keys as the system's own menus do: ⇧⌘C on a Mac, Ctrl Shift C elsewhere.

At first the shortcuts are these. The arrows, Home and End go through the moves of an analysis.

| Action | Shortcut |
| --- | --- |
| Today, History, Review, Train, Analyze | Mod and 1 to 5 |
| Settings | Mod and , |
| Import games | Mod+O |
| Undo the last change | Mod+Z |
| Save the analysis | Mod+S |
| Copy the position as FEN | Mod+Shift+C |
| Flip the board, turn the engine on or off, show the arrows, show the threat | F, E, A, X |
| In a puzzle: hint, try again, show the solution, next puzzle | T, R, S, P |
| Commands, shortcuts sheet | Mod+K, `?` |

### Right click

In the released app a right click shows the browser's menu only in text fields and on selected text, where it has Cut,
Copy and Paste. Anywhere else it would offer commands such as Reload, which don't belong in an app. The app's own menus
open there too. `pnpm dev` keeps the browser's menu everywhere, for Inspect Element.

### Sizes of controls

| | With a pointer | Main pointer is a finger |
| --- | --- | --- |
| Buttons, inputs, menu items | 36 | 48 |
| A screen's primary button, and what is in its row | 40 | 48 |
| Icon buttons, compact buttons | 28 | 48 |
| Cards of the games list | 96, or 120 with less than 768 px of room | the same |

- The components do this themselves with Tailwind's `pointer-coarse`, which follows the main pointer. A laptop with a
  touch screen and a trackpad keeps the smaller sizes.
- Something that is drawn smaller, such as a checkbox, has an `::after` of the right size around it.
- Controls beside each other are 8 px apart. The rows of a list or a menu, and tabs, touch each other: they share one
  background, and each row fills its target.
- Links in running text are as tall as their line.
- The test measures the visible targets after every story, so a new control can't be too small without failing it. The
  stories run once more as on a touch screen. Stories tagged `pointer`, such as the divider's, don't.

### Text size and density

Settings has both under Display, below the colour theme ([settings.md](settings.md)). They change the app at once and
belong to this computer, so the webview keeps them, like the layout below.

- **Text size**: 100, 110, 125, 150, 175 or 200%, or the same as the system. It sets the root's font size. Every size
  of a control or a gap is in rem, so they grow with the text.
- **The system's text size** comes from Windows' "Text size" setting and from GNOME's on Linux. The webviews enlarge the whole page by it, so the app turns that off (`text_scale.rs`) and applies the
  size itself: otherwise both would add up. macOS has no text size for all apps, so there it is 100%. The app reads
  it when it starts and when its window gets the focus.
- **Density**, with a pointer only: compact makes buttons and inputs 28 px, cards of the games list 72 px, and
  menus and other cards tighter, with gaps of 12 px.
- With large text, buttons and rows of keys wrap, windows scroll, and the list of games scrolls sideways instead of
  squeezing the names.
- A label of the bar or the rail that is held down for half a second shows large, once the text is more than 1.3 times
  the normal size.

### What the app remembers

- **The window**: size, place, maximized and full screen, by `tauri-plugin-window-state` when the window closes. A
  window whose monitor is gone is placed by the system, and one that is bigger than its new monitor is made to fit
  (`main_window.rs`).
- **The screen** that was open last, and **the panel's width** beside the board
  ([board-screen-layout.md](board-screen-layout.md)). The webview's local storage keeps both, so they are there before
  the first screen is drawn. They belong to this computer, so they are not part of the library or a backup.

The divider is our own, not Paneforge: Paneforge shares out percentages of two panes that fill the window, while the
board is a square that grows in steps of 8 px and is centred together with its panel.

## Edge cases

- On keyboards whose keys type something else, such as the number row of French ones or Cyrillic letters, the key's
  place counts.
- With large text the rail, the sidebar and the panel are wider, so the sidebar needs a wider window.

## Out of scope

- Quitting in full screen loses the size that the window had before:
  [#76](https://github.com/Shumini/Chesson/issues/76).
- On a Mac the navigation starts below the standard title bar. Drawing it up to the window's top edge:
  [#72](https://github.com/Shumini/Chesson/issues/72).
- Trying the system's text size on a real Windows desktop: [#79](https://github.com/Shumini/Chesson/issues/79).

## Plan

`apps/ui/src/lib/shell`: `navigation.ts` (destinations, window rule), `AppShell.svelte` and
`EmptyScreen.svelte`. The root layout wraps every route in the shell. New tokens in `app.css`: the five tab colours,
the navigation's sizes and its label size.
