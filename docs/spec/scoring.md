# Scoring model, version 3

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

clamped to 0..100. This follows the [formula that Lichess publishes](https://www.lichess.org/page/accuracy).

## Labels (our own thresholds, in win-probability points lost)

| Loss | Label | Mark | NAG |
| --- | --- | --- | --- |
| any, see below | Brilliant | `!!` | 3 |
| any, see below | Great | `!` | 1 |
| engine's best move, or < 0.5 | Best | none | |
| < 2 | Excellent | none | |
| < 5 | Good | none | |
| < 10 | Inaccuracy | `?!` | 6 |
| < 20 | Mistake | `?` | 2 |
| 20 or more | Blunder | `??` | 4 |

The mark is what an exported PGN shows, and the sign on the seal of the move (FR-UI-03, "Seals" below). `!?` has no label: the app only shows it
where a PGN has it.

**Brilliant** is a sacrifice that works. All of this holds:

- The move loses less than 2 points, and no other move keeps a chance to win of 80% or more.
- It leaves the opponent at least two pawns' worth more to take than it takes, and than they could take before. What
  was lost anyway is no sacrifice, and neither is a piece that stops a check.
- The material doesn't come back within five half-moves of the line in which the opponent takes it.
- Afterwards the player's chance to win is at least 52%, or at least 50% if every other move is 2 points worse.

**Great** is the only good move. All of this holds:

- It is the engine's best move, and the second best is at least 10 points worse and keeps less than 80%.
- Afterwards the player's chance to win is above 20%.
- It is not what anyone would play: an answer to a check, taking back, or a capture that simply wins two pawns' worth or
  more.

### Beside Lichess and chess.com

Lichess marks a loss from about 10 points as a Mistake and from about 15 as a Blunder, and has no kinds for good moves
([source](https://chesstriage.com/chess-mistakes-by-rating/)). chess.com's
[table](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-etc) has
the borders 2, 5, 10 and 20, the same as ours since version 3. Its own formula for the chance to win depends on the
player's rating and is not public, so the same move can still get another label there. The benchmark on test data set
TD-6 is tracked in [#36](https://github.com/Shumini/Chesson/issues/36).

## Seals

How the kind of a move is shown on the board, in the move list and in the counts (FR-UI-03). Every move has one.

| Kind | Sign on the seal |
| --- | --- |
| Brilliant | !! |
| Great | ! |
| Best | a crown |
| Excellent | a star |
| Good | a tick |
| Book | an open book |
| Inaccuracy | ?! |
| Mistake | ? |
| Blunder | ?? |

**Book** is a move of a known opening. The half-moves up to the last position that is on the way to an opening of the
Lichess chess-openings data are theory, the same ones as for "Left known theory with" (FR-REV-13). A Best, Excellent or
Good move among them is shown as Book. Openings with a name have bad moves too, such as both of White's in the Fool's
Mate, so an Inaccuracy, a Mistake or a Blunder is shown as that, and a Brilliant or Great move keeps its seal as well.

Book is no label: it changes what is shown and counted, not the stored label, the accuracy, the estimated rating or the
critical moments. So it doesn't bump `SCORING_VERSION`.

Scoring never gives !?. It appears only where a player, or an imported PGN, annotated a move with it (NAG `$5`,
FR-REV-15).

## Game accuracy

Each move's accuracy is weighted by the standard deviation of win probability in a
sliding window (size `plies / 10`, clamped to 2..8; weights clamped to 0.5..12).
The window starts `size / 2` positions before the position the move was played in, and
moves so that it stays inside the game. Divisions round down, and the deviation is that
of the whole window, not of a sample.
Game accuracy per side is the average of that weighted mean and the harmonic mean
of move accuracies.

## Estimated rating

    rating = (accuracy - 64) * 100

clamped to 100..3000 and rounded to 50. A player with fewer than ten moves gets none. It says at which rating players
usually are this accurate in rapid games, after
[Kaufman's line](https://chessrank.org/blog/chess-accuracy-by-rating) (measured there: 68.8 at 400, 75.7 at 1000, 80.6
at 1600, 83.9 at 2000, 89.2 at 2400).
[Another count](https://chess.rodeo/chess-accuracy-calculator) of 19,888 players has 77 from 800 to 1200 and 80 from
1200 to 1800. Sources differ by several hundred points for one accuracy, and a single game says little, so the
screen calls it an estimate.

| Accuracy | Moves | Rating |
| --- | --- | --- |
| 74.0 | 30 | 1000 |
| 80.6 | 30 | 1650 |
| 84.0 | 30 | 2000 |
| 97.3 | 30 | 3000 |
| 58.0 | 30 | 100 |
| 90.0 | 9 | none |

## Phases

The middlegame begins at the first position with at most ten queens, rooks, bishops and knights on the board, or where a
player has fewer than four pieces on the first rank. The endgame begins at the first position with at most six of these
pieces. This follows Lichess ([description](https://arxiv.org/html/2401.16852v3)), without its measure of how mixed the
two armies are.

## Critical moments

The Mistakes and Blunders of both players, and the first mate in at most five moves that each of them let go. A move that
the engine would have played is never one, even if a second look at the position found less. The five
with the largest loss are listed, the largest first. A moment is a missed win if a mate was let go, or if the chance to
win fell from 80% or more to 60% or less.

## What the engine is asked

Each position is searched on its own by Stockfish with one thread, an empty hash table of 16 MB, three lines and 200,000
nodes. So the same game gets the same review on every computer. A position in which the game is over is not searched.

Measured on 4 cores with 3 engines, a game of 40 moves (81 positions): 4.9 to 6.3 seconds. With 100,000 nodes it takes
2.7 to 3.3. On an Apple M5 with 10 cores and 8 engines, the 50 reference games take 1.4 to 3.4 seconds for each 40 moves,
half of them less than 1.8. The budget is 10 seconds on a computer with 4 cores and 4 seconds on one with 8
(NFR-PERF-02). The reference machines are still to be measured ([#91](https://github.com/Shumini/Chesson/issues/91)).

## Changes

| Version | Change |
| --- | --- |
| 3 | Brilliant, Great, the estimated rating, phases and critical moments are new. A Blunder starts at 20 points instead of 30: losing a fifth of all chances is what players and other sites call one. |
| 2 | Mate in 0 (side to move is checkmated) scores as a win for the side that delivered mate. Version 1 scored it as 0 centipawns, so a mating move could be labelled a blunder. |
| 1 | Initial model. |
