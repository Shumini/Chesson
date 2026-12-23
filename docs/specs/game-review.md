---
requirements:
  - FR-REV-01
  - FR-REV-02
  - FR-REV-03
  - FR-REV-04
  - FR-REV-05
  - FR-REV-06
  - FR-REV-08
  - FR-REV-09
  - FR-REV-13
  - FR-REV-19
  - FR-REV-20
  - FR-UI-03
  - FR-UI-04
  - FR-ACC-03
  - FR-ACC-04
  - FR-DB-01
  - FR-APP-07
  - FR-APP-14
  - NFR-PERF-02
  - NFR-FUNC-04
  - NFR-REL-02
  - NFR-REL-06
  - NFR-SAFE-01
  - UF-03
---

# Game review

A player opens a game and sees where it turned: how accurate both sides were, which moves were mistakes, and what would
have been better. The newest games are reviewed by themselves after an import. This is slice 5 of
[#92](https://github.com/Shumini/Chesson/issues/92) and the quick review of UF-03.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-REV-01 | After an import, the 20 newest games show their accuracy; the number can be changed | Job tests with a scripted engine, `background.rs` |
| FR-REV-02, NFR-FUNC-04 | 50 reference games give exactly the stored values at a fixed node count | `crates/review/tests/reference_games.rs`, with Stockfish in CI |
| FR-REV-03 | Labels follow `scoring.md`, Brilliant and Great included; each review names the versions and settings | Tests of `chesson-analysis`, store test. The agreement of NFR-FUNC-02 needs TD-6 ([#36](https://github.com/Shumini/Chesson/issues/36)) |
| FR-REV-04 | The worked examples of `scoring.md` pass | Tests of `chesson-analysis` |
| FR-REV-05 | A click or a key on the graph selects that move; its marks are those of the move list | Stories of the graph and the screen |
| FR-REV-06 | The critical moments are the largest swings | Tests of `chesson-analysis` |
| FR-REV-08 | A switch shows the best move of the side that is not to move | Desktop tests, stories |
| FR-REV-09 | "Back to game" brings back the move and its review | Stories of the screen |
| FR-REV-13 | Names and codes come from the Lichess openings; the move that left them is shown | Tests of `chess-core` |
| FR-REV-19 | A game can be played through with the keyboard alone | Stories of the screen |
| FR-REV-20 | The PGN comes back unchanged; the picture has the theme on the screen | Desktop tests, story of the export |
| FR-UI-03 | The marks are those of `scoring.md`, each with a name | Unit test of the marks, stories |
| FR-UI-04 | No chess symbol of Unicode is drawn; the figurines follow the piece set | Unit test over the interface's texts, stories |
| FR-ACC-03 | "Mistake, best was Bishop takes e5" | Unit tests of the spoken text, stories |
| FR-ACC-04 | 20 positions: every piece once, White first | Unit tests of the description |
| FR-DB-01 | The list shows the opening and the accuracy | Store test, stories |
| FR-APP-14 | A deleted game comes back with its review | Store test |
| NFR-PERF-02 | A game of 40 moves within the budget | `review_benchmark`, see below |
| NFR-REL-02 | A crashed engine is started once more, then the reason is shown beside what is done | Tests of the engine pool |
| NFR-REL-06 | After a restart, no game is reviewed twice | Job test |
| NFR-SAFE-01 | At most a quarter of the memory, and one core stays free | Unit test |

## Flow, screens and states

1. After an import or a sync, a job reviews the newest games that have no review yet, the newest first. The jobs panel
   shows it like any other. Settings say how many games: 20 by default, or none.
2. Pressing a game, anywhere in the app, opens its review. One without a review is reviewed at once, before all others.
   The board can be used meanwhile, and the graph grows with each position.
3. Beside the board are, from top to bottom:
   - **Summary:** the result, the accuracy and the estimated rating of both players, how many moves of each kind they
     played, the opening and the move that left it.
   - **Graph:** White's chance to win after each move. Mistakes are marked, and lines show where the middlegame and the
     endgame begin. A press or the arrow keys go to a move.
   - **Critical moments:** up to five, the largest first.
   - **Moves,** with the marks `!!`, `!`, `?!`, `?` and `??`.
4. At a move, the board shows its mark and two arrows: the move that was played and the better one. A line above the
   moves says it in words, with the engine's best lines.
5. A move on the board that wasn't played begins a side line. The live engine thinks about it, and **Back to game**
   returns to the move where the player left.
6. The menu copies the PGN with the marks and evaluations or the FEN, saves the board as PNG or SVG, and opens the game
   in Analyze.

| State | What the screen shows |
| --- | --- |
| No game open | The games list, as before |
| Being reviewed | The board and the moves, a bar with the progress, and what is known so far |
| Reviewed | Everything |
| Engine stopped | What is done, "The engine stopped", the reason and Try again (E1) |
| Nothing to review | A game without moves says so |
| Gone | A game that was deleted leads back to the list |

**Keys.** Left and right for moves, up and down for side lines, Home and End for the start and the end, N for the next
mistake, Enter on a moment opens it.

## The review

**What the engine does.** `chesson-engine` keeps a pool of Stockfish processes with one thread each: as many as there
are cores but one, at most eight, and only as many as fit into a quarter of the memory. Each position is searched on its
own, from an empty hash table, with three lines and a fixed number of nodes. So a review is the same on every computer
and in every order (NFR-FUNC-04), which one search with many threads never is. While the live engine thinks, the
reviews in the background keep to one process.

**What comes of it.** `chesson-analysis` turns the lines into labels, accuracy, rating, phases and moments, by
[`scoring.md`](../spec/scoring.md). It reads no file and starts no program.

**What is stored.** One row for each review and one for each position (ADR 0022).

**Node count.** See `scoring.md`, "What the engine is asked".

## Edge cases

- A game that got more moves, such as a daily game, loses its review and gets a new one.
- A game that starts from its own position has an opening only if it reaches a known one.
- The game itself can't be changed in the review: its moves can't be deleted, and no side line can take their place.
- A saved analysis opens in Analyze, not here.
- Both players may have moved less than ten times. Then there is no estimated rating.

## Out of scope

- Explanations in words (FR-REV-07, FR-REV-21): slice 6. The moments have room for them.
- The deep pass and reviewing many games at once (FR-REV-10, FR-REV-11), and less work on a hot computer: slice 7.
- The player's repertoire (FR-REV-13, second half) comes with repertoires (FR-OPN-01).
- Marking reviews that an older version made (FR-REV-17): Phase 2. The versions are stored from the start.

## Plan

1. **Rules:** openings, exchanges and phases in `chess-core`; labels, rating and moments in `chesson-analysis`; tables.
2. **Engine and job:** the pool, `crates/review`, the job, the commands.
3. **Screen:** summary, graph, moments, moves, keys, spoken text.
4. **Around it:** opening and accuracy in the games list, exports, figurines, the description of a position.
