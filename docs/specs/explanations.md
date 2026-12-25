---
requirements:
  - FR-REV-07
  - FR-REV-21
  - FR-UI-04
  - FR-ACC-03
  - NFR-FUNC-05
  - NFR-I18N-01
  - UF-03
---

# Mistakes in words

A player who made a mistake reads what was wrong with it: "Allows Nxe3, a discovered attack on the queen by the bishop
on e6 that wins material." Marks and numbers say that a move was bad, and this says why. It is slice 6 of
[#92](https://github.com/Shumini/Chesson/issues/92) and builds on [the game review](game-review.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-REV-07 | Every template has tests | `explain.test.ts` for the sentences, unit tests of `explain.rs` for when each is true |
| FR-REV-07 | Each claim is backed by a motif or an engine line | Property test over 400 random games (`crates/analysis/tests/explanations/random.rs`) |
| FR-REV-21 | Precision and recall of 90% or more for each motif of TD-7 | `crates/analysis/tests/explanations/puzzles.rs`, with 1,967 puzzles |
| FR-REV-21 | Each record stores type, pieces, squares, side and outcome | Store test of the table `motifs` |
| FR-UI-04 | Moves in a sentence are figurines too | Unit test and stories of the sentences |
| FR-ACC-03 | A screen reader says the explanation with the move | Story "Keyboard only", unit test |
| NFR-FUNC-05 | No explanation contradicts the engine | The claims are checked in the puzzles and the random games. The content review of 200 explanations is left to [#118](https://github.com/Shumini/Chesson/issues/118) |
| UF-03 | Each critical moment has its mark and one line; a click shows the arrows and the whole explanation | Story "Mistakes in words" |

FR-REV-21 also says that the records feed the reports (FR-RPT-05) and the puzzle themes. They are stored for them from
now on, and those slices read them.

## Flow, screens and states

1. When a game is reviewed, each move is searched for forks, pins, skewers, hanging pieces, discovered attacks and mate
   threats. What each player found, missed and allowed is stored with the review.
2. At an Inaccuracy, a Mistake, a Miss or a Blunder, the review says in one or two sentences what was wrong, below
   "Better was". There is always room for three lines, so that the rest of the panel stays where it is from move to
   move.
3. Each critical moment says the same in a few words: "Allows a fork", "Loses the knight", "Misses mate in 3". Where
   nothing is won or lost, it says how the player stands: "Gives the advantage away". There is no percentage in any of
   them: it says nothing to most players.
4. A screen reader hears the sentence after the move and its label.

| State | What the screen shows |
| --- | --- |
| Inaccuracy, Mistake, Miss, Blunder | The explanation. [`tactics.md`](../spec/tactics.md) says which one |
| Any other move, start position, side line | Nothing in its place |
| Being reviewed | The explanations of the moves that are done |

| Light | Dark |
| --- | --- |
| ![A blunder in words](../screenshots/explanation-light.png) | ![Another mistake, in the smallest window](../screenshots/explanation-small-dark.png) |
| ![The sentences about tactics](../screenshots/explanations-tactics-light.png) | ![The other sentences](../screenshots/explanations-others-dark.png) |

## Edge cases

- A move can lose a piece and be right, because the engine gets something else for it. Such a piece is not named.
- The engine's line can end in the middle of an exchange. What isn't settled isn't told.
- A piece can be won and come back later in the line. Then nothing was won, and the review says how the player
  stands.
- Two rooks or two knights get their squares, so that it is clear which is meant.
- Castling can bring about a pin or a skewer. Then the sentence names the rook.
- The last move of a game can be a stalemate. That is said first.

## Out of scope

- Why a quiet move is weak (king safety, pawn structure): not asked for. The review says how the player stood before and
  how they stand now.
- Themes of puzzles from the player's own mistakes: slice 9 ([#95](https://github.com/Shumini/Chesson/issues/95)).
- Sentences that can be translated: they are put together from parts, which works in English only. Before the first
  translation ([#122](https://github.com/Shumini/Chesson/issues/122)).
- Practising the critical moments again: UF-03, step 5, with the puzzles.

## Plan

- `chess-core`: the tactics of a move, and what a line of moves takes.
- `analysis`: which of them explains the mistake. `docs/spec/tactics.md` has the rules.
- `store`: the table `motifs`. `review`: works both out when a game is saved or opened.
- `apps/desktop`: the explanation goes to the page as data. `apps/ui`: the sentences.

The explanations themselves are not stored. They follow from the stored lines in a millisecond or two for a game, and
a better sentence then reaches old reviews too.
