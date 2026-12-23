# Tactics and explanations

What Chesson calls a fork, a pin and so on (FR-REV-21), and what it says about a mistake (FR-REV-07). The code is in
`crates/chess-core/src/tactics.rs` and `crates/analysis/src/explain.rs`. Reviews are stored with the tactics in them, so
a change of these rules bumps `SCORING_VERSION` like a change of [`scoring.md`](scoring.md).

## Words

- **Worth:** pawn 1, knight and bishop 3, rook 5, queen 9. A king is worth more than everything.
- **To win something by taking:** both sides go on taking on that square, the least valuable piece first, for as long as
  it pays off. A piece that is pinned to its king takes only along the pin.
- **Safe:** the other side wins nothing by taking the piece. A piece that can't be taken because of a check is safe too.
- **Piece:** in this document anything but a pawn. Pawns fork, but nobody forks pawns.

## The tactics of a move

A tactic belongs to the move that brings it about. What was there before the move doesn't count.

| Motif | What the move does |
| --- | --- |
| Fork | The piece that moved is safe and attacks two or more pieces. It would win something by taking each of them; a king always counts. It didn't attack all of them from where it came. |
| Pin | A bishop, rook or queen aims at a piece that has the king behind it, or a piece worth more than both the pinned and the pinning one, which would fall. The pinning piece is safe, or worth less than the one that it holds to the king. |
| Pin, made use of | The piece was pinned to its king before. The move attacks it and would win something by taking it, or goes where only that piece could have taken something. |
| Skewer | A bishop, rook or queen aims at a king, or at a piece that it could win, and one that is worth no more stands behind it and would fall. |
| Discovered attack | The piece that moved has cleared the line of another one, which now attacks a piece and would win something by taking it. |
| Hanging piece | The move takes a piece that nothing covers. A king covers nothing that is attacked twice. |
| Mate threat | The move gives no check, and if the other side passed, it would be mate in one. There was no mate in one before. |

At checkmate only a hanging piece and the use of a pin count: nothing else that the last move attacks matters any more.

## Found, missed, allowed

Each record has the motif, the piece that does it, its targets, their squares, the side and what became of it:

- **Found:** the move was no Inaccuracy, Mistake or Blunder, and brings the tactic about.
- **Missed:** the move was one, the engine's best move brings the tactic about, and its line wins what the
  tactic aims at.
- **Allowed:** the move was one, and the same holds for the engine's answer to it.

To take back what has just taken a piece of the same worth is not a hanging piece. A mate threat also counts when it
wins nothing, if the engine mates by force.

## What a line wins

The engine's best line is played out for both the best move and the one that was played, and the pieces that were taken
are compared. A piece for one of the same worth is a trade and falls out. Captures one after another at the end of a
line count only if the last one can't be answered by taking back with a profit.

Both lines end early where the side that would lose something gives up a piece or a pawn that was not in
danger, and has no check to answer. That is its choice, for an attack or for something else, and nothing that is won by
force.

What is left has a name: a piece, a better piece for a worse one (such as a rook for a knight), pawns, a promotion, or
"material" for everything else. A pawn that promotes and is taken after that counts as a pawn. What falls in both lines
is left out: it is not what sets the two moves apart. If the other side has won at least as much in the last 4
half-moves, it is won back, unless the move just takes a hanging piece.

A line can win a piece that the engine thinks little of, because the other side gets something else for it. So a win is
named only if the move cost at least 0.35 for each pawn that it is worth.

## The explanation

The first of these that is true is what the review says about an Inaccuracy, a Mistake or a Blunder:

1. The move stalemates.
2. The other side mates now. If the same move threatened to mate at once before, the player overlooked it.
3. The player could have mated, and can't any more.
4. The best move would have won something that the one that was played doesn't.
5. The answer of the other side wins something that it could not have won after the best move.
6. Nothing of this: then only how far the chance to win fell, and the engine's answer.

Of 4 and 5 the one that is worth more is told, and 5 if they are equal. The tactic is named with it if what the line
wins is one of its targets, or if it threatens mate. Without a tactic, a piece that is won is named with its square, as
long as no other piece of the same worth is traded in the line.

The review says 6 in three ways: the player was winning (80% or more) and no longer is, is losing now (20% or less) and
wasn't, or neither. So no sentence says more than the engine's lines and the board show.

The page makes the sentences, in the language of the app: `apps/ui/src/lib/review/explain.ts`. It takes the moves from
the engine's lines.

## How well it works

Measured on the 1,967 puzzles of
[`crates/analysis/tests/explanations`](../../crates/analysis/tests/explanations/README.md), which is TD-7:

| Motif | Positions with it | Precision | Recall |
| --- | --- | --- | --- |
| Fork | 157 | 92.3% | 98.7% |
| Pin | 116 | 93.9% | 92.2% |
| Hanging piece | 301 | 93.8% | 100% |
| Mate threat | 64 | 100% | 100% |
| Skewer | 123 | 86.2% | 91.1% |
| Discovered attack | 178 | 93.2% | 84.3% |

FR-REV-21 asks for 90% on the first four. TD-7 doesn't list the other two: a test keeps them above 80%.

A second test plays 400 random games, and every claim of every explanation there and in the puzzles is checked against
the board and the engine's lines, by code that shares nothing with the rules above but the worth of the pieces.
