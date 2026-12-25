---
requirements:
  - FR-TAC-05
  - FR-TAC-04
  - FR-TAC-10
  - FR-TAC-12
  - FR-APP-04
  - FR-APP-06
  - FR-ACC-01
  - FR-ACC-02
  - NFR-A11Y-05
  - NFR-USE-06
  - UF-06
---

# Puzzles from the player's own mistakes

A mistake in a reviewed game becomes a puzzle if one other move was clearly the best. The player finds the move that they
missed, and then sees what they played in the game and what was wrong with it. This is the second half of slice 9 of
Phase 1, [#95](https://github.com/Shumini/Chesson/issues/95).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-TAC-05 | Generated puzzles have one solution on a validation set, and ambiguous positions are rejected | `crates/review/tests/own_mistakes.rs`, with Stockfish in CI |
| FR-TAC-05 | Only moves labelled Mistake or Blunder, with a gap of 15 points or more | `crates/analysis/src/puzzle.rs`, `crates/review/src/lib.rs` |
| FR-TAC-05 | Only the player's own mistakes, in games that count | `crates/store/src/mistakes.rs` |
| FR-TAC-12 | Each attempt creates one record with its mode and themes, and leaves the puzzle rating alone | `crates/store/src/mistakes.rs`, `crates/analysis/src/explain.rs`, `apps/desktop/src/training/mistakes.rs` |
| FR-TAC-04, FR-TAC-10 | Hint, Try again and Show solution as in rated puzzles; Analyze opens the position with the engine's line | `apps/desktop/src/training/mistakes.rs`, `mistake-screen.stories.svelte` |
| UF-06, FR-APP-06 | From a reviewed game to the solved puzzle, and what is there before the first one | `tools/e2e/test/review.e2e.ts` in the real app, `mistake-screen.stories.svelte` |
| FR-ACC-01, FR-ACC-02, NFR-A11Y-05, NFR-USE-06 | Moves can be typed, results are announced, text can be twice as large, and all of it fits on a phone | `mistake-screen.stories.svelte`, `large-text.stories.svelte` |

## The rules

[`scoring.md`](../spec/scoring.md#puzzles-from-mistakes) says which mistakes make a puzzle and how that was checked. A
review finds them, and the library keeps where they are.

- **The puzzle begins with the other side's move** before the mistake, and the player has one move to find. The engine's
  line goes on in Analyze, but only its first move is clearly the best one.
- **Only the player's own mistakes** count: in games that name one of the names in their profile, and that aren't
  excluded from the statistics.
- **The order:** first the puzzles that were never tried, those of the newest game first. Then those that were failed,
  and last those that were solved, each beginning with the longest ago. The same one never comes twice in a row, unless
  it is the only one.
- **A position that comes up in several games is one puzzle.** It names the newest of them.
- **A solved puzzle** is one whose last attempt was right at once, without a hint.
- **The puzzle rating stays as it is.** The puzzles have none, and the player has seen the positions before.
- **Themes** come from the explanation of the mistake, if the better move has one: fork, pin, skewer, discovered attack,
  hanging piece, promotion, or a mate and its length. They count in the statistics of the themes.

## Flow, screens and states

"Your mistakes" is the third mode in the menu of Train. It needs no puzzle pack.

| To move | Solved | Wrong move |
| --- | --- | --- |
| ![A position from the player's game](../screenshots/mistake-light.png) | ![What was played in the game, and why it was wrong](../screenshots/mistake-solved-light.png) | ![The same mistake again, in the dark](../screenshots/mistake-wrong-dark.png) |

| State | What the player sees | What they can do |
| --- | --- | --- |
| No reviewed game | What will be here | Choose a game to review |
| Reviewed games, but none names the player | That the app doesn't know who they are | Open their profile |
| No clear mistake | That there is none yet | Choose another game |
| To move | The opponent and the date of the game, and how many are solved | Move on the board or by typing, Hint, Show solution |
| Wrong | That it isn't the best move, but not what was played in the game | Try again, Show solution |
| Over | What they played in the game, what was wrong with it, and the solution | Next puzzle, Analyze, Show in the review |
| All solved | That they come again, beginning with the one solved longest ago | Go on |

![Without a reviewed game](../screenshots/mistake-none-light.png)

On a phone the panel goes under the board:

![On a phone](../screenshots/mistake-phone-light.png)

## Edge cases

- **The game is deleted** or excluded while its puzzle is open: the next one comes when the player returns. A puzzle that
  is over stays to be read.
- **A game is reviewed again:** its puzzles are found again. The attempts belong to the position, so they stay.
- **A review ends while the screen says that there is no puzzle:** the first one appears.
- **The player mates in another way than the engine would:** that is right too.
- **The library can't save an attempt:** the puzzle stays as it was before the move, with the reason.

## Out of scope

- Spaced repetition, a daily plan with due puzzles and a summary of the session: FR-TAC-06 and the rest of UF-06, in
  Phase 2.
- Sending any position of a review to training: FR-REV-16, in Phase 2.

## Plan

- `crates/analysis`: `puzzle.rs` says which mistakes make a puzzle. `SCORING_VERSION` is 6.
- `crates/review`: the closest look, and `Lesson`, a mistake as a puzzle with what there is to say about it.
- `crates/store`: the table `mistakes`, filled with each review. An attempt at one has the position as its puzzle, and no
  rating.
- `apps/desktop`: `training/mistakes.rs`, with the commands `open_mistakes`, `leave_mistakes` and `act_on_mistake`.
- `apps/ui/src/lib/training`: `MistakeScreen` and `NoMistakes`. `SolverScreen` and the class `Solver` are what they share
  with rated puzzles.
