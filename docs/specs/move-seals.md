---
requirements:
  - FR-REV-03
  - FR-REV-04
  - FR-REV-13
  - FR-REV-22
  - FR-UI-03
  - FR-UI-07
  - FR-ACC-03
  - FR-ACC-05
  - FR-ACC-06
  - NFR-SAFE-04
  - UF-03
---

# A seal for every move, and a recap in front of the review

A player who opens a game first sees how it went, in one window: who won, the accuracy and the estimated Elo
of both players, and how many moves of each kind they played. In the review behind it, every move says how
good it was, with a seal of wax. It builds on [the game review](game-review.md) and does
[#116](https://github.com/Shumini/Chesson/issues/116) and [#117](https://github.com/Shumini/Chesson/issues/117).

## Requirements covered

| ID                               | Acceptance criteria this slice meets                                            | Test that proves it                                        |
| -------------------------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| FR-UI-03                         | Every reviewed move has a seal; the kinds are those of `scoring.md`             | Unit tests of `Kind` and of the review, story "Moves"      |
| FR-UI-03, FR-ACC-05              | The seals differ by their signs, and each has a name                            | Story "Kinds", contrast of the signs in `contrast.test.ts` |
| FR-REV-03, FR-REV-13             | Book follows the table that says where a game left theory, and changes no label | Tests of `chesson-analysis` and the desktop app            |
| FR-REV-22                        | The button, Enter and Escape lead to the review                                 | Stories of the recap, end-to-end test                      |
| FR-REV-22                        | It fills in while the engine works, and nobody has to wait                      | Story "Being reviewed"                                     |
| FR-REV-22, FR-REV-04             | No rating after too few moves, and the rating is called an estimate             | Story "Too few moves"                                      |
| FR-REV-22                        | An open review doesn't show it again                                            | Unit test of the review                                    |
| FR-ACC-03                        | Seals are read as words                                                         | Stories "Moves" and "Keyboard only"                        |
| FR-UI-07, FR-ACC-06, NFR-SAFE-04 | The numbers count up once, by the tokens, and not at all with reduced motion     | Story "Brilliant"                                          |

## Flow, screens and states

1. Opening a game shows its review, and the recap in front of it, White on the left:
   - **The result** in two or three words, such as "You won", above the two players.
   - **A column for each player,** with their king, their name and their rating if the game names it. The king of the
     winner stands on gold.
   - **A row for each number:** the accuracy, the estimated Elo, and the ten kinds, from Brilliant to Blunder. The seal
     of the kind stands between the two numbers, so that they can be compared at a glance.
2. **Review** has the focus, so Enter goes on. Escape and a press outside do the same. **All games** leads back.
3. In the review, the seal stands before each move in the list, at the corner of the square on the board, in the graph
   under the pointer, in the counts, and with its name above the explanation.

| State               | What the recap shows                                                                                         |
| ------------------- | ------------------------------------------------------------------------------------------------------------ |
| Reviewed            | Everything. The numbers count up once, in 300 ms                                                              |
| Being reviewed      | A bar with the progress, and the moves of each kind so far. Accuracy and Elo come at the end                 |
| Engine stopped      | What is done, and that the review is not complete. The reason and Try again are in the review                |
| Too few moves       | "Too few moves" instead of an estimated Elo                                                                  |
| Other people's game | Who won, by name                                                                                             |
| No moves            | No recap                                                                                                     |

**The seals** are drawn, not written, so they look the same at every size and in every language. Each has its own wax
colour, sign and edge. The colours are those that players know from other sites, so that they need no key: teal and blue
for the special moves, greens for the good ones, then yellow, orange, light red and red for the bad ones. The shades and
the drawings are our own (C-8). Brilliant and Great have a white ring. Nothing glows or sparkles. Like the pieces they
don't change with the appearance. Every sign has 3:1 or more on its wax, as pictures need, and its name stands beside it
or is there for screen readers.

| Light                                                          | Dark                                               |
| -------------------------------------------------------------- | -------------------------------------------------- |
| ![The recap of a game](../screenshots/recap-light.png)         | ![On a phone](../screenshots/recap-phone-dark.png) |
| ![A seal for every move](../screenshots/seals-moves-light.png) | ![The ten seals](../screenshots/seals-dark.png)   |

## Edge cases

- A dubious move of a known opening keeps its Inaccuracy, Mistake, Miss or Blunder: a critical moment can't be a Book
  move.
- Coming back to a review that is open, for example from Analyze, stays at the move without a recap.
- Leaving with All games before the review was seen: the recap is there the next time.
- Side lines that the player tries have no seals, because the review doesn't judge them. The signs that a PGN brings
  stay.
- A sign of the PGN on a reviewed move, such as `!?`, stands after the move, unless it says the same as the seal.
- `!?` has no kind, so it has no seal.

## Out of scope

- A sound for the seal: only the sounds of FR-UI-08 exist.
- Seals in an exported PGN: it has the classical signs (FR-REV-20).

## Plan

`Kind` in `chesson-analysis` says what is shown, from the label and the theory that `chess-core` knows. The desktop app
passes it on instead of the label. `Seal.svelte` draws it, and `ReviewRecap.svelte` is the window. No table changes.
