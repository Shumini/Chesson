---
requirements: [FR-UI-01, FR-UI-05, FR-UI-06, FR-UI-07, FR-UI-10, FR-ACC-02, FR-ACC-05, FR-ACC-06, NFR-USE-03, NFR-A11Y-01, NFR-A11Y-02, NFR-LEG-02, NFR-PERF-03]
---

# Visual identity: Chesson Regular pieces, boards and tokens

Brings the approved art direction (the Scoresheet direction made brighter, thirteenth issue,
[art direction page](https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ)) into the app for every player: Chesson's own
piece set in three palettes, six flat boards, and warm paper surfaces with one green for primary actions, four
elevation levels and friendlier corners. It replaces the Phase 0 placeholder look (blue-grey surfaces, Lichess-brown
squares, cburnett pieces) and closes [#25](https://github.com/Shumini/Chesson/issues/25). The hand-off is
`design/pieces/chesson-regular/README.md`.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-UI-01 | Six boards, Tournament by default; squares 2.3:1 to 3.2:1 apart (High contrast 4.5:1), chroma at most 0.11; coordinates 3:1 on plain and highlighted squares (4.5:1 in high contrast); ringed highlights in High contrast | `contrast.test.ts`, board stories |
| FR-UI-05 | Chesson Regular by default in three palettes; cast shadow tinted per square; lifted pose while dragging; two optical sizes; no filter or box-shadow on pieces; cburnett stays as an option | `pieces.test.ts`, board stories, `pieces.stories.svelte` |
| FR-UI-06 | Google Sans Flex with rounded ends is the typeface; figures have one width wherever numbers update. Source Serif 4 is out of scope here | inspection, tokens story |
| FR-UI-07 | Piece moves glide in 150 ms from the motion tokens; durations come from tokens only | lint, `Chessboard` story |
| FR-UI-10 | Diagram is not a screen theme (export lands in Phase 2) | inspection |
| FR-ACC-02, NFR-A11Y-02 | Keyboard focus stays visible at 3:1 on every board | `contrast.test.ts` |
| FR-ACC-05 | High contrast highlights differ by a ring, not by colour alone | `contrast.test.ts`, story |
| FR-ACC-06 | Reduced motion keeps every new transition at 0 | existing reduced-motion rule, story |
| NFR-USE-03 | Radii 6, 10, 16 px and full, four flat shadows, the edges of big controls, weight 700 and the durations are tokens; lint passes | `pnpm lint` |
| NFR-A11Y-01 | Every text and UI pair passes in all four appearances; axe is clean in every story | `contrast.test.ts`, Storybook tests |
| NFR-LEG-02 | Our art is listed with its licence; no NonCommercial set ships | `THIRD_PARTY.md`, `pieces.test.ts` |
| NFR-PERF-03 | Pieces are static SVG backgrounds and masks with no filters, so dragging and animation cost no more than cburnett | inspection; measured in Phase 1 |

## Flow, screens and states

- **Board.** `Chessboard` takes `board` (`tournament`, `maple`, `lagoon`, `heather`, `stone`, `contrast`),
  `pieceSet` (`chesson-regular`, `cburnett`) and `palette` (`ivory-walnut`, `pearl-graphite`, `cream-burgundy`).
  The defaults are Tournament, Chesson Regular and Ivory and walnut. The high-contrast appearance always shows the
  High contrast board.
- **Edge.** The squares go right to the edge of the board: no frame, 6 px corners, a hairline in the border colour that
  keeps light squares apart from a light page, and elevation 2, like the panel beside it. A highlighted corner square
  follows the corner. The board snaps to a multiple of 8 px so every square is a whole pixel.
- **Squares.** Last move: yellow at 55%. Selected: yellow at 80%. In High contrast both also get a 3 px ink ring.
  Legal moves are dots, captures are rings (solid ink at 3:1 or more in High contrast), check is a flat red tint, and squares do not tint on hover.
- **Pieces.** Each piece is a baked SVG per palette. Its cast shadow is a mask of the piece's silhouette, filled with
  the board's light-square or dark-square shadow tint for the square the piece stands on. While dragged it crossfades
  in 90 ms to the lifted shadow, which sits further off. The ghost left on the origin square has no shadow.
- **Small pieces.** Squares of 32 px and less take the small size of Chesson Regular: a heavier outline, no lines inside,
  one highlight, no cast shadow, and a queen and king that can be told apart at 24 px. Each piece's file holds both sizes
  and picks one by the width it is shown at, so every place that shows a piece gets the right one.
- **Coordinates.** In the left corners: ranks at the top of the a-file squares, files at the bottom of the first rank,
  in the other square's tone. On dark squares a halo in the board's edge tone keeps them readable under a highlight.
- **Surfaces.** Warm paper page, white cards without a border, dark mode on the warm dark ramp. Shadows are flat: one
  each, down and to the right like those of the pieces, and further away for popovers and dialogs.
- **Controls.** Buttons, the choices of boards and pieces, cards of games and the current screen in the navigation have a
  flat face on a darker edge, and sink 2 px when pressed. Everything smaller stays flat.
- **Seals.** The kinds of moves are seals of wax ([`move-seals.md`](move-seals.md)), drawn like the pieces: flat shapes, no
  gradients or blur, the light from the left. They are the strongest colours on a screen.
- **Empty screens.** Today and Train show three pieces on a strip of the board above their text.

## Edge cases

- Small boards (under 480 px): coordinates keep the `text-xs` floor, which would push them into the pieces, so
  smaller boards hide them.
- A piece moving between squares takes its new square's shadow tint when the move starts.
- cburnett has no cast shadow; it is shown as drawn.

## Out of scope

- Settings to choose board, piece set and palette (FR-APP-09): [settings.md](settings.md).
- Figurines (FR-UI-04) and the seals of moves (FR-UI-03), Source Serif 4 (FR-UI-06):
  their own slices. Their art decisions were settled on 22 December 2026.
- Diagram export (FR-UI-10): Phase 2.
- The colours of the arrows and circles that the player draws: they keep chessground's defaults. The engine's arrows
  have their own colours (`BRUSHES` in `apps/ui/src/lib/board/theme.ts`, [Analyze](analyze.md)).

## Plan

- `design/pieces/chesson-regular/`: the hand-off folder, its source and an export step that writes the app's piece
  files to `apps/ui/static/pieces/chesson-regular/`. Its licence sits in `design/LICENSE.md`.
- `apps/ui/src/app.css`: colour, board, radius, elevation, weight and motion tokens in all four appearances.
- `apps/ui/src/lib/board/`: board themes, piece CSS, square tone tracking and the board's edge.
- Components: radii and elevation levels, the primary button lip, cards without borders.
- ADR 0003 records the new token scales.
