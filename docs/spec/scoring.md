# Scoring model, version 6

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

## Puzzles from mistakes

A Mistake or a Blunder makes a puzzle for the player if there was one clearly better move (FR-TAC-05). All of this
holds:

- The best move is at least 15 points better than the second best, in the review and by the scores of its closest look
  alone (step 4 below). These are chances to win on the curve of the graph, whatever the player's rating.
- The player didn't play the best move, and the other side has moved before, because its move begins the puzzle.

A mistake in a known opening counts too, because traps are there. A Miss makes none. Two positions are the same puzzle
if the pieces, the side to move, the castling rights and the en passant square are the same.

**Is it really the only one?** We took every puzzle that the reviews of the 50 reference games gave, 28 in all, and
searched each position again with 1,500,000 nodes for two lines. The best move was the same in all of them. The second
best was at least 13.1 points worse, and in 25 of them more than 15. With step 3 below alone, one puzzle had a second
move that was only 8.4 points worse. `crates/review/tests/own_mistakes.rs` checks this for 15 of the games, together with
mistakes that make no puzzle.

## What the engine is asked

Stockfish 19 with one thread and a hash table of 16 MB searches the positions of a game in runs of 16. Before each run
it forgets everything. So the same game gets the same review on every computer. A position in which the game is over is
not searched. Why it works like this: [ADR 0028](../adr/0028-review-in-two-looks.md).

1. **First look, for the best line of every position.** The engine goes through a run from its last position to its
   first with 16,000 nodes each, and then from the first to the last with 32,000 nodes. The second time counts. This
   gives every evaluation, every best move, the accuracy and most labels.
2. **Is it the only good move?** Where the best move was played, and it would be Brilliant or Great if every other move
   were bad enough, the engine looks for two lines with 2,000 nodes. If the second one is at least 6 points worse, it
   looks again with 40,000. Around a move that could be Brilliant it always does: before the move, because 2 points can
   decide, and after it, because taking may be only the second choice and give the material back.
3. **What would have been good?** Before an Inaccuracy, a Mistake, a Miss or a Blunder, it looks for three lines with
   15,000 nodes.
4. **Is it a puzzle?** Before a Mistake or a Blunder where the best move is at least 12 points better than the second
   best, it looks for three lines with 100,000 nodes. The gap has to be 15 points there too. This happens about
   once in a game and adds about 2.5% to the nodes of a review.

What the closer looks find stands behind the best line of the first look, which keeps its evaluation. None of it can be
better than that. With every review, the app stores 48,000 nodes, the two rounds of the first look, and 3 lines, the
most that a position has.

### The deep review

The player can have a game reviewed again to a depth of 18 to 26, or for 1 to 30 seconds for each position (FR-REV-10).
Without a choice it is depth 22. The rules for labels, accuracy and everything else are the same, and so are the steps
above, with these differences ([ADR 0031](../adr/0031-deep-reviews.md)):

- The first look searches each position once, to the depth or for the time. There is no first round.
- "Is it the only good move?" begins with the same 2,000 nodes, and its second search goes as deep as the first look. So
  does the search for three lines before an Inaccuracy, a Mistake, a Miss or a Blunder.
- There is no closest look for puzzles, because the look before the mistake already goes deeper than that.
- The hash table has 64 MB.

What it takes, measured with reference games of 83 to 104 half-moves:

| | Nodes for a position in the first look | Closer looks, of all the work | Nodes for a game of 40 moves |
| --- | --- | --- | --- |
| Quick | 48,000 | 14 to 16% | 4.3 million |
| Depth 18, three games | about 366,000 | 38 to 44% | 50 to 85 million |
| Depth 22, one game | about 1,400,000 | 41% | 190 million |
| 2 seconds, one game | about 1,200,000 | 16% | 115 million |

So each half-move deeper takes about 1.4 times as long. On the cloud computer below, one engine searches 400,000 to
700,000 nodes in a second, and three engines needed two and a half minutes for depth 22. The background has only half of
the engines.

The app says how long a deep review takes before it begins. It works that out from these numbers and from the speed of
the engines on the player's computer, which every review measures again.

### How the numbers were found

