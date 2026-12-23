---
requirements: [C-9, NFR-USE-06, NFR-USE-05, NFR-A11Y-06, FR-APP-01, FR-APP-09, FR-APP-11, FR-ACC-06, NFR-A11Y-05, UF-03]
---

# Board screen layout and the approved layout rules

The art direction's layout rules, approved on 22 December 2026, decide how big the board is in every window.
This slice does two things:

- It records the nine approved requirement changes (version 1.1 of the requirements).
- It gives every board screen one layout: the board is the largest whole-pixel square that fits, beside a panel of
  320 to 560 px or above one.

Today the analysis board uses it. Review and Train will use the same component.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| C-9 | The board is the largest square that fits beside a panel of 320 to 560 px; the surface is a multiple of 8 px | `board-screen.stories.svelte` |
| NFR-USE-06 | Desktop windows from 960 × 640; a phone turned sideways (short window, panel at least 240 px); tablets in both orientations with no separate layout | `board-screen.stories.svelte` |
| UF-03 | Step 1: the board is the largest square that fits (Review will use this component) | `board-screen.stories.svelte` |
| NFR-USE-05, NFR-A11Y-05, NFR-A11Y-06, FR-APP-01, FR-APP-09, FR-ACC-06 | Requirement text only in this slice | Later slices, below |

## Flow, screens and states

The layout follows its own box, not the device. So it works the same in any window, split screen or story.

- **Landscape box: board beside the panel.**
  - The board is `min(height, width − 24 − panel minimum)`, after margins, rounded down to a multiple of 8. The board
    has no frame, so the squares fill all of it.
  - The panel takes 320 to 560 px.
  - Width past that goes to the margins, so the pair stays centred.
- **Portrait box: board on top, the panel under it.**
  - The panel is at least 320 px tall and grows with its content. This doesn't grow with the text.
  - The panel is as wide as the board, or wider where large text makes it need more.
  - The screen then scrolls.
- **Margins.** 16 px in boxes under 600 px wide or 480 px tall, and 24 px otherwise, as on every other screen. The
  gap between board and panel is 24 px.
- **Short windows** (under 480 px tall, such as phones held sideways): the panel may shrink to 240 px. Content that
  does not fit scrolls.
- **Divider (landscape, with a pointer).** The player drags the divider in the gap to make the panel 320 to 560 px
  wide, and the board takes the largest size that is left. The board never gets narrower than 240 px.
  - Keys: left and right arrows move it by 16 px, Home gives the widest panel and End the narrowest.
  - Enter or a double-click goes back to the automatic layout.
  - The width is remembered (FR-APP-11). A smaller window narrows the panel for as long as it has to, and the chosen
    width comes back with the room. Portrait boxes and touch screens have no divider.
- **Evaluation bar** (Review and Analyze). It takes 32 px from the board's column: 24 px for the bar and a gap of 8 px.
  On phones it lies across the top instead, 8 px high.
- **Text size.** The panel limits are in rem, so they grow with the text, but only up to 1.5 times (480 to
  840 px).

Reference boards, without navigation or an eval bar:

| Window | Board | Panel |
| --- | --- | --- |
| 960 × 640 | 568 | 320 |
| 1280 × 640 | 592 | 560 |
| 1470 × 920 | 872 | 526 |
| 2560 × 1360 | 1312 | 560 |
| 820 × 1180 (portrait) | 768 | under it |
| 852 × 393 | 360 | 436 |

## Edge cases

- **A square box.** Both arrangements give the same board. Landscape wins the tie.
- **The panel's content is taller than the board beside it.** The card keeps its content's minimum height, so
  nothing overlaps. The pair is then as tall as the panel, and the screen scrolls where it doesn't fit, as with large
  text in a small window.

## Out of scope

- The phone portrait layout: a full-width board with no frame, a 48 px move strip and the action row. Tracked in
  [#16](https://github.com/Shumini/Chesson/issues/16), Phase 3.
- Navigation (FR-APP-01): see [app-shell.md](app-shell.md). It takes its width or height out of the box this
  component lays out.
- Text size and density (FR-APP-09), and target sizes (NFR-A11Y-06): see [app-shell.md](app-shell.md).

## Plan

- `docs/requirements/requirements.md` and `CHANGELOG.md`: the nine approved changes, as version 1.1.
- `apps/ui/src/lib/layout/BoardScreen.svelte`: the layout, with `board` and `panel` snippets and the two
  landmarks.
- `apps/ui/src/app.css`: panel tokens `--width-panel-min`, `--width-panel-max` and `--width-panel-min-short`. They
  replace the fixed 3/5 board column (`board-panel`) and `--size-board`.
- `apps/ui/src/routes/analyze/+page.svelte`: the analysis board uses `BoardScreen`.
