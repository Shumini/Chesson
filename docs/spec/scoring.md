# Scoring model, version 4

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

## Labels

A label says how many points of the chance to win the move lost, from the mover's point of view, after the engine's best
answer.

| Loss | Label | Mark | NAG |
| --- | --- | --- | --- |
| any, see below | Brilliant | `!!` | 3 |
| any, see below | Great | `!` | 1 |
| the engine's best move, or nothing given away | Best | none | |
| < 2 | Excellent | none | |
| < 5 | Good | none | |
| < 10 | Inaccuracy | `?!` | 6 |
| < 20 | Mistake | `?` | 2 |
| 20 or more, and see below | Blunder | `??` | 4 |
| any, see below | Miss | `?` | 2 |

The mark is what an exported PGN shows, and the sign on the seal of the move (FR-UI-03, "Seals" below). PGN has no sign
for a Miss. `!?` has no label: the app only shows it where a PGN has it.

**The player's rating.** Three pawns ahead is a won game between masters and an open one between beginners. So for the
loss, and only for the loss, the curve above gets flatter with the rating of the player who moved:

    slope = 0.0027                                              up to 800
    slope = 0.0027 + (0.00368208 - 0.0027) * (rating - 800) / 1500
    slope = 0.00368208                                          from 2300

| Three pawns ahead | 800 | 1550 | 2300 or no rating |
| --- | --- | --- | --- |
| Chance to win | 69.2% | 72.3% | 75.1% |

The rating comes from the game. If it names only one of the two, that one counts for both, and without any the curve is
the one of the graph. Everything else uses the curve of the graph for everyone: the graph, the accuracy, the estimated
rating, the chances that Brilliant and Great ask for, and the size of critical moments. The upper end is the slope that
Lichess measured with players of 2300. For the lower end no measured value is published; "Beside Lichess and chess.com"
says why it is 0.0027.

**Best** is the engine's first choice. Another move is Best only if the score didn't get worse at all, for example
because the engine sees more after it. A mate has to come as near as it can.

**Blunder** needs more than a large loss of chances. One of these holds as well:

- The move allows a mate or stalemates, or its explanation ([`tactics.md`](tactics.md)) says that it loses material.
- The engine's score falls by 300 centipawns or more, which is what a piece is worth to it. An attack can be that
  strong long before it takes anything.

If none of them does, the move is a Mistake: it made the position much worse, and lost nothing.

**Miss** is a chance that the other side had just given and that the player let go. It comes before Mistake and Blunder,
whether or not the move also loses material. One of these holds:

- The other side's last move lost 10 points or more, which is a Mistake or worse by its size. The player's own move
  loses 10 or more as well, and leaves them less than 20 points worse off than before both moves. If it is 20 or more,
  the player gave away more than the gift, and the move is judged like any other.
- The other side's last move had brought a mate in one or two into sight, and now it takes longer or is gone. The size
  of the loss doesn't matter.

**Brilliant** is a sacrifice that works. All of this holds:

- The move loses less than 2 points, and no other move keeps a chance to win of 80% or more.
- It leaves the opponent at least two pawns' worth more to take than it takes, and than they could take before. What
  was lost anyway is no sacrifice, and neither is a piece that stops a check.
- The material doesn't come back within five half-moves of the line in which the opponent takes it.
- Afterwards the player's chance to win is at least 52%, or at least 50% if every other move is 2 points worse.

**Great** is the only good move. All of this holds:

- It is the engine's best move, and the second best is at least 10 points worse and keeps less than 80%.
- Afterwards the player's chance to win is above 20%.
- It is not what anyone would play: taking back, a capture that simply wins two pawns' worth or more, or mate.

### Beside Lichess and chess.com

Players compare a review with the one they know, so since version 4 the labels follow what chess.com publishes, as far
as it does.

