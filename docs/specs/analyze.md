---
requirements:
  - FR-ANA-01
  - FR-ANA-02
  - FR-ANA-03
  - FR-ANA-04
  - FR-ANA-06
  - FR-ANA-08
  - FR-ANA-09
  - FR-APP-06
  - FR-APP-09
  - FR-APP-11
  - FR-APP-14
  - NFR-PERF-08
  - NFR-PERF-10
  - NFR-COMP-01
  - NFR-REL-02
  - NFR-SAFE-01
  - NFR-LEG-01
  - NFR-SEC-06
  - UF-10
---

# Analyze with an engine

The Analyze screen gets Stockfish. A player sets up or pastes any position, sees at once what the engine thinks of it,
tries moves and side lines, and keeps the result as a game. This is the Phase 1 part of UF-10.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-ANA-01, NFR-PERF-10 | A new position restarts the search within 100 ms, Stop ends it within 200 ms | Live analysis with a scripted engine, and with Stockfish in CI |
| FR-ANA-01 | The evaluation bar shows the position on the board after moves, steps back and a restart, also while the threat is shown | `board.e2e.ts`, story "Threat" |
| FR-ANA-02 | A position with two white kings is refused with the reason | Position check tests, stories of the editor |
| FR-ANA-03 | Side lines can be promoted, deleted and commented, and come back from PGN unchanged | Property test of the move tree |
| FR-ANA-04 | Pasting a FEN or a PGN anywhere in Analyze loads it | Stories of the screen |
| FR-ANA-06 | The arrows are the first moves of the lines; threat mode shows the other side's best move | Stories, live analysis tests |
| FR-ANA-08 | A saved analysis is in the games list with its tree | Store and desktop tests |
| FR-ANA-09 | “Nf3” plays the move, and an ambiguous text lists the moves it can mean | Tests of the suggestions, stories |
| FR-APP-06 | Without a game, Analyze leads to the player's games or to the import | `latest-games.stories.svelte` |
| FR-APP-09 | Threads and hash can be set and are kept | Desktop tests, stories |
| NFR-COMP-01 | No engine is left after the app is killed | Guard test on all three systems; the soak test comes with beta readiness |
| NFR-REL-02 | A crashed engine is started once more, then the reason is shown | Live analysis with a scripted engine |
| NFR-SAFE-01 | At most a quarter of the memory, by default half of the cores, a lower priority than other programs, and half of the threads on a hot computer | Unit tests, and some with a scripted engine |
| FR-APP-11 | The analysis is as the player left it after the app was closed | Desktop tests, story "Left open" |

## Flow, screens and states

1. Analyze opens with the engine running: up to five lines with their evaluation, the depth, the speed, and a bar beside
   the board. A switch stops and starts it.
   Before anything is on the board, the panel offers the three newest games of the library and "All games", or the
   import if there are none (FR-APP-06). A game opens at its start, seen from the player's side.
2. The player plays moves on the board or types them. A move at an earlier point begins a side line. Side lines can be
   promoted, deleted and commented.
3. **Set up** opens an editor for the position: pieces, side to move, castling rights, en passant where a pawn could
   just have moved two squares, and the FEN. It names the rule that a position breaks, and can't be left with such a
   position. Pasting a FEN or a PGN anywhere on the screen loads it.
4. The analysis can be copied as PGN, or kept as a game in the library. Any game in the list opens here again.
   Without saving, it is there again after a look at another screen and after a restart of the app: the moves, the one on
   the board, and the side it is seen from. It is written to the library file a moment after each change and when the app
   closes (`open_analysis.rs`). What was undone before the restart can't come back.
5. Settings say how many threads and how much memory the engine may use, or leave both to Chesson.

**Arrows.** Each first move of the lines has an arrow. All have one shape and size, and the pieces show through them. The
best move is blue, the best threat red, and the others are grey and lighter; the best line is also the first and bold one
in the panel. Where two of them share a line, the best one lies on top. A thin dark edge keeps an arrow visible on every square, and in High contrast the edge is light and nothing
shows through. An arrow starts beside its piece, its head is one piece with the line, and all its corners are round. The
arrow of a knight turns a corner, as the knight does. The arrows that the player draws look the same, in the colours that
chessground gives them. `BoardArrows.svelte` draws them all (ADR 0004).

