# ADR 0003: shadcn-svelte on Bits UI, Tailwind tokens, class lint and Storybook

Date: 2026-12-17. Status: accepted. Amended 2026-12-20: the token values follow the approved art direction. Amended
2026-12-22: the board has no frame (see the amendments below).

## Context

Chesson needs accessible dialogs, menus, tooltips, tabs and a command palette, one visual
language in light, dark and high-contrast themes, and guard rails that keep every contributor on
it. The UI runs offline in Tauri's webview under a strict content security policy.

## Decision

- **Components:** shadcn-svelte 1.8 (vega style, Lucide icons), copied into
  `apps/ui/src/lib/components/ui/` and built on Bits UI 2 for behaviour, focus management and
  ARIA. The copied files are our code: we adapt them to the tokens and fix them.
- **Tokens:** `apps/ui/src/app.css` is the only source. Tailwind 4 `@theme` replaces the default
  scales: spacing in 4 px steps (1, 2, 3, 4, 6, 8, 12, 16), six type sizes (12 to 32 px) with
  line heights, weights 400/500/600/700, Inter Variable bundled through Fontsource, radii 6/10/16 px
  and full, four elevation levels, motion 80/120/150/200/300 ms ease-out with reduced motion respected. Colours are semantic
  OKLCH variables under shadcn's names plus chess tokens (`move-*`, `eval-*`, `board-*`), defined
  for light, dark (`.dark`) and high contrast (`[data-contrast='more']`, light and dark).
- **Themes** follow the OS: mode-watcher sets `.dark`, a `prefers-contrast: more` hook sets
  `data-contrast`. An in-app setting can come later.
- **Enforcement:** the default palette and the spacing multiplier are removed, so off-scale
  classes are never generated. `eslint-plugin-better-tailwindcss` (ESLint runs only this plugin;
  oxlint stays the main linter) fails on unknown, conflicting, duplicate and deprecated classes,
  arbitrary values and off-scale durations. A Vitest test checks the WCAG contrast of the token
  pairs in every theme (4.5:1 text and 3:1 UI; 7:1 and 4.5:1 in high contrast).
- **Storybook 11** with Svelte CSF shows every component state and the tokens. The Vitest addon
  runs each story in Chromium once per theme with axe; any violation fails CI.

## Alternatives considered

- **Skeleton:** a complete Svelte design system with its own theme format. Restyling it to our
  tokens and auditing its markup would cost more than owning shadcn-svelte's small files, and our
  look would follow its releases.
- **Melt UI directly:** headless builders with full control, but we would write and maintain all
  markup and styles. Bits UI comes from the same ecosystem and shadcn-svelte adds styled,
  accessible defaults on top.
- **Hand-rolled components:** no dependencies, but focus trapping, typeahead, portals and the ARIA
  patterns for dialogs, menus and comboboxes are easy to get wrong and costly to test.

## Consequences

- Component updates come through the shadcn-svelte CLI (`apps/ui/components.json`) and need
  re-adapting to the tokens; the class lint shows what to change.
- A design that needs a new size or colour changes `app.css` in review, never a one-off class.
- Every file under `apps/ui/src` is under the class lint, the board and the analysis page included.
  Board CSS that chessground's unlayered styles force out of Tailwind (`src/lib/board/*.css`) reads
  the `board-*` colour tokens and the type tokens as CSS variables.
- Storybook tests need Chromium: CI installs Playwright's, locally `CHROME_PATH` can point at an
  installed Chrome.
- New runtime libraries are MIT, ISC or Apache-2.0 and Inter is OFL-1.1, all in `THIRD_PARTY.md`.

## Amendment, 2026-12-20: the approved art direction

The Phase 0 values were placeholders. The owner approved the art direction (the Scoresheet direction made brighter,
[art direction page](https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ)) and the Chesson Regular piece set, and the
tokens now follow it. The structure above is unchanged; the scales change as follows.

- **Colour.** Warm paper surfaces and warm ink instead of blue-grey; one green primary (`#17843f` light, `#51bf68`
  dark) with a darker lip for the pressed-key look. Dark mode is a warm dark ramp whose surfaces get lighter per level.
  High contrast keeps its own light and dark sets.
- **Radii.** 6 px for chips and inputs (`rounded-sm`), 10 px for buttons, tabs, menus and the board (`rounded-md`),
  16 px for cards and dialogs (`rounded-lg`), full for badges and toggles. This replaces 4/8/12 px for a friendlier feel.
- **Elevation.** Four levels (`shadow-1` to `shadow-4`) in layered shadows tinted with the paper's brown, never grey or
  black, plus a faint top rim in dark mode: 1 for chips, inputs and small tiles, 2 for cards and panels, 3 for the board,
  popovers and menus, 4 for dialogs. Cards have no border; hairlines stay for dividers inside a card. Two more shadows
  draw the button lips (`shadow-lip-primary`, `shadow-lip-secondary`) and their pressed states.
- **Weight.** 700 joins 400/500/600, for buttons and large numbers only.
- **Motion.** 80 ms for a button press and 150 ms for piece moves join 120/200/300 ms; the lint allows only these.
  The drag lift (90 ms, `--duration-lift`) is a CSS variable for the board's piece shadows only; it has no
  utility class.
- **Board.** Six board themes (`[data-board]`), each a set of square, coordinate, edge and cast-shadow tokens, and the
  high-contrast appearance always uses the High contrast board. Piece palettes are baked into the piece SVGs, which
  are generated from `design/pieces/chesson-regular/`.

Not added yet: Source Serif 4 (decision 2) and the move-quality badge colours (decision 5). Their art decisions were
settled on 22 December 2026; each arrives with the screens that use it. The tab colours came with the navigation.

## Amendment, 2026-12-22: a board without a frame

The board had a 4 px frame in a deep tone of its squares, with 10 px corners around square ones, on elevation 3. The
corners didn't match, and the dark line drew more attention than the position. Now:

- The squares go right to the edge. The board has 6 px corners (`rounded-sm`), a hairline in the border colour, and
  elevation 2, the same as the panel beside it. `--board-edge` is gone.
- Screens share one margin: 24 px, or 16 px on phones. Board screens had 32 px from 1600 px wide, which made the board
  smaller for no gain.
- The sidebar is 224 px wide instead of 256 px, so that more windows have room for it beside the largest board.

## Amendment, 2026-12-23: games as cards in the colour of their result

The games list was a table on one card, with a small sign for a win, a loss or a draw. Players found it hard to read and
dull. Now every game is a card of its own, tinted green, red or grey as a whole. Each theme has three tokens per result:
`--outcome-won`, its `-lip` and its `-ink`, and the same for `lost` and `drawn`. They are for results of games only. The
word always stands with the colour. A tint covers much more area than a badge, so the tints are pale in the light theme
and deep in the dark one, and the strong colours stay with the buttons and the board.
