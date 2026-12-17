# Scoring model, version 1

Implemented in `crates/analysis`. Any change bumps `SCORING_VERSION`.

## Win probability

Engine scores are converted to White's win probability (0 to 100):

    win% = 50 + 50 * (2 / (1 + exp(-0.00368208 * cp)) - 1)

`cp` is clamped to ±1000. Mate in N becomes `(21 - min(N, 10)) * 100` centipawns
with the mating side's sign, so shorter mates rank higher.

## Move accuracy

From the mover's win probability before and after the move:

    accuracy = 103.1668 * exp(-0.04354 * max(0, before - after)) - 3.1669

clamped to 0..100. This follows the formula Lichess publishes.

## Labels (our own thresholds, in win-probability points lost)

| Loss | Label |
| --- | --- |
| engine's best move, or < 0.5 | Best |
| < 2 | Excellent |
| < 5 | Good |
| < 10 | Inaccuracy |
| < 30 | Mistake |
| 30 or more | Blunder |

Brilliant and Great (sacrifices and only-moves) need multi-PV data and arrive in Phase 1.

## Game accuracy

Each move's accuracy is weighted by the standard deviation of win probability in a
sliding window (size `plies / 10`, clamped to 2..8; weights clamped to 0.5..12).
Game accuracy per side is the average of that weighted mean and the harmonic mean
of move accuracies.
