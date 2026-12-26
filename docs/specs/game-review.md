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
  - FR-REV-23
  - FR-REV-24
  - FR-REV-25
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
| FR-REV-02 | One line for every position, three before a mistake, and two where a move may be the only good one | `crates/review/src/lib.rs`, tests of `chesson-analysis` and of the engine pool |
| FR-REV-03 | Labels follow `scoring.md`, Brilliant and Great included; each review names the versions and settings | Tests of `chesson-analysis`, store test. The agreement of NFR-FUNC-02 needs TD-6 ([#36](https://github.com/Shumini/Chesson/issues/36)) |
| FR-REV-04 | The worked examples of `scoring.md` pass | Tests of `chesson-analysis` |
| FR-REV-05 | A click or a key on the graph selects that move; its marks are those of the move list | Stories of the graph and the screen |
| FR-REV-06 | The critical moments are the largest swings | Tests of `chesson-analysis` |
| FR-REV-08 | A switch shows the best move of the side that is not to move | Desktop tests, stories |
| FR-REV-09 | "Back to game" brings back the move and its review | Stories of the screen |
| FR-REV-13 | Names and codes come from the Lichess openings; the move that left them is shown | Tests of `chess-core` |
| FR-REV-19 | A game can be played through with the keyboard alone | Stories of the screen |
| FR-REV-20 | The PGN comes back unchanged; the picture has the theme on the screen | Desktop tests, story of the export |
| FR-REV-23 | The best move goes on the board with its seal and its line, and the same button leads back | Story "Best move", unit tests of the review |
| FR-REV-24 | The arrow of the answer and the marks on what it goes for match the explanation; a button and a key hide all arrows, and the app remembers it | Unit tests of the arrows, stories "Threat" and "Hidden arrows", end-to-end test |
| FR-REV-25 | The last review is on the Review tab, also after a restart and without its recap; History leads back to it; a deleted game is neither | Tests of the store and the desktop, unit tests of the review, stories "Way back to the last review" and "No game reviewed yet", end-to-end test |
| FR-UI-03 | Every move has the seal of its kind, by `scoring.md`: [`move-seals.md`](move-seals.md) | Unit tests of the kinds, stories |
| FR-UI-04 | No chess symbol of Unicode is drawn; the figurines follow the piece set | Unit test over the interface's texts, stories |
| FR-ACC-03 | "Mistake, best was Bishop takes e5" | Unit tests of the spoken text, stories |
| FR-ACC-04 | 20 positions: every piece once, White first | Unit tests of the description |
| FR-DB-01 | The list shows the opening and the accuracy | Store test, stories |
| FR-APP-14 | A deleted game comes back with its review | Store test |
| NFR-PERF-02 | A game of 40 moves within the budget on 4 cores. 8 cores are left to [#91](https://github.com/Shumini/Chesson/issues/91), the benchmark in CI to [#110](https://github.com/Shumini/Chesson/issues/110) | `review_benchmark`, measured in `scoring.md` |
| NFR-REL-02 | A crashed engine is started once more, then the reason is shown beside what is done | Tests of the engine pool |
| NFR-REL-06 | After a restart, no game is reviewed twice | Job test |
| NFR-SAFE-01 | At most a quarter of the memory, one core stays free, and half of the engines in the background | Unit tests |

## Flow, screens and states

1. After an import or a sync, a job reviews the newest games that have no review yet, the newest first. The jobs panel
   shows it like any other. Settings say how many games: 20 by default, or none.
2. Pressing a game, anywhere in the app, opens its review, with a recap in front of it
   ([`move-seals.md`](move-seals.md)). One without a review is reviewed at once, before all others. The board can be
   used meanwhile, and the graph grows with each position.
3. Beside the board are, from top to bottom:
   - **How good the move on the board was:** its seal and its name on a field of their own, what was better, and what
     was wrong with it ([`explanations.md`](explanations.md)).
   - **Best move** plays the engine's move on the board instead, and the same button leads back to the game. It can't be
     pressed where the game's move was the best. **Next mistake** goes on to the next Mistake, Miss or Blunder.
   - **Moves,** the first of two tabs: the engine's best line, and the moves, each with the seal of its kind.
   - **Summary,** the other tab: the accuracy and the estimated rating of both players, up to five critical moments with
     the largest first, the opening and the move that left it, and how many moves of each kind they played.
   - **Graph:** White's chance to win after each move. Dots mark the Inaccuracies, Mistakes, Misses and Blunders, a
     worse move has a bigger one, and lines show where the middlegame and the endgame begin. A press or a key goes to a
     move.
   - **The steps** through the game, the buttons that hide the arrows and turn the board, and the menu.
4. The board marks the squares of the last move and shows its seal. If the move could have been better, arrows show what
   the explanation says (FR-REV-24). A red one is the other side's best answer, with a red circle around each piece that
   it goes for. A blue one is the better move. Where the player only missed a chance, there is no red one. The
   explanation names both moves in words, so nobody has to tell the colours apart. A button under the graph and the key
   A hide all arrows. The app remembers the choice, which is the same as the one in the engine's menu on Analyze.
5. A move on the board that wasn't played begins a side line. The live engine thinks about it, and **Back to game**
   returns to the move where the player left. The live engine also shows what the opponent threatens (FR-REV-08).
6. The menu copies the PGN with the marks and evaluations or the FEN, saves the board as PNG or SVG, and describes the
   position in words, by piece or by rank. **Open in Analyze**, in the same menu, goes on with the game and its side
   lines on the Analyze screen. It is no button, because a player who reviews a game is analysing it already.
7. The game stays on the Review tab until another one is opened, at the move where the player was. After a restart it
   is there again, at its first move and without the recap. **History**, the tab with the games list, shows its players,
   result and date above the list, with **Back to review**. The library remembers which game it was, so a deleted game
   goes from both, and Undo brings it back.
8. The games list shows the opening and both accuracies, and can be sorted by them.

| State | What the screen shows |
| --- | --- |
| No game reviewed yet | That it will be here, and a button to History |
| Being reviewed | The board and the moves, a bar with the progress, and what is known so far |
| Reviewed | Everything |
| Engine stopped | What is done, that the review is not complete, the reason, what the engine wrote, and Try again (E1) |
| Nothing to review | A game without moves says so |
| Gone | A game that can't be opened leads back to the list. After it was deleted, the tab is as before the first review |

**Keys.** Left and right for moves, up and down for side lines, Home and End for the start and the end, N for the next
Mistake, Miss or Blunder, H for the best move, A for the arrows, B for back to the game, X for the threat, D for the
position in words. Enter on a moment opens it. Single letters work while the focus is on the
board or in the panel beside it (WCAG 2.1.4).

| Light | Dark |
| --- | --- |
| ![A reviewed game](../screenshots/review-light.png) | ![The same in the dark theme](../screenshots/review-dark.png) |
| ![The moves with the engine's lines](../screenshots/review-moves-light.png) | ![In high contrast](../screenshots/review-high-contrast-dark.png) |
| ![History, with the way back to the last review](../screenshots/history-light.png) | ![The same in the dark theme, in the smallest window](../screenshots/history-dark.png) |
| ![The games list with openings and accuracy](../screenshots/games-reviewed-light.png) | ![The list in the dark theme](../screenshots/games-reviewed-dark.png) |

## The review

**What the engine does.** `chesson-engine` keeps a pool of Stockfish processes with one thread each: as many as there
are physical cores but one, at most eight, and only as many as fit into a quarter of the memory. They share a game in
runs of 16 positions, each from an empty hash table and with a fixed number of nodes. So a review is the same on every
computer and in every order (NFR-FUNC-04), which one search with many threads never is. Reviews
in the background use half of the processes, and only one while the live engine thinks
([ADR 0029](../adr/0029-engines-give-way.md)).

**How many lines.** The first look has one line for every position. Then the engine looks closer: for two lines where
the best move was played and may be Brilliant or Great, and for three before an Inaccuracy, a Mistake, a Miss or a
Blunder. A mark for a Brilliant or Great move therefore comes at the end of a review, a moment after the rest ([ADR
0028](../adr/0028-review-in-two-looks.md)).

**What comes of it.** `chesson-analysis` turns the lines into labels, accuracy, rating, phases and moments, by
[`scoring.md`](../spec/scoring.md). It reads no file and starts no program.

**What is stored.** One row for each review and one for each position (ADR 0026).

**Node count.** See `scoring.md`, "What the engine is asked".

## Edge cases

- A game that got more moves, such as a daily game, loses its review and gets a new one.
- A game that starts from its own position has an opening only if it reaches a known one.
- Reviews that the player cancels in the jobs panel stay cancelled, also after a restart. New games, or another number
  of games in Settings, start them again.
- The game itself can't be changed in the review: its moves can't be deleted, and no side line can take their place.
- A saved analysis opens in Analyze, not here.
- Both players may have moved less than ten times. Then there is no estimated rating.

## Out of scope

- Explanations in words (FR-REV-07, FR-REV-21): slice 6, [`explanations.md`](explanations.md).
- The deep pass and reviewing many games at once (FR-REV-10, FR-REV-11), and less work on a hot computer: slice 7,
  [`deep-analysis.md`](deep-analysis.md).
- The player's repertoire (FR-REV-13, second half) comes with repertoires (FR-OPN-01).
- Marking reviews that an older version made (FR-REV-17): Phase 2. The versions are stored from the start.

## Plan

1. **Rules:** openings, exchanges and phases in `chess-core`; labels, rating and moments in `chesson-analysis`; tables.
2. **Engine and job:** the pool, `crates/review`, the job, the commands.
3. **Screen:** summary, graph, moments, moves, keys, spoken text.
4. **Around it:** opening and accuracy in the games list, exports, figurines, the description of a position.