| Rule | chess.com says | Chesson |
| --- | --- | --- |
| Borders | [0, 2, 5, 10 and 20 points](https://support.chess.com/en/articles/8572705-how-are-moves-classified-what-is-a-blunder-or-brilliant-etc) | The same |
| Best | The engine's top choice | The same, or a move that gives nothing away |
| Blunder | [Also loses material or allows a forced mate](https://www.chess.com/announcements/view/new-classification-system-in-game-review) | The same, or a loss of a piece's worth |
| Miss | A mistake of the opponent that the player fails to use | The rules above |
| The player's rating | It counts. The formula is not public | The slope above |
| Great | The only good move, with less asked of new players | The only good move, the same for everyone |
| Tricky (`!?`, December 2026) | A move that sets a trap | Not judged |

Lichess marks a loss from about 10 points as a Mistake and from about 15 as a Blunder, and has no kinds for good moves
([source](https://chesstriage.com/chess-mistakes-by-rating/)).

**What two reviews of chess.com show.** We read the label and the evaluation of every move in its reviews of two rapid
games between players of 1069 to 1103, 145 moves in all: one even game and one full of mistakes.

- **The slope for weaker players.** A [change proposed at Lichess](https://github.com/lichess-org/lila/pull/11148) says
  that the slope goes towards 0.002 as the rating falls, without a table. With chess.com's own evaluations and its
  published borders, each of the two games fits best with a slope of 0.0029: 49 of the 54 labels that depend on the size
  of the loss come out the same. The value of 0.0027 at 800 gives 0.0029 there.
- **Miss.** After a Mistake, a Miss or a Blunder of the opponent, each of the ten moves that lost much was a Miss. After
  any other move, none of the thirteen was.
- **Great.** The only good answer to a check is Great too, and a mate in one is not.

With our engine's evaluations, Chesson and chess.com agree for 141 of the 145 moves on whether it was an error, which is
an Inaccuracy or worse, and all six Blunders of chess.com are Blunders here. Two games are little evidence, so nothing
else is set by them. The benchmark on test data set TD-6 is tracked in
[#36](https://github.com/Shumini/Chesson/issues/36).

### What changed for the reference games

The 50 reference games have 5,168 moves. They name no rating; the last two columns judge them as if both players had
one.

| Label | Version 3 | Version 4 | Rated 1500 | Rated 1000 |
| --- | --- | --- | --- | --- |
| Brilliant | 3 | 3 | 3 | 3 |
| Great | 110 | 125 | 126 | 128 |
| Best | 2,707 | 2,044 | 2,043 | 2,041 |
| Excellent | 789 | 1,430 | 1,444 | 1,466 |
| Good | 764 | 764 | 789 | 803 |
| Inaccuracy | 417 | 417 | 426 | 416 |
| Mistake | 259 | 190 | 167 | 161 |
| Miss | none | 122 | 103 | 89 |
| Blunder | 119 | 73 | 67 | 61 |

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
| Miss | a cross |
| Blunder | ?? |

**Book** is a move of a known opening. The half-moves up to the last position that is on the way to an opening of the
Lichess chess-openings data are theory, the same ones as for "Left known theory with" (FR-REV-13). A Best, Excellent or
Good move among them is shown as Book. Openings with a name have bad moves too, such as both of White's in the Fool's
Mate, so an Inaccuracy, a Mistake, a Miss or a Blunder is shown as that, and a Brilliant or Great move keeps its seal as
well.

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

The Mistakes, Misses and Blunders of both players, and the first mate in at most five moves that each of them let go. A
move that the engine would have played is never one, even if a second look at the position found less. The five with the
largest loss are listed, the largest first. A moment is a missed win if a mate was let go, or if the chance to win fell
from 80% or more to 60% or less.

## What the engine is asked

Each position is searched on its own by Stockfish with one thread, an empty hash table of 16 MB, three lines and 200,000
nodes. So the same game gets the same review on every computer. A position in which the game is over is not searched.

Measured on 4 cores with 3 engines, a game of 40 moves (81 positions): 4.9 to 6.3 seconds. With 100,000 nodes it takes
2.7 to 3.3. On an Apple M5 with 10 cores and 8 engines, the 50 reference games take 1.4 to 3.4 seconds for each 40
moves, half of them less than 1.8. The budget is 10 seconds on a computer with 4 cores and 4 seconds on one with 8
(NFR-PERF-02). The reference machines are still to be measured ([#91](https://github.com/Shumini/Chesson/issues/91)).

## Changes

| Version | Change |
| --- | --- |
| 4 | The labels follow the published rules of chess.com: Best is the engine's choice, a Blunder has to lose material or a piece's worth or allow a mate, Miss is new, the only good answer to a check can be Great, and the loss depends on the player's rating. |
| 3 | Brilliant, Great, the estimated rating, phases and critical moments are new. A Blunder starts at 20 points instead of 30: losing a fifth of all chances is what players and other sites call one. |
| 2 | Mate in 0 (side to move is checkmated) scores as a win for the side that delivered mate. Version 1 scored it as 0 centipawns, so a mating move could be labelled a blunder. |
| 1 | Initial model. |
