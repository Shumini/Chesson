# Scoring model, version 2

Implemented in `crates/analysis`. Any change to a formula or a threshold bumps `SCORING_VERSION`. Wording and the
symbols below do not, because they change no result.

## Win probability

Engine scores are converted to White's win probability (0 to 100):

    win% = 50 + 50 * (2 / (1 + exp(-0.00368208 * cp)) - 1)

`cp` is clamped to ±1000. Mate in N becomes `(21 - min(N, 10)) * 100` centipawns
with the mating side's sign, so shorter mates rank higher.

Mate in 0 means the side to move is checkmated, as UCI engines report it. It becomes
2100 centipawns for the side that delivered mate, so the position after a mating move
is a win for the player who made it, never a draw. Reading it needs the side to move,
which `judge_move` and `game_accuracy` know from who moved.

## Move accuracy

From the mover's win probability before and after the move:

    accuracy = 103.1668 * exp(-0.04354 * max(0, before - after)) - 3.1669

clamped to 0..100. This follows the formula Lichess publishes.

## Labels (our own thresholds, in win-probability points lost)

How these thresholds and the accuracy formula differ from Lichess, and the benchmark on test data
set TD-6, are tracked in [#36](https://github.com/Shumini/Chesson/issues/36).

| Loss | Label |
| --- | --- |
| engine's best move, or < 0.5 | Best |
| < 2 | Excellent |
| < 5 | Good |
| < 10 | Inaccuracy |
| < 30 | Mistake |
| 30 or more | Blunder |

Brilliant and Great (sacrifices and only-moves) need multi-PV data and arrive in Phase 1.

## Symbols

How a label is shown on the board and in the move list (FR-UI-03). The review summary uses the words.

| Label | Symbol |
| --- | --- |
| Brilliant | !! |
| Great | ! |
| Best | none |
| Excellent | none |
| Good | none |
| Inaccuracy | ?! |
| Mistake | ? |
| Blunder | ?? |

Scoring never gives !?. It appears only where a player, or an imported PGN, annotated a move with it (NAG `$5`,
FR-REV-15). The words Brilliant and Great may still change; their symbols stay.

## Game accuracy

Each move's accuracy is weighted by the standard deviation of win probability in a
sliding window (size `plies / 10`, clamped to 2..8; weights clamped to 0.5..12).
The window starts `size / 2` positions before the position the move was played in, and
moves so that it stays inside the game. Divisions round down, and the deviation is that
of the whole window, not of a sample.
Game accuracy per side is the average of that weighted mean and the harmonic mean
of move accuracies.

## Changes

| Version | Change |
| --- | --- |
| 2 | Mate in 0 (side to move is checkmated) scores as a win for the side that delivered mate. Version 1 scored it as 0 centipawns, so a mating move could be labelled a blunder. |
| 1 | Initial model. |
