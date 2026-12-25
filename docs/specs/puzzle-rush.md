---
requirements:
  - FR-TAC-07
  - FR-TAC-10
  - FR-TAC-12
  - FR-APP-04
  - FR-ACC-01
  - FR-ACC-02
  - NFR-A11Y-02
  - NFR-A11Y-03
  - NFR-A11Y-05
  - NFR-USE-06
  - UF-05
---

# Puzzle rush

The player solves as many puzzles as they can, each a little harder than the one before. The third mistake ends the run.
Runs last 3 minutes, 5 minutes, or as long as the player survives, and the best score of each kind is kept. This is the
first half of slice 9 of Phase 1, [#95](https://github.com/Shumini/Chesson/issues/95). The puzzles come from the pack of
[rated puzzles](rated-puzzles.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-TAC-07 | A run ends when the time is up or with the third miss | `crates/training/src/rush.rs`, `apps/desktop/src/training/rush.rs`, `rush-screen.stories.svelte` |
| FR-TAC-07 | The best score is stored for each kind of run | `crates/store/src/puzzles.rs`, `tools/e2e/test/puzzles.e2e.ts` in the real app |
| FR-TAC-07 | The puzzles get harder | `crates/training/src/rush.rs`, `crates/puzzles/src/choose.rs` |
| FR-TAC-12 | Each puzzle of a run creates one record with its mode, and leaves the puzzle rating alone | `crates/store/src/puzzles.rs`, `apps/desktop/src/training/rush.rs` |
| FR-TAC-10 | After the run, each puzzle opens in Analyze with its solution as a line, and its game opens on Lichess | `apps/desktop/src/training/rush.rs`, `rush-screen.stories.svelte` |
| UF-05, FR-APP-04 | The player changes between rated puzzles and the rush in Train, or from the command palette | `rush-screen.stories.svelte` |
| FR-ACC-01, FR-ACC-02, NFR-A11Y-02, NFR-A11Y-03, NFR-A11Y-05 | A run can be played with the keyboard alone, results and the time left are announced, and text can be twice as large | `rush-screen.stories.svelte`, `large-text.stories.svelte` |

## The rules

`chesson_training::rush` knows them.

- **The first puzzle is rated 600**, and each one after it 40 points more, up to 2800. A mistake doesn't make the next one
  easier.
- **A puzzle is at most 20 points from its place** in the run, half a step. If the pack has no new one there, the search
  goes further away, as for rated puzzles.
- **A wrong move ends the puzzle** and the next one comes. There are no hints and no second tries.
- **The time starts with the first move**, so that nobody loses time while the first position appears. A move that comes
  after the time is up doesn't count, neither as solved nor as a mistake.
- **The score** is the number of puzzles solved. A run counts from its first finished puzzle on, also if the player ends
  it.
- **The puzzle rating stays as it is**, because a puzzle solved against the clock says little about it. The results do
  count in the statistics of the themes.

## Flow, screens and states

The heading of Train names the mode and opens a menu with the others. The app starts with rated puzzles, and keeps the
mode while it is open.

| Choice | Running | Over |
| --- | --- | --- |
| ![The three runs with the best scores](../screenshots/rush-choice-light.png) | ![A run with time, score and mistakes](../screenshots/rush-running-light.png) | ![The score and the puzzles of the run, in the dark](../screenshots/rush-over-dark.png) |

| State | What the player sees | What they can do |
| --- | --- | --- |
| No pack | The same as for rated puzzles | Download it |
| Choice | The rules, and each kind of run with its best score | Start a run |
| Running | Time left (not in survival), score, mistakes, who is to move | Move on the board or by typing; End the run |
| Between two puzzles | For half a second, whether the last move was right, with a tick or a cross on the board | |
| Over | Score, why it is over, the best score, every puzzle with its rating and result. A puzzle that was missed last plays out its solution | Play again, start another kind, look at a puzzle again, Analyze, Game on Lichess |

- A screen reader hears whether each move was right, the opponent's move, and when a minute and ten seconds are left.
- The field for typed moves stays where it is and keeps the focus from one puzzle to the next.

## Edge cases

- **The player opens another screen during a run**: the time of the run goes on. Coming back shows the run as it is by
  then. The time away isn't part of how long the player thought about the puzzle.
- **A move is played twice**, such as with a double click in the list of moves: the second one does nothing. A move names
  its puzzle, so it can't land in the next one.
- **A new run is started while another goes on**: this can't happen on the screen. Rust would end the first one.
- **Chesson closes during a run**: the puzzles that were finished are kept, and so is the score.
- **The library can't save an attempt**: the puzzle stays as it was before the move, with the reason. The time goes on.
- **The pack is deleted during a run**: Train offers the download the next time it is opened.
- **The page and Rust disagree about the time**: Rust's clock counts. The page asks it when its own reaches zero.

## Out of scope

- Puzzles from the player's own mistakes: the second half of [#95](https://github.com/Shumini/Chesson/issues/95), in
  [own-mistakes.md](own-mistakes.md).

## Plan

- `crates/training`: `rush.rs`, the rules of a run.
- `crates/puzzles`: `Wish::within`, how near the rating of a puzzle has to be.
- `crates/store`: the table `puzzle_runs`, and `puzzle_attempts.run`. An attempt has a rating only if it was rated. The
  best score is counted from the attempts, so the two can't disagree.
- `apps/desktop`: `training/rush.rs`, with the commands `open_rush`, `leave_rush`, `start_rush`, `play_in_rush` and `stop_rush`.
- `apps/ui/src/lib/training`: `RushScreen`, `ModeHeading`, `PuzzleMoves`, the class `Rush`, and `PuzzleOnBoard`, which
  rated puzzles use too.