**The bar while the threat is shown.** What the other side threatens doesn't say who is better. So on a new position the
engine first evaluates the position, to depth 14, and then looks for the threat. The bar keeps that evaluation, and the
threats appear a moment later. In a reviewed game the bar has its evaluation from the review, so the engine looks for the
threat at once.

When the game is over on the board, the bar shows its result. What replaces or deletes moves can be undone for 10 s
(FR-APP-14). That message, like every other on this screen, lies on the list of moves: above the field for moves and the
buttons, and never on the board (FR-UI-02).

A press on the board gives it the focus, so that F, E, A and X work from then on, and the arrow keys still go through
the moves. In windows less than 700 px high the name of the field for moves stands beside it, which leaves room for
four rows of moves in the smallest window.

![A message on the Analyze screen, in the smallest window](../screenshots/analysis-smallest-window-light.png)

The engine is one of: off, starting, thinking, finished (a mate or a draw is on the board), at its time limit
([settings.md](settings.md)), or failed. A failed one shows the reason, what the engine itself wrote, and Try again.

## The engine

**Which one.** Stockfish 19, as its developers built it: one program for each system, which picks the fastest code for
the processor by itself. `pnpm engine:fetch` downloads it, compares it with the checksum in
`tools/engine/stockfish.json`, and puts it in `apps/desktop/binaries`. The installers carry it as `chesson-stockfish`,
so it never gets in the way of a Stockfish that the player installed (ADR 0021).

| Installer for | Program | Compressed |
| --- | --- | --- |
| Windows, x86-64 | 103 MB | 81 MB |
| Linux, x86-64 | 103 MB | 81 MB |
| macOS, Apple and Intel processors | 105 MB | 82 MB |

Nearly all of it is the network, which hardly gets smaller by packing. With it, the
installers of the app are 80 to 89 MB, and the AppImage, which carries its own web view, is 166 MB
([measured in #98](https://github.com/Shumini/Chesson/issues/98#issuecomment-7974633997)). NFR-PERF-08 allows 100 MB
and 180 MB.

**Its process.** The app starts the engine through a guard, a second copy of itself that only passes on what is written to
the engine. When the app ends in whatever way, the guard sees that nobody writes any more, and ends the engine.

**Live analysis** (`crates/engine`). One engine runs, on a thread of its own. Asking about a new position stops the
search and starts the next one. The screen gets news at most four times a second. An engine that nobody has asked for five
minutes is closed, which gives its memory back.

**What it may use.** By default half of the physical cores, and a thirty-second of the memory up to 512 MB (A-12).
In the 30 seconds that a position gets, four times as much memory gets no deeper. The two threads that many processors
run on each core share it, so using them all gains little and makes a laptop hot and loud. Settings offer them, and
never allow more than a quarter of the memory. Everything else on the computer has a higher priority than the engine
([ADR 0029](../adr/0029-engines-give-way.md)). While the system says that the computer is too hot, the engine takes half
of its threads ([ADR 0032](../adr/0032-less-work-when-hot.md)).

## Edge cases

- No position goes to the engine before `chess-core` has found it legal. A bad one can crash Stockfish.
- A checkmate, a stalemate or a position with too little material isn't searched.
- An engine that doesn't answer is ended and started again once.
- Answers about a position that is no longer on the board are dropped.
- A side line with a move that can't be played, such as a pass, ends before it, and the player is told. The main line
  has to be fine.

## Out of scope

- The player's own engines (FR-ANA-07) and what was played from here (FR-ANA-05): Phase 2.
- Reviews of whole games: [game-review.md](game-review.md), with the same engine.

## Plan

1. **Engine:** Stockfish in the installers, the guard, legality before a search, live analysis.
2. **Analyze:** lines, evaluation bar, arrows, threat mode, threads and hash in Settings.
3. **Move tree** in `chess-core`: side lines, comments, PGN in and out. Suggestions for typed moves.
4. **Set up, paste and save:** the editor, FEN and PGN from the clipboard, saving to the library.