Until version 4 each position was searched on its own, with three lines and 200,000 nodes. The new way had to be as good
at a much smaller cost. 44 games were judged by both and by a much deeper search: 22 games between people rated 800 to
2300, from the Lichess database, and 22 of the reference games, 3,646 moves in all. The deeper search has three lines
and 1,500,000 nodes. A second one, with one line and 800,000 nodes, doesn't favour either way. It knows neither
Brilliant nor Great, so there they count as Best. The numbers of nodes were chosen with 28 of the games.

| Compared with the deeper search | Version 4 | Version 5 |
| --- | --- | --- |
| Same label | 69.0% | 70.7% |
| Same label, by the second one | 70.8% | 73.4% |
| At most one step beside it | 95.9% | 96.3% |
| Agree whether the move was an error | 94.2% | 94.3% |
| Same best move | 71.7% | 72.2% |
| Chance to win, mean difference | 1.42 points | 1.27 points |
| Accuracy of a player, mean difference | 2.1 points | 2.2 points |
| Critical moments that both have | 81% | 85% |

For each label, how well the two agree with the deeper search (F1, 100 is always):

| | Brilliant | Great | Best | Excellent | Good | Inaccuracy | Mistake | Miss | Blunder |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| In the deeper search | 2 | 98 | 1,411 | 961 | 509 | 298 | 136 | 130 | 101 |
| Version 4 | 100 | 77 | 82 | 63 | 53 | 54 | 55 | 76 | 83 |
| Version 5 | 100 | 75 | 82 | 65 | 53 | 56 | 63 | 78 | 86 |

In the games between people alone, the two are equal within what 22 games can tell: the share of equal labels is 1.0
points lower by one deeper search (between 3.4 lower and 1.6 higher), and 1.9 higher by the other. The accuracy of a
player is half a point higher than before, because the evaluations before and after a move fit together better.

Two deeper searches agree with each other on 77% of the labels. So no way to search can get much above that.

**Fewer nodes cost quality.** The same measurement with the numbers above divided:

| Nodes for each position, closer looks included | Work saved | Same label | Agree on errors | Same label between people |
| --- | --- | --- | --- | --- |
| 200,000 (version 4) | | 69.0% | 94.2% | 75.5% |
| 53,000 (version 5) | 3.8 times | 70.7% | 94.3% | 74.5% |
| 41,000 | 4.9 times | 69.5% | 94.5% | 72.3% |
| 18,000 | 11 times | 65.3% | 93.0% | 68.8% |
| 4,000 | 50 times | 57.8% | 90.3% | 58.6% |

What was tried and left out: more nodes only where the evaluation still moves (no better at the same cost), one round
instead of two (needs half as much again), runs of 32 positions or a whole game (no better), and a smaller hash table
(no faster).

### How long it takes

Measured with ten of the reference games, 1,277 moves, one after the other on a cloud computer with 4 cores and 3
engines:

| | Version 4 | Version 5 | |
| --- | --- | --- | --- |
| Nodes for a game of 40 moves | 16.2 million | 4.3 million | 3.8 times fewer |
| Seconds for a game of 40 moves | 4.3 | 1.3 | 3.3 times faster |
| Processor time for a game of 40 moves | 13.0 s | 3.6 s | 3.6 times less |

The budget is 10 seconds on a computer with 4 cores and 4 seconds on one with 8 (NFR-PERF-02). The reference machines are
still to be measured ([#91](https://github.com/Shumini/Chesson/issues/91)).

## Changes

| Version | Change |
| --- | --- |
| 6 | Labels, accuracy and critical moments are the same. Mistakes with one clearly better move make a puzzle, after a closest look that finds other second and third lines there. |
| 5 | The rules are the same. The engine searches in another way, with about a quarter of the work: see "What the engine is asked". |
| 4 | The labels follow the published rules of chess.com: Best is the engine's choice, a Blunder has to lose material or a piece's worth or allow a mate, Miss is new, the only good answer to a check can be Great, and the loss depends on the player's rating. |
| 3 | Brilliant, Great, the estimated rating, phases and critical moments are new. A Blunder starts at 20 points instead of 30: losing a fifth of all chances is what players and other sites call one. |
| 2 | Mate in 0 (side to move is checkmated) scores as a win for the side that delivered mate. Version 1 scored it as 0 centipawns, so a mating move could be labelled a blunder. |
| 1 | Initial model. |
