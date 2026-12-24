# ADR 0004: Chessground draws the board, our own layer keeps it accessible

Date: 2026-12-17. Status: accepted.

## Context

The phase 0 board was a hand-built grid of buttons. It was keyboard-playable, but drag and drop, touch,
animation, resizing and arrows were all ours to write and maintain, and engine arrows are next.
The board is the most used element of the app, and CLAUDE.md requires that it stays playable by keyboard
and announces moves to screen readers.

## Decision

- Draw the board with chessground (`@lichess-org/chessground`), the board Lichess runs on web and mobile.
  It is GPL-3.0-or-later (compatible with ADR 0002), has no dependencies and holds no chess rules.
- Wrap it in `apps/ui/src/lib/board/Chessboard.svelte`. The wrapper creates chessground once, changes it
  only through `set()` when props change, and destroys it on unmount.
- Rust stays the only authority on rules. Legal moves from `legalMoves` become chessground's
  `movable.dests`; every move goes to `playMove`; once the app has answered, the board is reset to the FEN
  the app passes in, so a rejected move snaps back. Promotion choices come from Rust's move list.
- Accessibility is our own layer on top of chessground:
  - chessground's DOM is `aria-hidden`; a transparent 8x8 ARIA grid lies over it, one focusable cell per
    square, with a roving tabindex (arrows, Home and End, Ctrl+Home and Ctrl+End);
  - Enter or Space picks up and drops pieces through chessground's own `selectSquare`, so keyboard and
    pointer moves share one code path and the same selection and legal-move highlights;
  - cells read as "e4, white knight, legal move"; a live region reports selections, and the page announces
    each move from Rust's SAN in words ("knight takes e5, check");
  - the keyboard-focused square gets a two-tone focus ring on its grid cell, drawn above the pieces;
    the contrast test checks it against both square colours in every theme;
  - promotion choices lie on the promotion file, from the promotion square into the board
    (`PromotionPicker.svelte`, amended 2026-12-22, see `docs/specs/promotion-chooser.md`). They form a modal dialog:
    the focus stays inside, and Escape or a press anywhere else cancels. It is not a native `<dialog>`, because the
    browser's top layer cannot be placed against a square of the board;
  - a labelled text field takes moves in SAN or UCI.
- Arrows and circles are our own SVG (`BoardArrows.svelte`, `arrow-shape.ts`, amended 2026-12-23). Chessground still
  follows the mouse and keeps the list of what the player has drawn, with its layer switched off
  (`drawable.visible: false`). Its own arrows are straight for a knight, and end in a sharp SVG marker that can't be
  shaped, and that shows through where it overlaps a see-through line.
- Theme through the board tokens of the design system (ADR 0003): `--board-light`, `--board-dark`,
  `--board-highlight`, `--board-hint`, `--board-check`, `--board-focus` and `--board-focus-ring`,
  defined in all four themes in `apps/ui/src/app.css`. The promotion chooser has the colour of a light square.
  Pieces are Chesson Regular (amended 2026-12-20, see ADR 0003 and `docs/specs/visual-identity.md`), with
  cburnett as the alternative set. Animation is off under `prefers-reduced-motion`.

## Alternatives considered

- **Keep our own board and add SVG arrows.** Full control, but we would keep re-implementing drag
  thresholds, touch handling, animation, resizing and arrow drawing that chessground already has.
- **cm-chessboard.** MIT, SVG-based, with its own accessibility extension. Smaller user base than
  chessground, and its arrows and interaction differ from the Lichess conventions our users know.
- **chessboard.js.** MIT and simple, but depends on jQuery and has had no release since 2019.

## Consequences

- Chessground 10.2.0 and later declare `engines` of Node 24 and pnpm 12. The toolchain moved to both
  (ADR 0007), so chessground follows its releases again, subject to the 3-day `minimumReleaseAge`.
- One line of chessground is patched (`patches/@lichess-org__chessground.patch`, added 2026-12-24): on a slow computer the
  first picture of a slide showed the piece far off the board. The patch goes when chessground has the correction
  ([#130](https://github.com/Shumini/Chesson/issues/130)).
- Chessground's own `viewOnly` option cannot change after creation, so the `viewOnly` prop disables
  moves through `movable.color` instead; arrows can still be drawn.
- Chessground's CSS is not in a cascade layer, so Tailwind utilities cannot override it. Board styles
  live in `apps/ui/src/lib/board/*.css`, with selectors that start at the wrapper's `data-slot="chessboard"`
  and outrank chessground's.
- Chessground has no accessibility support of its own, so the grid, labels and announcements are ours to
  keep correct whenever the board gains features.
