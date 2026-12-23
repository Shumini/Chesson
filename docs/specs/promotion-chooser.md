---
requirements: [FR-UI-02, FR-APP-16, FR-UI-07, FR-ACC-02, NFR-A11Y-01, NFR-A11Y-02]
---

# Promotion chooser on the board

Issue: [#93](https://github.com/Shumini/Chesson/issues/93).

When a pawn reaches the last rank, the pieces it can become appear on the board, on the promotion file, starting on
the promotion square. The player's eyes and pointer are already there. Until now a dialog opened in the middle of
the window, away from the pawn, with a scrim over the whole board. Players know this behaviour from other chess
sites; only the behaviour is taken from them, the look is Chesson's own.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-16 | Promotion offers the queen first | `moves.test.ts`, "Promotion" stories in `chessboard.stories.svelte` |
| FR-UI-02 | The chooser covers four squares of the promotion file and nothing else | "Promotion chooser" stories |
| FR-UI-07 | It appears at once, so there is no motion to reduce | inspection |
| FR-ACC-02, NFR-A11Y-02 | A promotion can be chosen and cancelled by keyboard; Escape cancels | "Promotion chosen from the keyboard", "Promotion cancelled" |
| NFR-A11Y-01 | Names, roles and contrast pass axe in all four appearances | every "Promotion" story |

FR-UI-02 allows the chooser on at most four squares of the promotion file from version 1.4 of the requirements, which
the project owner decided on 22 December 2026 ("Small, on the pawn's column").

## Flow, screens and states

- **Open.** The pawn stands on the promotion square. The choices lie one per square from there into the board: queen,
  knight, rook, bishop. At the top of the screen they run down, at the bottom they run up, so the queen is always on
  the promotion square, for both colours and on a flipped board.
- **Choose.** Click or tap a piece, or press Enter or Space on it. The queen has the focus at first. Up and down
  follow the screen, Tab goes round, and the focus never leaves the choices.
- **Cancel.** Escape, or a press anywhere else, puts the pawn back and announces it. On the board the press goes on
  to the square, so pressing another piece picks it up. Outside the board it only cancels: Undo would otherwise also
  take back the move before.
- **Look.** The chooser has the board theme's light-square colour in every appearance, because both sides' pieces read
  well on a light square, and an outline in the deep tone of its dark squares. The outline lies inside the chooser, so
  it is whole at the edges of the board too. It appears at once, without animation.

## Edge cases

- Promotion by capture, also on the a-file and h-file: the choices are on the file of the capture.
- A new position while choosing, such as an undo: the chooser closes and nothing is played.
- Undo, Reset or Flip while choosing: the first press only cancels. Their shortcuts wait until the choice is made.
- After choosing or cancelling, the keyboard focus returns to the square it was on.
- Small boards: the choices are as large as the squares. On a phone 360 px wide that is 43 px, under the 48 px of
  NFR-A11Y-06, because four choices of 48 px do not fit on four such squares (FR-UI-02). The squares themselves have
  the same limit. `target-size.ts` asks for 48 px or a full square, whichever is smaller.

## Out of scope

- A setting that always promotes to a queen: no requirement asks for it.

## Plan

- `apps/ui/src/lib/board/PromotionPicker.svelte`: the chooser. `Chessboard.svelte` shows it and plays the choice.
- `moves.ts`: the order of the choices. `chessboard.css`: the choices share the squares' focus ring.
- ADR 0004: the chooser replaces the native dialog.
